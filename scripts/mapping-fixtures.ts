import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { evaluate, evaluateCounter, ruleKeys, type CounterRule, type Rule } from '../src/gamedata/detect.js';
import { murmur3 } from '../src/gamedata/murmur3.js';
import { parseGameData, TYPE_NAMES, type GameDataFile, type TypeName } from '../src/gamedata/parser.js';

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

function fixed(text: string, width: number): Buffer {
  const src = Buffer.from(text, 'utf8');
  if (src.length > width) throw new Error(`"${text}" does not fit in ${width} bytes`);
  const out = Buffer.alloc(width);
  src.copy(out);
  return out;
}

class Save {
  private sections: { id: number; records: Rec[] }[] = [];

  private put(type: TypeName, hash: number, value: number, payload?: Buffer): this {
    const id = TYPE_NAMES.indexOf(type);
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

  uint(name: string, value: number): this {
    return this.put('UInt', murmur3(name), value >>> 0);
  }

  enum(name: string, value: string): this {
    return this.put('Enum', murmur3(name), murmur3(value));
  }

  float(name: string, value: number): this {
    return this.put('Float', murmur3(name), f32(value).readUInt32LE(0));
  }

  bool(name: string, value: boolean): this {
    return this.put('Bool', murmur3(name), value ? 1 : 0);
  }

  string16(name: string, text: string): this {
    return this.put('String16', murmur3(name), 0, fixed(text, 16));
  }

  int64(name: string, value: bigint): this {
    return this.put('Int64', murmur3(name), 0, le64(value));
  }

  uint64(name: string, value: bigint): this {
    return this.put('UInt64', murmur3(name), 0, le64(value));
  }

  intArray(name: string, values: number[]): this {
    return this.put('IntArray', murmur3(name), 0, le32(values.length, ...values));
  }

  floatArray(name: string, values: number[]): this {
    return this.put('FloatArray', murmur3(name), 0, Buffer.concat([le32(values.length), ...values.map(f32)]));
  }

  at(hash: number, value: number): this {
    return this.put('Int', hash, value >>> 0);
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
    buf.writeUInt32LE(0x01020304, 0);
    buf.writeUInt32LE(0x002d80eb, 4);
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

const BOOL64_HASH = 0x1234_5678;
const FLAG = 0x3f93_661d_8e17_c1d0n;
const OTHER_FLAG = 0x0000_0000_0000_0001n;

function hex8(n: number): string {
  return (n >>> 0).toString(16).padStart(8, '0');
}

function f64bits(n: number): string {
  const out = Buffer.alloc(8);
  out.writeDoubleBE(n);
  return out.toString('hex');
}

interface Case {
  name: string;
  save: Save;
  rules: Rule[];
  counters?: CounterRule[];
  corpus?: boolean;
}

function types(): Save {
  return new Save()
    .int('Alpha', 1)
    .int('Beta', 0)
    .float('Gamma', 2.5)
    .float('Delta', Number.NaN)
    .bool('Epsilon', true)
    .bool('Zeta', false)
    .enum('Eta', 'Complete')
    .intArray('Theta', [1, 2, 3])
    .floatArray('Iota', [0.5, 1.5])
    .string16('Kappa', 'abc')
    .uint('Lambda', 7)
    .int64('Mu', 3n)
    .float('Nu', -0)
    .uint64('Xi', 2n)
    .int('Pi', 100)
    .int('Rho', 1000)
    .at(0x0000_000a, 5)
    .int('Npc_Hylia_001_IsGetHeartPiece', 1)
    .enum('Step_SubEvent_GhostShop', 'Complete')
    .int('GhostShop_CouponNum', 1000)
    .int('DefeatedEnemyNum.Enemy_DungeonBoss_Ganon', 1)
    .enum('Step_Get_Epona', 'Complete')
    .bool('KakarikoVillage_GatheringTokenGold_GetReward50', true)
    .at(0x7001_f17c, 1)
    .flags([FLAG, OTHER_FLAG]);
}

const CASES: Case[] = [
  {
    name: 'types',
    save: types(),
    corpus: true,
    rules: [
      { name: 'Alpha' },
      { name: 'Beta' },
      { name: 'Missing' },
      { always: true },
      { always: false },
      { b64: '0x3F93661D8E17C1D0' },
      { b64: '0x3F93661D8E17C1D1' },
      { name: 'Gamma', gte: 2 },
      { name: 'Gamma', lte: 2 },
      { name: 'Gamma', gte: 2, lte: 3 },
      { name: 'Delta', gte: 0 },
      { name: 'Delta', lte: 0 },
      { name: 'Epsilon', eq: true },
      { name: 'Epsilon', eq: false },
      { name: 'Eta', eq: 'Complete' },
      { name: 'Eta', eq: 'Incomplete' },
      { name: 'Kappa', eq: 'abc' },
      { name: 'Alpha', eq: 1 },
      { name: 'Alpha', eq: 2 },
      { name: 'Theta', index: 1 },
      { name: 'Theta', index: 3 },
      { name: 'Theta', index: -1 },
      { name: 'Theta', index: 1.5 },
      { name: 'Gamma', index: 0 },
      { name: 'Eta', in: ['Complete'] },
      { name: 'Eta', in: ['Incomplete'] },
      { name: 'Kappa', in: ['abc'] },
      { name: 'Mu', gte: 3 },
      { name: 'Xi', lte: 2 },
      { name: 'Nu', gte: 0 },
      { key: '0x0000000a', gte: 5 },
      { key: '0x0000000a', lte: 4 },
      { name: 'Iota', index: 1, gte: 1.5 },
      { name: 'Alpha', gte: 1 },
      { name: 'Beta', gte: 1 },
      { name: 'Lambda', lte: 7 },
    ],
  },
  {
    name: 'combos',
    save: types(),
    rules: [
      { any: [{ name: 'Beta' }, { name: 'Missing' }] },
      { any: [{ name: 'Beta' }, { name: 'Alpha' }] },
      { any: [{ name: 'Beta' }, { name: 'Zeta' }] },
      { any: [] },
      { all: [{ name: 'Alpha' }, { name: 'Missing' }] },
      { all: [{ name: 'Beta' }, { name: 'Missing' }] },
      { all: [{ name: 'Alpha' }, { name: 'Epsilon' }] },
      { all: [] },
      { count: [{ name: 'Alpha' }, { name: 'Missing' }, { name: 'Beta' }], gte: 2 },
      { count: [{ name: 'Alpha' }, { name: 'Missing' }, { name: 'Beta' }], gte: 1 },
      { count: [{ name: 'Beta' }, { name: 'Zeta' }], gte: 1 },
      { sum: ['Alpha', 'Pi'], gte: 1 },
      { sum: ['Alpha', 'Missing'], gte: 1 },
      { sum: ['Beta', 'Zeta'], gte: 1 },
      { sum: ['Gamma', 'Alpha'], gte: 3.5 },
      { any: [{ all: [{ name: 'Alpha' }, { name: 'Epsilon' }] }, { count: [{ name: 'Beta' }, { name: 'Zeta' }], gte: 1 }] },
      { all: [{ any: [{ name: 'Missing' }, { name: 'Alpha' }] }, { b64: '0x0000000000000001' }] },
    ],
  },
  {
    name: 'counters',
    save: types().int('Points', 1000).int('Small', 50).bool('Flag', true).int('Flagged', 3),
    corpus: true,
    rules: [],
    counters: [
      { value: { name: 'Points' }, pointsPer: 100 },
      { value: { name: 'Points' }, pointsPer: 100, cap: 5 },
      { value: { name: 'Points' } },
      { value: { name: 'Small' }, pointsPer: 100 },
      { value: { name: 'Small' }, pointsPer: 0 },
      { value: { name: 'Missing' } },
      { value: { name: 'Points' }, atLeast: [{ when: { name: 'Flag' }, value: 5 }] },
      { value: { name: 'Missing' }, atLeast: [{ when: { name: 'Flag' }, value: 5 }] },
      { value: { name: 'Missing' }, atLeast: [{ when: { name: 'Beta' }, value: 5 }] },
      { value: { name: 'Flagged' }, cap: 2 },
      { value: { name: 'Gamma' } },
      { countOf: [{ name: 'Alpha' }, { name: 'Beta' }, { name: 'Epsilon' }] },
      { countOf: [{ name: 'Alpha' }, { name: 'Missing' }], atLeast: [{ when: { name: 'Flag' }, value: 4 }] },
      { countOf: [{ name: 'Missing' }] },
      { countOf: [], cap: 0 },
      { value: { name: 'Flagged' }, atLeast: [{ when: { always: true }, value: 9 }], cap: 4 },
    ],
  },
];

function keysOf(rule: Rule): string {
  const keys = [...ruleKeys(rule)];
  const hashes = keys.filter((k): k is number => typeof k === 'number').sort((a, b) => a - b);
  const flags = keys.filter((k): k is string => typeof k === 'string')
    .map(k => `b64:${BigInt(k.slice(4)).toString(16).padStart(16, '0')}`)
    .sort();
  const tokens = [...hashes.map(hex8), ...flags];
  return tokens.length === 0 ? '-' : tokens.join(',');
}

function answer(c: Case, game: GameDataFile): string[] {
  const lines: string[] = [`case ${c.name}`];
  c.rules.forEach((rule, i) => lines.push(`rule ${i} ${evaluate(rule, game)} ${keysOf(rule)}`));
  c.counters?.forEach((counter, i) => {
    const n = evaluateCounter(counter, game);
    lines.push(`counter ${i} ${n === null ? '-' : f64bits(n)}`);
  });
  if (c.corpus) {
    const mapping = JSON.parse(readFileSync(join(here, '..', 'data', 'save-mapping.json'), 'utf8')) as {
      entries: Record<string, { detect: Rule }>;
      counters: Record<string, CounterRule>;
    };
    for (const name of Object.keys(mapping.entries).sort()) {
      lines.push(`corpus ${name} ${evaluate(mapping.entries[name].detect, game)}`);
    }
    for (const name of Object.keys(mapping.counters).sort()) {
      const n = evaluateCounter(mapping.counters[name], game);
      lines.push(`corpuscounter ${name} ${n === null ? '-' : f64bits(n)}`);
    }
  }
  return lines;
}

const here = dirname(fileURLToPath(import.meta.url));

function main(): void {
  const out = join(here, '..', 'fixtures', 'mapping');
  mkdirSync(out, { recursive: true });
  const lines: string[] = [];
  const manifest: { name: string; save: string; rules: Rule[]; counters: CounterRule[]; corpus: boolean }[] = [];
  for (const c of CASES) {
    const file = `${c.name}.bin`;
    writeFileSync(join(out, file), c.save.build());
    const game = parseGameData(c.save.build());
    lines.push(...answer(c, game));
    manifest.push({ name: c.name, save: file, rules: c.rules, counters: c.counters ?? [], corpus: c.corpus === true });
  }
  writeFileSync(join(out, 'cases.json'), `${JSON.stringify({ cases: manifest }, null, 2)}\n`);
  writeFileSync(join(out, 'answers.txt'), `${lines.join('\n')}\n`);
}

main();
