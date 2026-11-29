const { app, BrowserWindow, ipcMain } = require('electron');
const { spawn } = require('node:child_process');
const { mkdirSync } = require('node:fs');
const { tmpdir } = require('node:os');
const path = require('node:path');
const readline = require('node:readline');

const argv = process.argv.slice(2);
const option = name => { const at = argv.indexOf(name); return at < 0 ? undefined : argv[at + 1]; };
const has = name => argv.includes(name);

const root = path.resolve(__dirname, '..');
const version = require(path.join(root, 'package.json')).version;
const bridgeBin = option('--bridge') ?? path.join(root, 'target', 'debug', 'htbridge.exe');
const settingsDir = option('--settings') ?? path.join(tmpdir(), 'hyrule-bridge');
const fixtureDir = option('--fixture');
const page = option('--page') ?? path.join(root, 'dist', 'index.html');
const expectStatus = option('--expect-status');
const item = option('--item') ?? 'heart_pieces.001';
const smoke = has('--smoke');

const invoke = [
  'state:get', 'update:get', 'prefs:get', 'prefs:set', 'locale:set', 'slot:pin', 'profile:select',
  'manual:toggle', 'easter-eggs:set', 'dev:set', 'log:set', 'log:open', 'snapshot:take',
  'snapshot:open-folder', 'folder:browse', 'folder:find', 'folder:select', 'folder:scan',
  'lan:set', 'lan:check', 'lan:network-settings', 'progress:refresh', 'totk:browse', 'totk:refresh',
  'totk:pin', 'totk:mark', 'botw:browse', 'botw:refresh', 'botw:pin', 'botw:mark',
  'identify:answer', 'identify:skip', 'identify:forget', 'identify:export', 'overlay:toggle',
  'overlay:lock', 'overlay:set', 'hotkeys:set',
];

const pending = new Map();
let nextId = 1;
let child;
let win;

function idleLan() { return { enabled: false, port: 0, urls: [] }; }

function call(channel, args = []) {
  const id = nextId++;
  return new Promise((resolve, reject) => {
    pending.set(id, { resolve, reject });
    child.stdin.write(`${JSON.stringify({ id, channel, args })}\n`);
  });
}

function startBridge() {
  mkdirSync(settingsDir, { recursive: true });
  const env = { ...process.env };
  if (fixtureDir) {
    const base = path.resolve(fixtureDir);
    env.USERPROFILE = path.join(base, 'home');
    env.APPDATA = path.join(base, 'roaming');
    env.LOCALAPPDATA = path.join(base, 'local');
  }
  child = spawn(bridgeBin, [
    '--settings', path.join(settingsDir, 'settings.json'),
    '--data', root,
    '--version', version,
  ], { stdio: ['pipe', 'pipe', 'inherit'], env });
  child.on('exit', code => {
    for (const entry of pending.values()) entry.reject(new Error(`bridge exited with ${code}`));
    pending.clear();
  });
  readline.createInterface({ input: child.stdout }).on('line', line => {
    const message = JSON.parse(line);
    if (message.event) {
      if (win && !win.isDestroyed()) win.webContents.send(message.event, message.payload);
      return;
    }
    const entry = pending.get(message.id);
    if (!entry) return;
    pending.delete(message.id);
    if (message.error) entry.reject(new Error(`${message.error.code}: ${message.error.message}`));
    else entry.resolve(message.ok);
  });
}

function forward() {
  for (const channel of invoke) {
    ipcMain.handle(channel, async (_event, ...args) => {
      try {
        return await call(channel, args);
      } catch (error) {
        console.error(`bridge ${channel}: ${error.message}`);
        return channel === 'lan:set' || channel === 'lan:check' ? idleLan() : null;
      }
    });
  }
  for (const channel of ['update:now', 'update:later', 'update:install']) ipcMain.on(channel, () => {});
}

async function probe() {
  const script = `(async () => {
    const out = {};
    out.hasApi = typeof window.tracker?.getState === 'function';
    const state = await window.tracker.getState();
    out.status = state.status;
    out.version = state.version;
    out.categories = state.categories.length;
    out.slots = state.slots.map(slot => slot.name).slice(0, 4);
    out.landing = document.body.textContent.includes('Hyrule Tracker');
    out.text = document.body.textContent.trim().slice(0, 80);
    const radio = document.querySelector('input[name="game"][value="oot"]');
    if (radio) {
      radio.click();
      await new Promise(resolve => setTimeout(resolve, 50));
      document.querySelector('form.game-picker-form')?.requestSubmit();
      await new Promise(resolve => setTimeout(resolve, 400));
    }
    document.querySelector('.tracker-sidebar nav button svg path[d^="M9 5h12"]')?.closest('button')?.click();
    await new Promise(resolve => setTimeout(resolve, 400));
    out.picker = Boolean(document.querySelector('.game-picker'));
    out.sidebar = Boolean(document.querySelector('.tracker-sidebar'));
    out.tracker = Boolean(document.querySelector('.app'));
    out.appText = document.querySelector('.app')?.textContent.length ?? 0;
    const prefs = await window.tracker.getPrefs();
    const flipped = await window.tracker.setPrefs({ ...prefs, hideCollected: !prefs.hideCollected });
    out.prefs = flipped.hideCollected === !prefs.hideCollected;
    await window.tracker.setPrefs({ ...prefs, hideCollected: prefs.hideCollected });
    out.manual = await window.tracker.toggleManual(${JSON.stringify(item)});
    await window.tracker.toggleManual(${JSON.stringify(item)});
    out.event = await new Promise(resolve => {
      const done = value => { off(); resolve(value); };
      const off = window.tracker.onState(() => done(true));
      window.tracker.setDevPanel(false).catch(() => done(false));
      setTimeout(() => done(false), 5000);
    });
    return out;
  })()`;
  return win.webContents.executeJavaScript(script);
}

async function run() {
  forward();
  startBridge();
  win = new BrowserWindow({
    show: false,
    width: 1440,
    height: 900,
    webPreferences: {
      preload: path.join(root, 'dist-electron', 'preload.cjs'),
      contextIsolation: true,
      sandbox: true,
      nodeIntegration: false,
    },
  });
  win.webContents.on('console-message', event => {
    if (event.level === 'warning' || event.level === 'error') console.log(`renderer: ${event.message}`);
  });
  await win.webContents.session.clearStorageData({ storages: ['localstorage'] });
  await win.loadFile(page);
  const booted = await call('folder:scan');
  console.log(`bridge boot: status=${booted.status} slots=${booted.slots.length}`);
  setInterval(() => { call('progress:refresh').catch(() => {}); }, 8000);
  if (!smoke) return;
  await new Promise(resolve => setTimeout(resolve, 1500));
  const result = await probe();
  console.log(`bridge smoke: ${JSON.stringify(result)}`);
  const failures = [];
  if (!result.hasApi) failures.push('preload api missing');
  if (expectStatus ? result.status !== expectStatus : result.status === 'error') failures.push(`status ${result.status}`);
  if (result.version !== version) failures.push(`version ${result.version}`);
  if (result.status === 'ok' && result.categories < 1) failures.push('no categories');
  if (!result.landing) failures.push('game picker did not render');
  if (result.picker) failures.push('still on game picker');
  if (!result.sidebar) failures.push('sidebar did not render');
  if (!result.tracker) failures.push('tracker did not render');
  if (result.appText < 500) failures.push('tracker is empty');
  if (!result.prefs) failures.push('prefs did not round-trip');
  if (typeof result.manual !== 'boolean') failures.push('manual toggle failed');
  if (!result.event) failures.push('no state event');
  if (failures.length) {
    console.error(`bridge smoke failed: ${failures.join(', ')}`);
    app.exit(1);
    return;
  }
  console.log('bridge smoke ok');
  app.exit(0);
}

app.whenReady().then(run).catch(error => {
  console.error(`bridge harness failed: ${error.message}`);
  app.exit(1);
});
