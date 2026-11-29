import { spawn } from 'node:child_process';
import fs from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { startLanServer } from '../src/main/lan.ts';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const root = path.join(repo, 'dist');
const binary = path.join(repo, 'target', 'debug', 'htbridge.exe');

if (!fs.existsSync(path.join(root, 'index.html'))) {
  console.error(`no built UI in ${root}: run npm run build first`);
  process.exit(1);
}
if (!fs.existsSync(binary)) {
  console.error(`no ${binary}: run cargo build -p app --bin htbridge first`);
  process.exit(1);
}

function freePort() {
  return new Promise((resolve, reject) => {
    const probe = net.createServer();
    probe.once('error', reject);
    probe.listen(0, '127.0.0.1', () => {
      const { port } = probe.address();
      probe.close(() => resolve(port));
    });
  });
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

const assets = fs.existsSync(path.join(root, 'assets')) ? fs.readdirSync(path.join(root, 'assets')) : [];
const script = assets.find(name => name.startsWith('index-') && name.endsWith('.js'));
const style = assets.find(name => name.startsWith('index-') && name.endsWith('.css'));

function call(port, target, method, options = {}) {
  const { host = `127.0.0.1:${port}`, type, origin, accept, body = '' } = options;
  const lines = [`${method} ${target} HTTP/1.1`, `Host: ${host}`];
  if (accept) lines.push(`Accept: ${accept}`);
  if (type) lines.push(`Content-Type: ${type}`, `Content-Length: ${body.length}`);
  if (origin) lines.push(`Origin: ${origin}`);
  lines.push('Connection: close');
  return `${lines.join('\r\n')}\r\n\r\n${body}`;
}

const rows = port => {
  const json = body => ({ type: 'application/json', body });
  const list = [
    ['page', call(port, '/', 'GET')],
    ['missing', call(port, '/nope.html', 'GET')],
    ['folder', call(port, '/assets/', 'GET')],
    ['host refused', call(port, '/', 'GET', { host: 'tracker.example.com' })],
    ['post a file', call(port, '/index.html', 'POST')],
    ['rpc over get', call(port, '/api/rpc', 'GET')],
    ['events over post', call(port, '/api/events', 'POST')],
    ['rpc not json', call(port, '/api/rpc', 'POST', { type: 'text/plain', body: '{"method":"nope"}' })],
    ['rpc foreign origin', call(port, '/api/rpc', 'POST', { ...json('{"method":"nope"}'), origin: 'http://evil.example' })],
    ['rpc own origin', call(port, '/api/rpc', 'POST', { ...json('{"method":"nope"}'), origin: `http://127.0.0.1:${port}` })],
    ['rpc bad json', call(port, '/api/rpc', 'POST', json('{'))],
    ['rpc unknown', call(port, '/api/rpc', 'POST', json('{"method":"nope"}'))],
    ['bad escape', call(port, '/%zz', 'GET')],
    ['events retry', call(port, '/api/events', 'GET', { accept: 'text/event-stream' })],
  ];
  if (script) list.push(['script', call(port, `/assets/${script}`, 'GET')]);
  if (style) list.push(['style', call(port, `/assets/${style}`, 'GET')]);
  return list;
};

const compared = ['content-type', 'cache-control', 'x-content-type-options'];

async function main() {
  const settings = path.join(os.tmpdir(), `hyrule-parity-${process.pid}`);
  fs.mkdirSync(settings, { recursive: true });
  fs.writeFileSync(path.join(settings, 'settings.json'), '{}');
  const wanted = await freePort();
  const child = spawn(binary, ['--settings', path.join(settings, 'settings.json'), '--data', repo, '--version', '0.0.0', '--serve', '--port', String(wanted)], {
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  let spoken = '';
  const ready = new Promise((resolve, reject) => {
    child.stdout.setEncoding('utf8');
    child.stdout.on('data', chunk => {
      spoken += chunk;
      const found = /on port (\d+)/.exec(spoken);
      if (found) resolve(Number(found[1]));
    });
    child.stderr.setEncoding('utf8');
    child.stderr.on('data', chunk => process.stderr.write(chunk));
    child.on('exit', code => reject(new Error(`htbridge exited with ${code}\n${spoken}`)));
  });
  const rustPort = await ready;
  const node = await startLanServer({ root, port: 0, rpc: {}, onRequest: () => {} });
  let failures = 0;
  try {
    const expectedRows = rows(node.port);
    const actualRows = rows(rustPort);
    for (let at = 0; at < expectedRows.length; at += 1) {
      const [label, request] = expectedRows[at];
      const until = label === 'events retry' ? 'retry: 2000\n\n' : undefined;
      const expected = parse(await exchange(node.port, request, until));
      const actual = parse(await exchange(rustPort, actualRows[at][1], until));
      const diffs = [];
      if (expected.status !== actual.status) diffs.push(`status ${expected.status} != ${actual.status}`);
      for (const key of compared) {
        if (expected.headers[key] !== actual.headers[key]) diffs.push(`${key} ${expected.headers[key]} != ${actual.headers[key]}`);
      }
      if (expected.body !== actual.body) diffs.push(`body ${JSON.stringify(expected.body).slice(0, 80)} != ${JSON.stringify(actual.body).slice(0, 80)}`);
      if (diffs.length) {
        failures += 1;
        console.log(`diff ${label}: ${diffs.join('; ')}`);
      } else {
        console.log(`ok ${label} ${expected.status}`);
      }
    }
  } finally {
    await node.close();
    child.kill();
    fs.rmSync(settings, { recursive: true, force: true });
  }
  console.log(failures ? `${failures} rows differ` : 'every row matches');
  process.exit(failures ? 1 : 0);
}

main().catch(error => {
  console.error(error);
  process.exit(1);
});
