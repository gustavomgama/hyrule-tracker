import { mkdirSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import { dirname, isAbsolute, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

import { murmur3 } from '../src/gamedata/murmur3.js';
import { MAGIC, TYPE_NAMES } from '../src/gamedata/parser.js';
import {
  installationLabel,
  isGameFile,
  knownGameFolders,
  latestSaveFoldersByProgram,
  latestUserFolder,
  listProfiles,
  listSlots,
  mostRecentSlot,
  preferredUserFolder,
  profileIdOf,
  programName,
  readSaveStable,
  readSaveTime,
  resolvePickedFolder,
  resolveUserFolders,
  userFolderForExe,
} from '../src/gamedata/saves.js';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const work = join(root, 'local', 'saves-fixture');
const golden = join(root, 'fixtures', 'saves');

const TIME_KEYS = [0x9811a3f7, 0xdfd840d3, 0xbd46f485, 0x23f3d75e, 0x27853bf7, 0x5ee50bed];
const BOOL64_HASH = 0x1234_5678;

type Rec = { hash: number; value: number; payload?: Buffer };

function le64(v: bigint): Buffer {
  const out = Buffer.alloc(8);
  out.writeBigUInt64LE(BigInt.asUintN(64, v));
  return out;
}

class Save {
  private sections: { id: number; records: Rec[] }[] = [];

  private put(type: string, hash: number, value: number, payload?: Buffer): this {
    const id = TYPE_NAMES.indexOf(type as never);
    let section = this.sections.find(s => s.id === id);
    if (!section) {
      section = { id, records: [] };
      this.sections.push(section);
    }
    section.records.push(payload ? { hash, value, payload } : { hash, value });
    return this;
  }

  int(name: string, value: number): this {
    return this.put('Int', murmur3(name), value >>> 0);
  }

  bool(name: string, value: boolean): this {
    return this.put('Bool', murmur3(name), value ? 1 : 0);
  }

  flags(values: bigint[]): this {
    return this.put('Bool64bitKey', BOOL64_HASH, 0, Buffer.concat(values.map(le64)));
  }

  build(): Buffer {
    const records: Rec[] = [];
    for (const section of this.sections) {
      records.push({ hash: 0, value: section.id });
      records.push(...section.records);
    }
    const dataStart = 0x28 + records.length * 8;
    let cursor = dataStart;
    const chunks: Buffer[] = [];
    const offsets = new Map<number, number>();
    for (const record of records) {
      if (!record.payload || record.payload.length === 0) continue;
      offsets.set(record.hash, cursor);
      chunks.push(record.payload);
      cursor += record.payload.length;
    }
    const buf = Buffer.alloc(cursor);
    buf.writeUInt32LE(MAGIC, 0);
    buf.writeUInt32LE(0x002d80eb, 4);
    buf.writeUInt32LE(dataStart, 8);
    let at = 0x28;
    for (const record of records) {
      buf.writeUInt32LE(record.hash, at);
      buf.writeUInt32LE(record.payload ? (offsets.get(record.hash) ?? 0) : record.value, at + 4);
      at += 8;
    }
    Buffer.concat(chunks).copy(buf, dataStart);
    return buf;
  }
}

function captionTable(pairs: [number, number][], magic = MAGIC): Buffer {
  const table = Buffer.alloc(0x2a0);
  table.writeUInt32LE(magic, 0);
  table.writeUInt32LE(table.length, 8);
  let at = 0x28;
  for (const [key, value] of pairs) {
    table.writeUInt32LE(key >>> 0, at);
    table.writeUInt32LE(value >>> 0, at + 4);
    at += 8;
  }
  return table;
}

function timePairs(fields: number[], skipSecond = false): [number, number][] {
  const pairs: [number, number][] = [[0x1111_1111, 7]];
  const wanted = skipSecond ? fields.slice(0, 5) : fields;
  wanted.forEach((value, i) => pairs.push([TIME_KEYS[i], value]));
  return pairs;
}

function caption(fields: number[], skipSecond = false): Buffer {
  return captionTable(timePairs(fields, skipSecond));
}

function profilesDat(users: [string, string][]): Buffer {
  const buf = Buffer.alloc(0x650);
  users.forEach(([id, name], i) => {
    const at = 0x10 + i * 0xc8;
    buf.writeBigUInt64LE(BigInt('0x' + id.slice(16, 32)), at);
    buf.writeBigUInt64LE(BigInt('0x' + id.slice(0, 16)), at + 8);
    Buffer.from(name, 'utf8').copy(buf, at + 0x28, 0, 0x20);
  });
  return buf;
}

let caseName = '';
let caseDir = '';
let setup: string[] = [];
let queries: string[][] = [];
let answers: string[] = [];

const quote = (text: string) => (text.includes(' ') ? `"${text}"` : text);

const dir = (rel: string) => setup.push(`dir ${quote(rel)}`);
const file = (rel: string, bytes: Buffer) => setup.push(`file ${quote(rel)} ${bytes.toString('hex')}`);
const mtime = (rel: string, seconds: number) => setup.push(`mtime ${quote(rel)} ${seconds}`);
const config = (rel: string, key: string, value: string, builds = false) =>
  setup.push(`${builds ? 'configbuild' : 'config'} ${quote(rel)} ${quote(key)} ${quote(value)}`);
const q = (...fields: (string | number)[]) => queries.push(fields.map(f => String(f)));

const abs = (rel: string) => join(caseDir, rel);

function tokenize(line: string): string[] {
  const out: string[] = [];
  let current = '';
  let quoted = false;
  for (const ch of line) {
    if (ch === '"') quoted = !quoted;
    else if (ch === ' ' && !quoted) {
      if (current) out.push(current);
      current = '';
    } else current += ch;
  }
  if (current) out.push(current);
  return out;
}

function writeConfig(fields: string[], builds: boolean): void {
  const target = abs(fields[1]);
  mkdirSync(dirname(target), { recursive: true });
  const value = abs(fields[3]);
  const body = builds ? { builds: [{ [fields[2]]: value }] } : { [fields[2]]: value };
  writeFileSync(target, JSON.stringify(body));
}

function materialize(): void {
  for (const line of setup) {
    const fields = tokenize(line);
    const target = abs(fields[1]);
    if (fields[0] === 'dir') mkdirSync(target, { recursive: true });
    else if (fields[0] === 'file') {
      mkdirSync(dirname(target), { recursive: true });
      writeFileSync(target, Buffer.from(fields[2], 'hex'));
    } else if (fields[0] === 'mtime') utimesSync(target, Number(fields[2]), Number(fields[2]));
    else writeConfig(fields, fields[0] === 'configbuild');
  }
}

function rel(target: string | null | undefined): string | undefined {
  if (!target) return undefined;
  const back = relative(caseDir, resolve(target));
  if (!back || back.startsWith('..') || isAbsolute(back)) return undefined;
  return back.split(sep).join('/');
}

const orDash = (text: string | undefined) => text ?? '-';

function civil(ms: number | undefined): string | undefined {
  if (ms === undefined) return undefined;
  const date = new Date(ms);
  const pad = (n: number, width = 2) => String(n).padStart(width, '0');
  return `${pad(date.getFullYear(), 4)}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
}

async function run(fields: string[]): Promise<string[]> {
  const [op, ...a] = fields;
  switch (op) {
    case 'resolve': {
      const found = resolveUserFolders(abs(a[0])).map(rel).filter((p): p is string => !!p).sort();
      return found.length ? found.map(p => `resolve ${a[0]} ${p}`) : [`resolve ${a[0]} -`];
    }
    case 'picked': {
      const found = resolvePickedFolder(abs(a[0]), Number(a[1])).map(rel).filter((p): p is string => !!p).sort();
      return found.length ? found.map(p => `picked ${a[0]} ${a[1]} ${p}`) : [`picked ${a[0]} ${a[1]} -`];
    }
    case 'latest': {
      const dirs = a.slice(1, 1 + Number(a[0])).map(abs);
      return [`latest ${orDash(rel(latestUserFolder(dirs)))}`];
    }
    case 'preferred': {
      const profile = a[0] === '-' ? undefined : a[0];
      const dirs = a.slice(2, 2 + Number(a[1])).map(abs);
      return [`preferred ${orDash(rel(preferredUserFolder(dirs, profile)))}`];
    }
    case 'exe':
      return [`exe ${a[0]} ${orDash(rel(userFolderForExe(abs(a[0]), abs('roaming'))))}`];
    case 'most':
      return [`most ${a[0]} ${orDash(mostRecentSlot(listSlots(abs(a[0])))?.name)}`];
    case 'profileid':
      return [`profileid ${a[0]} ${orDash(profileIdOf(abs(a[0])))}`];
    case 'label':
      return [`label ${a[0]} ${orDash(installationLabel(abs(a[0])))}`];
    case 'time':
      return [`time ${a[0]} ${orDash(civil(readSaveTime(abs(a[0]))))}`];
    case 'slots': {
      const out = listSlots(abs(a[0])).map(slot => {
        const line = `slot ${slot.name} ${orDash(rel(slot.progress))} ${orDash(rel(slot.caption))} ${orDash(civil(slot.savedAtMs))}`;
        return line;
      });
      return out.length ? out : [`slot ${a[0]} -`];
    }
    case 'profiles': {
      const out = listProfiles(abs(a[0])).map(profile => {
        const line = `profile ${profile.id} ${orDash(rel(profile.dir))} ${orDash(profile.name)}`;
        return line;
      });
      return out.length ? out : [`profile ${a[0]} -`];
    }
    case 'known':
      return knownGameFolders().map(rel).filter((p): p is string => !!p).sort().map(p => `known ${p}`);
    case 'programs': {
      const profile = a[0] === '-' ? undefined : a[0];
      const dirs = a.slice(2, 2 + Number(a[1])).map(abs);
      return latestSaveFoldersByProgram(dirs, profile).map(choice =>
        `programof ${orDash(choice.program)} ${orDash(rel(choice.dir))}`);
    }
    case 'program':
      return [`program ${a[0]} ${programName(a[0])}`];
    case 'isgame':
      return [`isgame ${a[0]} ${isGameFile(a[0]) ? 'yes' : 'no'}`];
    case 'stable': {
      try {
        const { data } = await readSaveStable(abs(a[0]), { attempts: 1 });
        return [`stable ${a[0]} ${data.size} ${data.entries.size} ${data.bool64.size} ${data.warnings.length}`];
      } catch {
        return [`stable ${a[0]} error`];
      }
    }
    default:
      throw new Error(`unknown op ${op}`);
  }
}

function begin(name: string): void {
  caseName = name;
  caseDir = join(work, name);
  setup = [];
  queries = [];
}

async function finish(): Promise<void> {
  mkdirSync(caseDir, { recursive: true });
  materialize();
  process.env.USERPROFILE = abs('home');
  process.env.APPDATA = abs('roaming');
  process.env.LOCALAPPDATA = abs('local');
  answers.push(`case ${caseName}`);
  for (const fields of queries) answers.push(...(await run(fields)));
}

const UID_A = '5a3c9e1f0b7d24680000000000000001';
const UID_B = '7f2b1c4d9e8a63500000000000000002';
const UID_C = '0f0e0d0c0b0a09080706050403020100';
const UID_D = '11112222333344445555666677778888';
const ACC_A = '0123456789abcdef0123456789abcdef';
const ACC_B = 'fedcba9876543210fedcba9876543210';
const TITLE = '0400486024DEC000';
const ONE_BYTE = Buffer.from([0]);

function strictSave(): Buffer {
  return new Save().int('total_rupees', 42).bool('got_map', true).flags([0x3f93_661d_8e17_c1d0n]).build();
}

function portSave(): void {
  begin('port-save');
  const build = 'home/Games/Port/stable/v3.2.0';
  const save = `${build}/user/save`;
  file(`${build}/Longshot.exe`, ONE_BYTE);

  const strict = strictSave();
  dir(`${save}/${UID_A}/slot_00`);
  file(`${save}/${UID_A}/slot_00/progress.sav`, strict);
  file(`${save}/${UID_A}/slot_00/caption.sav`, caption([2005, 6, 7, 8, 9, 10]));
  mtime(`${save}/${UID_A}/slot_00/progress.sav`, 1117000000);

  dir(`${save}/${UID_A}/slot_01`);
  file(`${save}/${UID_A}/slot_01/progress.sav`, ONE_BYTE);
  file(`${save}/${UID_A}/slot_01/caption.sav`, caption([2011, 12, 13, 14, 15, 16]));
  mtime(`${save}/${UID_A}/slot_01/progress.sav`, 1323000000);

  dir(`${save}/${UID_A}/slot_02`);
  file(`${save}/${UID_A}/slot_02/progress.sav`, ONE_BYTE);
  mtime(`${save}/${UID_A}/slot_02/progress.sav`, 1230000000);

  dir(`${save}/${UID_B}/slot_00`);
  file(`${save}/${UID_B}/slot_00/progress.sav`, ONE_BYTE);
  file(`${save}/${UID_B}/slot_00/caption.sav`, caption([2009, 1, 2, 3, 4, 5]));
  mtime(`${save}/${UID_B}/slot_00/progress.sav`, 1290000000);

  q('resolve', 'home/Games/Port');
  q('resolve', save);
  q('resolve', `${save}/${UID_A}/slot_01`);
  q('resolve', 'home/nope');
  q('most', `${save}/${UID_A}`);
  q('most', save);
  q('slots', `${save}/${UID_A}`);
  q('profiles', `${save}/${UID_A}`);
  q('profileid', `${save}/${UID_A}`);
  q('profileid', `${save}/${UID_A}/slot_01`);
  q('label', `${save}/${UID_A}`);
  q('latest', 2, `${save}/${UID_A}`, `${save}/${UID_B}`);
  q('preferred', UID_B, 2, `${save}/${UID_A}`, `${save}/${UID_B}`);
  q('preferred', '-', 2, `${save}/${UID_A}`, `${save}/${UID_B}`);
  q('programs', '-', 1, build);
  q('programs', UID_B, 1, build);
  q('known');
  q('exe', `${build}/Longshot.exe`);
  q('exe', 'home/nope/Longshot.exe');
  q('program', 'Longshot.exe');
  q('program', 'ReLink.AppImage');
  q('isgame', 'Longshot.exe');
  q('isgame', 'notes.txt');
  q('isgame', 'relink-game');
  q('time', `${save}/${UID_A}/slot_00/caption.sav`);
  q('time', `${save}/${UID_A}/slot_02/caption.sav`);
  q('stable', `${save}/${UID_A}/slot_00/progress.sav`);
}

function emulatorNand(): void {
  begin('emulator-nand');
  const nand = 'roaming/fritchii/nand';
  const accounts = `${nand}/user/save/0000000000000000`;
  file('roaming/fritchii/fritchii.exe', ONE_BYTE);

  for (const [account, fields, seconds] of [
    [ACC_A, [2015, 3, 4, 5, 6, 7], 1425000000],
    [ACC_B, [2019, 6, 7, 8, 9, 10], 1560000000],
  ] as [string, number[], number][]) {
    const slot = `${accounts}/${account}/${TITLE}/slot_00`;
    dir(slot);
    file(`${slot}/progress.sav`, ONE_BYTE);
    file(`${slot}/caption.sav`, caption(fields));
    mtime(`${slot}/progress.sav`, seconds);
  }
  dir(`${nand}/system/save/8000000000000010/su/avators`);
  file(`${nand}/system/save/8000000000000010/su/avators/profiles.dat`, profilesDat([[ACC_A, 'Link'], [ACC_B, 'Zelda']]));

  q('resolve', 'roaming/fritchii');
  q('resolve', `${nand}/user/save`);
  q('resolve', accounts);
  q('resolve', `${accounts}/${ACC_A}`);
  q('slots', `${accounts}/${ACC_A}/${TITLE}`);
  q('profiles', `${accounts}/${ACC_A}/${TITLE}`);
  q('profileid', `${accounts}/${ACC_A}/${TITLE}`);
  q('profileid', `${accounts}/${ACC_B}/${TITLE}`);
  q('label', `${accounts}/${ACC_A}/${TITLE}`);
  q('most', `${accounts}/${ACC_A}/${TITLE}`);
  q('time', `${accounts}/${ACC_A}/${TITLE}/slot_00/caption.sav`);
  q('exe', 'roaming/fritchii/fritchii.exe');
  q('programs', '-', 1, 'roaming/fritchii');
  q('latest', 2, `${accounts}/${ACC_A}/${TITLE}`, `${accounts}/${ACC_B}/${TITLE}`);
}

function layouts(): void {
  begin('layouts');
  const installs: [string, number[], number][] = [
    ['home/Games/NX2Saria/game/profile/save', [2004, 2, 3, 4, 5, 6], 1075000000],
    ['home/Games/Rekarina/profile/save', [2006, 7, 8, 9, 10, 11], 1152000000],
    ['home/Games/Triforce/user/save', [2007, 8, 9, 10, 11, 12], 1186000000],
    ['local/Programs/Ocarina Reborn/user/save', [2008, 9, 10, 11, 12, 13], 1220000000],
  ];
  for (const [save, fields, seconds] of installs) {
    const slot = `${save}/${UID_A}/slot_00`;
    dir(slot);
    file(`${slot}/progress.sav`, ONE_BYTE);
    file(`${slot}/caption.sav`, caption(fields));
    mtime(`${slot}/progress.sav`, seconds);
  }

  config('local/Ocarina Reborn/Config/settings.json', 'game_dir', 'home/Games/OcarinaReborn');
  config('local/Ocarina Reborn/Config/build-state.json', 'dest', 'home/Games/OcarinaRebornBuild');
  config('local/LongshotLauncher/builds.json', 'folder', 'home/Games/Longshot', true);
  config('local/LongshotLauncher/settings.json', 'buildsFolder', 'local/Programs/Longshot');
  config('local/ReLink/install.json', 'Out', 'home/Games/ReLink');
  config('roaming/Rekarina/launcher.json', 'dest', 'home/Games/Rekarina');

  for (const [save] of installs) {
    q('resolve', save.replace(/\/user\/save$|\/profile\/save$/, ''));
    q('label', `${save}/${UID_A}`);
  }
  q('known');
  q('picked', 'home/Games', 2);
  q('programs', '-', 4, ...installs.map(([save]) => save.replace(/\/user\/save$|\/profile\/save$/, '')));
}

function captions(): void {
  begin('captions');
  const user = `home/C/user/save/${UID_C}`;
  const slots: [Buffer | undefined, number][] = [
    [caption([1980, 1, 1, 0, 0, 0]), 1300000000],
    [caption([2107, 12, 31, 23, 59, 59]), 1300000100],
    [undefined, 1300000200],
    [caption([2000, 13, 1, 0, 0, 0]), 1300000300],
    [Buffer.alloc(40), 1300000400],
    [captionTable(timePairs([2001, 4, 5, 6, 7, 8]), 0x0102_0305), 1300000500],
    [caption([1999, 5, 6, 7, 8, 9], true), 1300000600],
    [caption([2001, 2, 30, 0, 0, 0]), 1300000700],
    [caption([2002, 3, 4, 24, 0, 0]), 1300000800],
  ];
  slots.forEach(([bytes, seconds], i) => {
    const name = `slot_${String(i).padStart(2, '0')}`;
    dir(`${user}/${name}`);
    file(`${user}/${name}/progress.sav`, ONE_BYTE);
    if (bytes) file(`${user}/${name}/caption.sav`, bytes);
    mtime(`${user}/${name}/progress.sav`, seconds);
    q('time', `${user}/${name}/caption.sav`);
  });
  q('slots', user);
  q('most', user);
}

function noSlots(): void {
  begin('no-slots');
  dir('home/empty');
  dir(`home/Game/user/save/${UID_D}`);
  file('home/tiny.bin', ONE_BYTE);

  q('resolve', 'home/empty');
  q('resolve', 'home/Game');
  q('slots', 'home/empty');
  q('profiles', 'home/empty');
  q('latest', 1, 'home/empty');
  q('most', 'home/empty');
  q('profileid', 'home/empty');
  q('preferred', '-', 1, 'home/empty');
  q('exe', 'home/empty/x.exe');
  q('picked', 'home/empty', 2);
  q('time', 'home/tiny.bin');
  q('time', 'home/missing.sav');
  q('stable', 'home/tiny.bin');
  q('stable', 'home/missing.sav');
}

function discover(): void {
  begin('discover');
  const user = `home/Games/Triforce/user/save/${UID_A}`;
  const slots: [string, number][] = [
    ['slot_00', 1117000000],
    ['slot_01', 1323000000],
  ];
  for (const [slot, seconds] of slots) {
    dir(`${user}/${slot}`);
    file(`${user}/${slot}/progress.sav`, strictSave());
    file(`${user}/${slot}/caption.sav`, caption([2011, 12, 13, 14, 15, 16]));
    mtime(`${user}/${slot}/progress.sav`, seconds);
  }
  q('resolve', 'home/Games/Triforce');
  q('slots', user);
  q('most', user);
  q('label', user);
  q('programs', '-', 1, 'home/Games/Triforce');
  q('profileid', user);
}

async function main(): Promise<void> {
  rmSync(work, { recursive: true, force: true });
  mkdirSync(golden, { recursive: true });
  const cases = [portSave, emulatorNand, layouts, captions, noSlots, discover];
  const manifest: string[] = [];
  for (const build of cases) {
    build();
    manifest.push(`case ${caseName}`, ...setup, ...queries.map(fields => `q ${fields.map(quote).join(' ')}`));
    await finish();
  }
  writeFileSync(join(golden, 'manifest.txt'), `${manifest.join('\n')}\n`);
  writeFileSync(join(golden, 'answers.txt'), `${answers.join('\n')}\n`);
}

await main();
