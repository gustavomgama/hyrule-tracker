import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { LOCATION_KEY } from '../src/gamedata/live.js';
import { murmur3 } from '../src/gamedata/murmur3.js';
import { MAGIC, TYPE_NAMES } from '../src/gamedata/parser.js';
import { Controller } from '../src/main/controller.js';
import { SettingsStore } from '../src/main/settings.js';
import type { AppState } from '../src/shared/types.js';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const golden = join(root, 'test-fixtures', 'state');

type Rec = { hash: number; value: number; payload?: Buffer };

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

  text(hash: number, value: string): this {
    return this.put('String64', hash, 0, text64(value));
  }

  texts(hash: number, values: string[]): this {
    const head = Buffer.alloc(4);
    head.writeUInt32LE(values.length, 0);
    return this.put('String64Array', hash, 0, Buffer.concat([head, ...values.map(text64)]));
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

function text64(value: string): Buffer {
  const out = Buffer.alloc(64);
  out.write(value, 'utf8');
  return out;
}

const AREA_KEY = murmur3('Area');

type Case = { name: string; caption: string; locations: string[] };

const cases: Case[] = [
  { name: 'market', caption: 'Market/Market_Child', locations: ['Market'] },
  { name: 'lakehylia', caption: 'HyruleField_Adult', locations: ['HyruleField', 'LakeHylia'] },
];

const bytes = (text: string | undefined) =>
  text === undefined ? '-' : Array.from(Buffer.from(text, 'utf8')).join(',');

const flag = (value: boolean | undefined) => (value === undefined ? '-' : value ? '1' : '0');

const order = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);

function lines(state: AppState, name: string): string[] {
  const out = [`case ${name}`, `status ${state.status}`];
  for (const slot of [...state.slots].sort((a, b) => order(a.name, b.name))) {
    out.push(`slot ${slot.name} ${bytes(slot.area)}`);
  }
  out.push(`area ${bytes(state.summary?.area)}`);
  for (const region of state.areaRegions) out.push(`region ${bytes(region)}`);
  out.push(`adult ${state.canBeAdult ? 1 : 0}`);
  for (const category of state.categories) out.push(`cat ${category.id} ${category.done} ${category.total}`);
  for (const entry of [...state.available].sort((a, b) => order(a.id, b.id))) {
    const uses = entry.uses ?? [];
    out.push([
      'avail',
      entry.id,
      entry.categoryId,
      bytes(entry.categoryLabel),
      String(entry.number),
      bytes(entry.name),
      bytes(entry.region),
      entry.ages.join(','),
      flag(entry.night),
      flag(entry.unsure),
      entry.here ? '1' : '0',
      bytes(entry.note),
      String(uses.length),
      ...uses.map(bytes),
    ].join(' '));
  }
  return out;
}

async function read(name: string, spec: Case): Promise<string[]> {
  const dir = join(golden, name);
  rmSync(dir, { recursive: true, force: true });
  const slot = join(dir, 'slot_00');
  mkdirSync(slot, { recursive: true });
  writeFileSync(join(slot, 'progress.sav'), new Save().int('PlayerStatus.MaxLife', 0x30).texts(LOCATION_KEY, spec.locations).build());
  writeFileSync(join(slot, 'caption.sav'), new Save().text(AREA_KEY, spec.caption).build());
  const tmp = mkdtempSync(join(tmpdir(), `hyrule-state-${name}-`));
  const settings = new SettingsStore(join(tmp, 'settings.json'));
  const controller = new Controller(
    { appDir: root, userData: tmp, snapshots: join(tmp, 'snapshots'), version: 'test', noLive: true },
    settings,
  );
  try {
    await controller.useFolder(dir);
    return lines(controller.state, name);
  } finally {
    controller.stop();
    rmSync(tmp, { recursive: true, force: true });
  }
}

const answers: string[] = [];
for (const spec of cases) answers.push(...(await read(spec.name, spec)));
mkdirSync(golden, { recursive: true });
writeFileSync(join(golden, 'answers.txt'), answers.join('\n') + '\n');
console.log(`state fixtures: ${cases.length} cases, ${answers.length} lines`);
