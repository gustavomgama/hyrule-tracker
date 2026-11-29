import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { islandBounds, islandGuide, islandObjectives, islandShrines } from '../src/core/totk-island.js';
import { worldItems } from '../src/core/totk-world.js';
import { readBotwProgress } from '../src/gamedata/botw.js';
import { crc32 } from '../src/gamedata/crc32.js';
import { murmur3 } from '../src/gamedata/murmur3.js';
import { parseGameData, TYPE_NAMES, type TypeName } from '../src/gamedata/parser.js';
import { readTotkIsland } from '../src/gamedata/totk.js';
import { readTotkWorld } from '../src/gamedata/totk-world.js';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const dir = join(root, 'fixtures', 'totk');

type Rec = { hash: number; value: number; payload?: Buffer };

function le32(...values: number[]): Buffer {
  const out = Buffer.alloc(values.length * 4);
  values.forEach((v, i) => out.writeUInt32LE(v >>> 0, i * 4));
  return out;
}

function le64(v: bigint): Buffer {
  const out = Buffer.alloc(8);
  out.writeBigUInt64LE(BigInt.asUintN(64, v));
  return out;
}

function f32(v: number): Buffer {
  const out = Buffer.alloc(4);
  out.writeFloatLE(v);
  return out;
}

class Builder {
  version = 0x0047e0f4;
  private sections: { id: number; records: Rec[] }[] = [];

  private add(type: TypeName, hash: number, payload: Buffer | number): this {
    const id = TYPE_NAMES.indexOf(type);
    let section = this.sections.find(s => s.id === id);
    if (!section) {
      section = { id, records: [] };
      this.sections.push(section);
    }
    section.records.push(typeof payload === 'number' ? { hash, value: payload } : { hash, value: 0, payload });
    return this;
  }

  bool(hash: number, value: boolean): this { return this.add('Bool', hash, value ? 1 : 0); }
  enum(hash: number, value: number): this { return this.add('Enum', hash, value >>> 0); }

  vector3(hash: number, x: number, y: number, z: number): this {
    return this.add('Vector3', hash, Buffer.concat([f32(x), f32(y), f32(z)]));
  }

  bool64(hash: number, keys: bigint[]): this {
    const sorted = [...keys].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
    return this.add('Bool64bitKey', hash, Buffer.concat(sorted.map(le64)));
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
    buf.writeUInt32LE(0x01020304, 0);
    buf.writeUInt32LE(this.version, 4);
    buf.writeUInt32LE(dataStart, 8);
    let o = 0x28;
    for (const record of records) {
      buf.writeUInt32LE(record.hash, o);
      buf.writeUInt32LE(record.payload ? (offsets.get(record.hash) ?? 0) : record.value, o + 4);
      o += 8;
    }
    Buffer.concat(chunks).copy(buf, dataStart);
    return buf;
  }
}

const hashed = (key: string | number) => (typeof key === 'number' ? key : murmur3(key));

function islandSave(states: string[], position: [number, number, number] | null = [300, 1500, 1000]): Builder {
  const builder = new Builder();
  builder.bool(murmur3('IsVisitLocation.BeginningIsland'), true);
  islandObjectives.forEach((objective, index) => {
    if (!objective.rule || objective.kind === 'shrine' || index % 5 === 4) return;
    if (objective.rule.values) {
      builder.enum(hashed(objective.rule.key), murmur3(index % 5 === 3 ? 'NotReady' : objective.rule.values[0]!));
    } else {
      builder.bool(hashed(objective.rule.key), index % 5 !== 3);
    }
    if (objective.found && index % 4 === 0) builder.bool(hashed(objective.found.key), true);
  });
  islandGuide.forEach((step, index) => {
    if (!step.rule) return;
    if (step.rule.values) {
      builder.enum(hashed(step.rule.key), murmur3(index % 3 === 1 ? 'NotReady' : step.rule.values[0]!));
    } else {
      builder.bool(hashed(step.rule.key), index % 3 === 0);
    }
  });
  islandShrines.forEach((shrine, index) => {
    const state = states[index];
    if (!state) return;
    builder.enum(hashed(shrine.rule!.key), murmur3(state));
    builder.bool(hashed(shrine.found!.key), state !== 'Hidden');
  });
  if (position) builder.vector3(murmur3('PlayerStatus.SavePos'), position[0], position[1], position[2]);
  return builder;
}

const firstSteps: [string, string][] = [
  ['Step_SageOfWind', 'GoDungeon'],
  ['Step_GetCamera', 'ReturnBaseCamp'],
  ['Step_DefeatGanondorf', 'DefeatGanon2'],
  ['Step_Unlisted', 'Step1'],
];

function worldSave(options: { clear?: boolean; position?: [number, number, number] | null } = {}): Builder {
  const builder = new Builder();
  const flags: bigint[] = [];
  worldItems.forEach((item, index) => {
    if (item.key === undefined) return;
    if (typeof item.key === 'string' && item.key.startsWith('guid:')) {
      if (index % 4 === 0) flags.push(BigInt(item.key.slice(5)));
      return;
    }
    if (index % 4 === 3) return;
    const key = hashed(item.key);
    const values = item.values ?? [];
    if (values.length) {
      const name = index % 4 === 0 ? values[0]! : index % 4 === 1 ? (item.category === 'shrine' ? 'Open' : 'NotReady') : 'NotStarted';
      builder.enum(key, murmur3(name));
    } else if (index % 4 === 0) {
      builder.bool(key, true);
    } else if (index % 4 === 2) {
      builder.bool(key, false);
    }
    if (item.found !== undefined && index % 4 === 1) builder.bool(hashed(item.found), true);
  });
  if (flags.length) builder.bool64(murmur3('WorldFlags'), flags);
  for (const [name, state] of firstSteps) builder.enum(murmur3(name), murmur3(state));
  builder.bool(murmur3('IsGameClear'), options.clear ?? false);
  const position = options.position === undefined ? [345, -385, 1008] : options.position;
  if (position) builder.vector3(murmur3('PlayerStatus.SavePos'), position[0], position[1], position[2]);
  return builder;
}

type Word = [string, number | string];

function botwSave(words: Word[], little = true, version = 0x471e): Buffer {
  const buffer = Buffer.alloc(16 + words.length * 8);
  const uint = little ? buffer.writeUInt32LE.bind(buffer) : buffer.writeUInt32BE.bind(buffer);
  const float = little ? buffer.writeFloatLE.bind(buffer) : buffer.writeFloatBE.bind(buffer);
  uint(version, 0);
  uint(0xffffffff, 4);
  uint(1, 8);
  words.forEach(([name, value], index) => {
    const offset = 12 + index * 8;
    uint(crc32(name), offset);
    if (typeof value === 'string') buffer.write(value, offset + 4, 'ascii');
    else if (name === 'PlayerSavePos') float(value, offset + 4);
    else uint(value, offset + 4);
  });
  uint(0xffffffff, buffer.length - 4);
  return buffer;
}

const botwWords: Word[] = [
  ['CurrentRupee', 32],
  ['PlayerSavePos', -1045.25],
  ['PlayerSavePos', 140],
  ['PlayerSavePos', 1778.5],
  ['PlayerSavePosMapType', 'Main'],
  ['PlayerSavePosMapType', 'Fiel'],
  ['PlayerSavePosMapType', 'd'],
  ['Clear_Dungeon038', 1],
  ['Clear_Dungeon041', 0],
  ['Location_Dungeon041', 16],
  ['Clear_Dungeon065', 0],
  ['FindDungeon_Activated', 1],
  ['IsGet_PlayerStole2', 0],
  ['FirstTower_Activated', 1],
  ['Find_Impa_Activated', 0],
];

type Kind = 'island' | 'world' | 'botw';
type Fixture = { name: string; kind: Kind; save: string; expect?: unknown; error?: string };

const fixtures: Fixture[] = [];
const saves = new Map<string, Buffer>();

function record(name: string, kind: Kind, bytes: Buffer, read: (bytes: Buffer) => unknown): void {
  saves.set(name + '.bin', bytes);
  try {
    fixtures.push({ name, kind, save: name + '.bin', expect: read(bytes) });
  } catch (error) {
    fixtures.push({ name, kind, save: name + '.bin', error: (error as Error).message });
  }
}

const island = (bytes: Buffer) => readTotkIsland(parseGameData(bytes));
const world = (bytes: Buffer) => readTotkWorld(parseGameData(bytes));
const botw = (bytes: Buffer) => readBotwProgress(bytes);

record('island-full', 'island', islandSave(['Open', 'Clear', 'Hidden', 'Enter']).build(), island);
const otherVersion = islandSave(['Clear', 'Clear', 'Open', 'Open']);
otherVersion.version = 0x0047e0f5;
record('island-other-version', 'island', otherVersion.build(), island);
record('island-off-island', 'island', islandSave(['Open', 'Open', 'Open', 'Open'], [300, 100, 1000]).build(), island);
record('island-no-position', 'island', islandSave(['Open', 'Open', 'Open', 'Open'], null).build(), island);
record('island-missing-shrine', 'island', islandSave(['Open', 'Open', 'Open']).build(), island);
record('island-unrelated', 'island', new Builder().build(), island);

record('world-full', 'world', worldSave({ clear: true }).build(), world);
record('world-no-clear', 'world', worldSave({ clear: false, position: null }).build(), world);
record('world-sky', 'world', worldSave({ position: [345, 900, 1008] }).build(), world);
record('world-depths', 'world', worldSave({ position: [345, -385, 1008] }).build(), world);

record('botw-little', 'botw', botwSave(botwWords), botw);
record('botw-big', 'botw', botwSave(botwWords, false), botw);
record('botw-unverified', 'botw', botwSave(botwWords, true, 0x9999), botw);
const offMap: Word[] = [
  ['CurrentRupee', 32],
  ['PlayerSavePos', 7000],
  ['PlayerSavePos', 140],
  ['PlayerSavePos', 1778.5],
  ['Clear_Dungeon038', 1],
];
record('botw-off-map', 'botw', botwSave(offMap, true), botw);
record('botw-no-map', 'botw', botwSave(botwWords.filter(([name]) => name !== 'PlayerSavePosMapType')), botw);
record('botw-truncated', 'botw', botwSave(botwWords).subarray(0, 0x60), botw);
record('botw-bad-version', 'botw', botwSave(botwWords, true, 0x1234), botw);
record('botw-empty', 'botw', Buffer.alloc(128), botw);

mkdirSync(dir, { recursive: true });
for (const [name, bytes] of saves) writeFileSync(join(dir, name), bytes);
writeFileSync(join(dir, 'cases.json'), JSON.stringify(fixtures, null, 2) + '\n');
writeFileSync(join(root, 'data', 'totk-island.json'), JSON.stringify({
  objectives: islandObjectives,
  guide: islandGuide,
  shrines: islandShrines,
  bounds: islandBounds,
}, null, 2) + '\n');
console.log(`${fixtures.length} cases in ${dir}`);
