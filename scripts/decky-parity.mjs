import { spawn } from 'node:child_process';
import fs from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const bundle = path.join(repo, 'dist');
const binary = path.join(repo, 'target', 'debug', 'htbridge.exe');
const tsx = path.join(repo, 'node_modules', 'tsx', 'dist', 'cli.mjs');

if (!fs.existsSync(path.join(bundle, 'index.html'))) {
  console.error(`no built UI in ${bundle}: run npm run build first`);
  process.exit(1);
}
if (!fs.existsSync(binary)) {
  console.error(`no ${binary}: run cargo build -p app --bin htbridge first`);
  process.exit(1);
}

const work = path.join(os.tmpdir(), `hyrule-decky-${process.pid}`);
const app = path.join(work, 'app');
const settings = { node: path.join(work, 'node'), rust: path.join(work, 'rust') };
fs.rmSync(work, { recursive: true, force: true });
fs.mkdirSync(app, { recursive: true });
fs.symlinkSync(bundle, path.join(app, 'ui'), 'junction');
fs.symlinkSync(path.join(repo, 'data'), path.join(app, 'data'), 'junction');
for (const dir of Object.values(settings)) {
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, 'settings.json'), '{"locale":"pt-BR"}');
}

function exchange(port, text, until) {
  return new Promise((resolve, reject) => {
    const socket = net.connect(port, '127.0.0.1');
    let out = '';
    let settled = false;
    const done = () => {
      if (settled) return;
      settled = true;
      socket.destroy();
      resolve(out);
    };
    socket.setEncoding('latin1');
    socket.setTimeout(8000, done);
    socket.on('connect', () => socket.write(text, 'latin1'));
    socket.on('data', chunk => {
      out += chunk;
      if (until && out.includes(until)) done();
    });
    socket.on('end', done);
    socket.on('error', error => {
      if (settled) return;
      settled = true;
      reject(error);
    });
  });
}

function dechunk(body) {
  let out = '';
  let at = 0;
  while (at < body.length) {
    const end = body.indexOf('\r\n', at);
    if (end < 0) break;
    const size = Number.parseInt(body.slice(at, end), 16);
    if (!Number.isFinite(size) || size === 0) break;
    out += body.slice(end + 2, end + 2 + size);
    at = end + 2 + size + 2;
  }
  return out;
}

function parse(raw) {
  const split = raw.indexOf('\r\n\r\n');
  const head = split < 0 ? raw : raw.slice(0, split);
  let body = split < 0 ? '' : raw.slice(split + 4);
  const lines = head.split('\r\n');
  const headers = {};
  for (const line of lines.slice(1)) {
    const at = line.indexOf(':');
    if (at > 0) headers[line.slice(0, at).trim().toLowerCase()] = line.slice(at + 1).trim();
  }
  if (headers['transfer-encoding'] === 'chunked') body = dechunk(body);
  return { status: Number((lines[0] ?? '').split(' ')[1]), headers, body };
}

function call(port, target, method, options = {}) {
  const { type, body = '' } = options;
  const lines = [`${method} ${target} HTTP/1.1`, `Host: 127.0.0.1:${port}`];
  if (type) lines.push(`Content-Type: ${type}`, `Content-Length: ${body.length}`);
  lines.push('Connection: close');
  return `${lines.join('\r\n')}\r\n\r\n${body}`;
}

function kind(text) {
  try {
    const value = JSON.parse(text);
    if (value === null) return 'null';
    if (Array.isArray(value)) return 'array';
    return typeof value;
  } catch {
    return 'unparsable';
  }
}

function rows(port, token) {
  const json = body => ({ type: 'application/json', body });
  const rpc = (method, args) => json(JSON.stringify({ method, args }));
  return [
    ['page under token', call(port, `/${token}/`, 'GET')],
    ['page with the decky query', call(port, `/${token}/?decky=1&locale=pt-BR`, 'GET')],
    ['page without a token', call(port, '/', 'GET')],
    ['wrong token', call(port, `/${'0'.repeat(48)}/`, 'GET')],
    ['rpc over get', call(port, `/${token}/api/rpc`, 'GET')],
    ['findSaveFolders', call(port, `/${token}/api/rpc`, 'POST', rpc('findSaveFolders'))],
    ['selectSaveFolder', call(port, `/${token}/api/rpc`, 'POST', rpc('selectSaveFolder', ['relative']))],
    ['pickSaveFolder', call(port, `/${token}/api/rpc`, 'POST', rpc('pickSaveFolder', ['relative']))],
    ['setPrefs', call(port, `/${token}/api/rpc`, 'POST', rpc('setPrefs', [{}]))],
    ['setLanguage', call(port, `/${token}/api/rpc`, 'POST', rpc('setLanguage', ['nope']))],
  ];
}

const compared = ['content-type', 'cache-control'];
const shaped = new Set(['findSaveFolders', 'selectSaveFolder', 'pickSaveFolder', 'setPrefs', 'setLanguage']);

function launch(command, args, label) {
  const child = spawn(command, args, { stdio: ['ignore', 'pipe', 'pipe'], windowsHide: true });
  child.stderr.setEncoding('utf8');
  child.stderr.on('data', chunk => process.stderr.write(`${label}: ${chunk}`));
  child.stdout.setEncoding('utf8');
  let spoken = '';
  const address = new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error(`${label} said nothing useful: ${spoken}`)), 30000);
    child.stdout.on('data', chunk => {
      spoken += chunk;
      const end = spoken.indexOf('\n');
      if (end < 0) return;
      clearTimeout(timer);
      resolve(JSON.parse(spoken.slice(0, end)).url);
    });
    child.on('exit', code => reject(new Error(`${label} exited with ${code}\n${spoken}`)));
  });
  return { child, address };
}

async function main() {
  const oracle = launch(process.execPath, [tsx, path.join(repo, 'src', 'main', 'decky-server.ts'), app, settings.node, '2.0.7'], 'node');
  const ported = launch(binary, ['--data', app, '--settings', path.join(settings.rust, 'settings.json'), '--version', '2.0.7', '--serve', '--decky'], 'rust');
  let failures = 0;
  try {
    const pairs = [
      ['node', await oracle.address],
      ['rust', await ported.address],
    ];
    const shape = /^http:\/\/127\.0\.0\.1:(\d+)\/([0-9a-f]{48})\/\?decky=1&locale=pt-BR$/;
    const found = [];
    for (const [label, url] of pairs) {
      const match = shape.exec(url);
      if (!match) {
        failures += 1;
        console.log(`diff ${label} url: ${url}`);
        continue;
      }
      found.push({ label, port: Number(match[1]), token: match[2] });
    }
    if (found.length !== 2) throw new Error('both servers must speak the decky url');
    await new Promise(resolve => setTimeout(resolve, 4000));
    const expectedRows = rows(found[0].port, found[0].token);
    const actualRows = rows(found[1].port, found[1].token);
    for (let at = 0; at < expectedRows.length; at += 1) {
      const [label, request] = expectedRows[at];
      const expected = parse(await exchange(found[0].port, request));
      const actual = parse(await exchange(found[1].port, actualRows[at][1]));
      const diffs = [];
      if (expected.status !== actual.status) diffs.push(`status ${expected.status} != ${actual.status}`);
      for (const key of compared) {
        if (expected.headers[key] !== actual.headers[key]) diffs.push(`${key} ${expected.headers[key]} != ${actual.headers[key]}`);
      }
      if (shaped.has(label)) {
        if (kind(expected.body) !== kind(actual.body)) diffs.push(`${kind(expected.body)} != ${kind(actual.body)}`);
      } else if (expected.body !== actual.body) {
        diffs.push(`body ${JSON.stringify(expected.body).slice(0, 80)} != ${JSON.stringify(actual.body).slice(0, 80)}`);
      }
      if (diffs.length) {
        failures += 1;
        console.log(`diff ${label}: ${diffs.join('; ')}`);
      } else {
        console.log(`ok ${label} ${expected.status}`);
      }
    }
  } finally {
    oracle.child.kill();
    ported.child.kill();
    fs.rmSync(work, { recursive: true, force: true });
  }
  console.log(failures ? `${failures} rows differ` : 'every row matches');
  process.exit(failures ? 1 : 0);
}

main().catch(error => {
  console.error(error);
  process.exit(1);
});
