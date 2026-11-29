import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import type { LearnedGroup } from '../src/core/pools.js';
import { Tracker, type ChecklistFile, type MappingFile } from '../src/core/tracker.js';
import { keyOf, ruleKeys, type Rule } from '../src/gamedata/detect.js';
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

class Builder {
  version = 0x002d80eb;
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

  private inline(type: TypeName, hash: number, value: number): this {
    return this.add(type, hash, value >>> 0);
  }

  private data(type: TypeName, hash: number, payload: Buffer): this {
    return this.add(type, hash, payload);
  }

  bool(hash: number, value: boolean): this { return this.inline('Bool', hash, value ? 1 : 0); }
  int(hash: number, value: number): this { return this.inline('Int', hash, value); }
  float(hash: number, value: number): this { return this.inline('Float', hash, f32(value).readUInt32LE(0)); }
  enum(hash: number, value: number): this { return this.inline('Enum', hash, value); }
  uint(hash: number, value: number): this { return this.inline('UInt', hash, value); }

  intArray(hash: number, values: number[]): this {
    return this.data('IntArray', hash, le32(values.length, ...values));
  }

  vector2(hash: number, x: number, y: number): this {
    return this.data('Vector2', hash, Buffer.concat([f32(x), f32(y)]));
  }

  vector3(hash: number, x: number, y: number, z: number): this {
    return this.data('Vector3', hash, Buffer.concat([f32(x), f32(y), f32(z)]));
  }

  string16(hash: number, text: string): this { return this.data('String16', hash, fixed(text, 16)); }

  binary(hash: number, bytes: Buffer): this {
    return this.data('Binary', hash, Buffer.concat([le32(bytes.length), bytes]));
  }

  int64(hash: number, value: bigint): this { return this.data('Int64', hash, le64(value)); }
  uint64(hash: number, value: bigint): this { return this.data('UInt64', hash, le64(value)); }

  bool64(hash: number, keys: bigint[]): this {
    const sorted = [...keys].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
    return this.data('Bool64bitKey', hash, Buffer.concat(sorted.map(le64)));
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

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const dir = join(root, 'fixtures', 'tracker');

const h = (name: string) => keyOf({ name });
const flag = (n: number) => '0x' + n.toString(16).toUpperCase().padStart(16, '0');
const flagsKey = h('Fixture_Flags');

const A1 = 0xa1;
const A2 = 0xa2;
const A3 = 0xa3;
const A4 = 0xa4;
const A5 = 0xa5;
const A6 = 0xa6;
const B1 = 0xb1;
const B2 = 0xb2;
const B3 = 0xb3;
const B4 = 0xb4;
const C1 = 0xc1;
const C2 = 0xc2;
const C3 = 0xc3;

const forcedKeys = new Set([
  h('PlayerStatus.MaxLife'),
  h('PouchData.Obj_Heart_Piece.StockNum'),
  h('PouchData.Item_Token_Gold.StockNum'),
  h('GhostShop_CouponNum'),
]);

function synthEmpty(): Buffer {
  return new Builder()
    .int(h('Synth_Shared_Int'), 5)
    .float(h('Synth_Tie_Float'), 0.0625)
    .enum(h('Synth_Mode'), murmur3('Empty'))
    .intArray(h('Synth_List'), [1, 2, 3])
    .int(h('Synth_Gone'), 4)
    .string16(h('Synth_Gone_Text'), 'bye')
    .int(h('Synth_Sum_B'), 6)
    .build();
}

function synthFull(): Buffer {
  return new Builder()
    .int(h('Synth_Shared_Int'), 7)
    .float(h('Synth_Tie_Float'), 0.1875)
    .enum(h('Synth_Mode'), murmur3('Complete'))
    .intArray(h('Synth_List'), [1, 9, 3, 4])
    .float(h('Fixture_MaxLife'), 28)
    .int(h('Fixture_Pieces'), 3)
    .int(h('Fixture_Tokens'), 15)
    .int(h('Synth_Container'), 1)
    .int(h('Synth_Sum_B'), 6)
    .int(h('Synth_Presence'), 1)
    .int(0xa5a5, 2)
    .bool(h('Synth_Bool'), true)
    .string16(h('Synth_Text'), 'hi')
    .vector2(h('Synth_V2'), 1.5, -0.25)
    .int(h('Synth_NewOnly'), 9)
    .vector3(h('Synth_Position'), 0, 0, 0)
    .int(h('Synth_Random_Roll'), 1)
    .int(h('Synth_EndTime'), 1)
    .binary(h('Synth_Binary'), Buffer.from([1, 2, 3]))
    .int64(h('Synth_Int64'), 1n)
    .uint64(h('Synth_UInt64'), 1n)
    .uint(h('Synth_UInt'), 1)
    .int(h('Synth_Camera_Speed'), 1)
    .bool64(flagsKey, [A1, A5, B1, B2, C1].map(BigInt))
    .build();
}

function synthOne(): Buffer {
  return new Builder()
    .float(h('Fixture_MaxLife'), 13)
    .int(h('Fixture_Pieces'), 0)
    .int(h('Fixture_Tokens'), 1)
    .bool64(flagsKey, [B4].map(BigInt))
    .build();
}

const realChecklist = JSON.parse(readFileSync(join(root, 'data', 'checklist.json'), 'utf8')) as ChecklistFile;
const realMapping = JSON.parse(readFileSync(join(root, 'data', 'save-mapping.json'), 'utf8')) as MappingFile;
const realItemIds = realChecklist.categories.flatMap(c => c.items.map(i => i.id));

function realSave(mod: number): Buffer {
  const builder = new Builder();
  const keys = new Set<number>();
  const flags: bigint[] = [];
  realItemIds.forEach((id, index) => {
    if (index % mod) return;
    const rule = realMapping.entries[id]?.detect;
    if (!rule) return;
    for (const k of ruleKeys(rule)) {
      if (typeof k === 'number') {
        if (!forcedKeys.has(k)) keys.add(k);
      } else {
        const v = BigInt(k.slice(4));
        if (!flags.includes(v)) flags.push(v);
      }
    }
  });
  for (const k of keys) builder.int(k, 1);
  if (flags.length) builder.bool64(flagsKey, flags);
  return builder
    .float(h('PlayerStatus.MaxLife'), mod === 3 ? 28 : 24)
    .int(h('PouchData.Obj_Heart_Piece.StockNum'), 3)
    .int(h('PouchData.Item_Token_Gold.StockNum'), 15)
    .int(h('GhostShop_CouponNum'), 1000)
    .build();
}

const item = (id: string, number: number, name: string, chapter?: string) =>
  chapter ? { id, number, name, chapter, iconId: 'fixture' } : { id, number, name, iconId: 'fixture' };

const synthChecklist: ChecklistFile = {
  categories: [
    {
      id: 'pool_a', label: 'Pool A', part: 'A', countsToward100: true, kind: 'list',
      items: [
        item('p1', 1, 'Pool A One', 'Fire Temple'),
        item('p2', 2, 'Pool A Two', 'Fire Temple'),
        item('p3', 3, 'Pool A Three', 'Fire Temple'),
        item('p4', 4, 'Pool A Four', 'Water Temple'),
        item('p5', 5, 'Pool A Five', "Dodongo's Cavern"),
      ],
    },
    {
      id: 'pool_b', label: 'Pool B', part: 'A', countsToward100: true, kind: 'list',
      items: [
        item('b1', 1, 'Pool B One', 'Fire Temple'),
        item('b2', 2, 'Pool B Two', 'Fire Temple'),
        item('b3', 3, 'Pool B Three', "Dodongo's Cavern"),
      ],
    },
    {
      id: 'solo', label: 'Solo', part: 'A', countsToward100: true, kind: 'list',
      items: [
        item('s-b64', 1, 'Solo Flag'),
        item('s-gte', 2, 'Solo Gte'),
        item('s-eq', 3, 'Solo Eq'),
        item('s-missing', 4, 'Solo Missing'),
        item('s-null', 5, 'Solo Null'),
        item('s-always', 6, 'Solo Always'),
        item('s-index', 7, 'Solo Index'),
        item('s-index-out', 8, 'Solo Index Out'),
        item('s-tie', 9, 'Solo Tie'),
        item('s-sum', 10, 'Solo Sum'),
        item('s-any', 11, 'Solo Any'),
        item('s-all', 12, 'Solo All'),
        item('s-count', 13, 'Solo Count'),
        item('s-in', 14, 'Solo In'),
        item('s-lte', 15, 'Solo Lte'),
        item('s-gone', 16, 'Solo Gone'),
        item('s-gone-text', 17, 'Solo Gone Text'),
        item('s-new', 18, 'Solo New'),
        item('s-key', 19, 'Solo Key'),
      ],
    },
    {
      id: 'skulltula_rewards', label: 'Skulltula Rewards', part: 'B', countsToward100: false, kind: 'list',
      items: [
        item('r1', 1, "Adult's Wallet"),
        item('r2', 2, 'Echo Gem'),
        item('r3', 3, "Giant's Wallet"),
      ],
    },
    {
      id: 'heart_pieces', label: 'Heart Pieces', part: 'A', countsToward100: true, kind: 'list',
      items: [item('hp1', 1, 'Heart Piece One'), item('hp2', 2, 'Heart Piece Two')],
    },
    {
      id: 'heart_containers', label: 'Heart Containers', part: 'A', countsToward100: true, kind: 'list',
      items: [item('hc1', 1, 'Heart Container One')],
    },
    {
      id: 'gold_skulltulas', label: 'Gold Skulltulas', part: 'A', countsToward100: true, kind: 'list',
      items: [item('gs1', 1, 'Gold Skulltula One'), item('gs2', 2, 'Gold Skulltula Two')],
    },
    { id: 'poes', label: 'Big Poes', part: 'B', countsToward100: true, kind: 'counter', max: 3, items: [] },
  ],
};

const b64 = (n: number): Rule => ({ b64: flag(n) });
const leaf = (name: string, extra: Record<string, unknown> = {}): Rule => ({ name, ...extra } as Rule);
const entry = (label: string, detect: Rule | null) => ({ label, detect, confidence: 'likely' as const, evidence: 'fixture' });

const synthMapping: MappingFile = {
  entries: {
    p1: entry('Pool A One', { count: [A2, A3, A4, A5, A6].map(b64), gte: 1 }),
    p2: entry('Pool A Two', { count: [A2, A3, A4, A5, A6].map(b64), gte: 2 }),
    p3: entry('Pool A Three', { count: [A2, A3, A4, A5, A6].map(b64), gte: 3 }),
    p4: entry('Pool A Four', { count: [A2, A3, A4, A5, A6].map(b64), gte: 4 }),
    p5: entry('Pool A Five', { count: [A2, A3, A4, A5, A6].map(b64), gte: 5 }),
    b1: entry('Pool B One', { count: [C1, C2, C3].map(b64), gte: 1 }),
    b2: entry('Pool B Two', { count: [C1, C2, C3].map(b64), gte: 2 }),
    b3: entry('Pool B Three', { count: [C1, C2, C3].map(b64), gte: 3 }),
    's-b64': entry('Solo Flag', b64(A1)),
    's-gte': entry('Solo Gte', leaf('Synth_Shared_Int', { gte: 2 })),
    's-eq': entry('Solo Eq', leaf('Synth_Mode', { eq: 'Complete' })),
    's-null': entry('Solo Null', null),
    's-always': entry('Solo Always', { always: true }),
    's-index': entry('Solo Index', leaf('Synth_List', { index: 1, gte: 5 })),
    's-index-out': entry('Solo Index Out', leaf('Synth_List', { index: 9, gte: 1 })),
    's-tie': entry('Solo Tie', leaf('Synth_Tie_Float', { gte: 0.1 })),
    's-sum': entry('Solo Sum', { sum: ['Synth_Shared_Int', 'Synth_Sum_B'], gte: 12 }),
    's-any': entry('Solo Any', { any: [leaf('Synth_Presence'), b64(A2)] }),
    's-all': entry('Solo All', { all: [leaf('Synth_Presence'), leaf('Synth_Shared_Int', { gte: 2 })] }),
    's-count': entry('Solo Count', { count: [b64(A1), leaf('Synth_Shared_Int', { gte: 999 })], gte: 1 }),
    's-in': entry('Solo In', leaf('Synth_Mode', { in: ['Complete', 'Empty'] })),
    's-lte': entry('Solo Lte', leaf('Synth_Shared_Int', { lte: 5 })),
    's-gone': entry('Solo Gone', leaf('Synth_Gone')),
    's-gone-text': entry('Solo Gone Text', leaf('Synth_Gone_Text')),
    's-new': entry('Solo New', leaf('Synth_NewOnly', { gte: 1 })),
    's-key': entry('Solo Key', { key: '0x0000A5A5', eq: 2 }),
    r1: entry("Adult's Wallet", leaf('Synth_Missing_R1')),
    r2: entry('Echo Gem', leaf('Synth_Missing_R2')),
    r3: entry("Giant's Wallet", { always: true }),
    hp1: entry('Heart Piece One', leaf('Synth_HP_One')),
    hp2: entry('Heart Piece Two', leaf('Synth_HP_Two', { gte: 1 })),
    hc1: entry('Heart Container One', leaf('Synth_Container')),
    gs1: entry('Gold Skulltula One', leaf('Synth_Token_One')),
    gs2: entry('Gold Skulltula Two', leaf('Synth_Token_Two', { gte: 1 })),
  },
  counters: {
    poes: {
      countOf: [b64(B1), b64(B2), b64(B3)],
      cap: 3,
      atLeast: [{ when: b64(B4), value: 2 }],
      confidence: 'likely',
      evidence: 'fixture',
    },
  },
  derived: {
    maxHearts: { name: 'Fixture_MaxLife', scale: 0.25 },
    heartPiecesHeld: { name: 'Fixture_Pieces' },
    goldSkulltulaTokens: { name: 'Fixture_Tokens' },
    skulltulaRewards: { list: [[10, "Adult's Wallet"], [20, 'Echo Gem'], [30, "Giant's Wallet"]] },
  },
};

const saves = new Map<string, GameDataFile>();
const saveFiles: [string, Buffer][] = [
  ['real-a.bin', realSave(4)],
  ['real-b.bin', realSave(3)],
  ['synth-empty.bin', synthEmpty()],
  ['synth-full.bin', synthFull()],
  ['synth-one.bin', synthOne()],
];
for (const [name, buf] of saveFiles) saves.set(name, parseGameData(buf));

const loadChecklist = (spec: string) =>
  spec === 'real' ? realChecklist : (JSON.parse(readFileSync(join(dir, spec), 'utf8')) as ChecklistFile);
const loadMapping = (spec: string) =>
  spec === 'real' ? realMapping : (JSON.parse(readFileSync(join(dir, spec), 'utf8')) as MappingFile);

const text = (s: string | null | undefined) =>
  s === null || s === undefined ? '-' : s === '' ? '_' : [...s].map(c => c.codePointAt(0)!).join(',');
const texts = (list: string[]) => list.map(text).join(';');
const bit = (v: boolean | undefined) => (v ? '1' : '0');

function bits(n: number): string {
  const buf = Buffer.alloc(8);
  buf.writeDoubleLE(n);
  return buf.readBigUInt64LE(0).toString(16).padStart(16, '0');
}

const num = (n: number | null | undefined) => (n === null || n === undefined ? '-' : Number.isInteger(n) ? String(n) : bits(n));

const normFlag = (f: string) => '0x' + BigInt(f).toString(16).toUpperCase().padStart(16, '0');

const eq = (v: number | boolean | string | undefined) =>
  v === undefined ? '-' : typeof v === 'number' ? `n${num(v)}` : typeof v === 'boolean' ? `b${bit(v)}` : `s${text(v)}`;

function renderRule(rule: Rule | null | undefined): string {
  if (!rule) return '-';
  if ('always' in rule) return `always:${bit(rule.always)}`;
  if ('b64' in rule) return `b64:${normFlag(rule.b64)}`;
  if ('any' in rule) return `any:${rule.any.map(renderRule).join('|')}`;
  if ('all' in rule) return `all:${rule.all.map(renderRule).join('|')}`;
  if ('count' in rule) return `count:${num(rule.gte)}:${rule.count.map(renderRule).join('|')}`;
  if ('sum' in rule) return `sum:${num(rule.gte)}:${rule.sum.join('|')}`;
  return `leaf:${rule.name ?? '-'}:${rule.key ?? '-'}:${num(rule.index)}:${num(rule.gte)}:${num(rule.lte)}:${eq(rule.eq)}:${rule.in ? rule.in.join('|') : '-'}`;
}

type CaseSpec = {
  name: string;
  checklist: string;
  mapping: string;
  current: string;
  previous?: string;
  manual?: Record<string, boolean>;
  learned?: LearnedGroup[];
  identHere?: string[][];
  names?: [string, string][];
  enumNames?: [string, string][];
};

const realTracker = new Tracker(realChecklist, realMapping);
const realStates = realTracker.evaluate(saves.get('real-b.bin')!).categories.flatMap(c => c.items);
const realYes = realStates.find(i => i.state === 'yes')!;
const realNo = realStates.find(i => i.state === 'no')!;

const cases: CaseSpec[] = [
  {
    name: 'real',
    checklist: 'real',
    mapping: 'real',
    previous: 'real-a.bin',
    current: 'real-b.bin',
    manual: { [realYes.id]: true, [realNo.id]: true },
  },
  {
    name: 'synth-new',
    checklist: 'synth/checklist.json',
    mapping: 'synth/mapping.json',
    current: 'synth-one.bin',
    manual: { 's-lte': true },
  },
  {
    name: 'synth-pair',
    checklist: 'synth/checklist.json',
    mapping: 'synth/mapping.json',
    previous: 'synth-empty.bin',
    current: 'synth-full.bin',
    manual: { 's-null': true, 's-gte': true },
    names: [['Synth_Text', 'FriendshipName'], ['Synth_Camera_Speed', 'CameraSpeed']],
    enumNames: [['Complete', 'CMPL']],
  },
  {
    name: 'synth-learned',
    checklist: 'synth/checklist.json',
    mapping: 'synth/mapping.json',
    previous: 'synth-empty.bin',
    current: 'synth-full.bin',
    learned: [
      { flags: [flag(A2)], items: ['p1'] },
      { flags: [flag(A3), flag(A4)], items: ['p2', 'p4'], at: '2026-01-02T03:04:05.678Z' },
    ],
    identHere: [[], ['Fire Temple'], ['Water Temple']],
  },
  {
    name: 'synth-auto',
    checklist: 'synth/checklist.json',
    mapping: 'synth/mapping.json',
    previous: 'synth-empty.bin',
    current: 'synth-full.bin',
    learned: [{ flags: [flag(A1)], items: ['b1', 'b2'] }],
  },
];

function dump(spec: CaseSpec): string[] {
  const checklist = loadChecklist(spec.checklist);
  const mapping = loadMapping(spec.mapping);
  const tracker = new Tracker(checklist, mapping, spec.learned ?? []);
  const current = saves.get(spec.current)!;
  const previous = spec.previous ? saves.get(spec.previous) : undefined;
  const lines: string[] = [`case ${spec.name}`];
  const { categories, summary } = tracker.evaluate(current, spec.manual ?? {}, previous);
  for (const cat of categories) {
    lines.push([
      'cat', cat.id, cat.part, cat.kind, bit(cat.countsToward100), num(cat.done), num(cat.total),
      num(cat.value ?? null), num(cat.max ?? null), text(cat.counterConfidence), text(cat.note),
      text(cat.hint), num(cat.hintValues?.n as number | undefined), num(cat.hintValues?.matched as number | undefined),
    ].join(' '));
    for (const it of cat.items) {
      lines.push([
        'item', it.id, it.state, bit(it.manual), bit(it.done), bit(it.justCollected),
        text(it.confidence), num(it.number), text(it.name), text(it.chapter),
      ].join(' '));
    }
  }
  lines.push([
    'sum', num(summary.hearts), num(summary.maxHeartsPossible), num(summary.heartPiecesHeld),
    num(summary.tokens), num(summary.percent), num(summary.doneA), num(summary.totalA),
    num(summary.nextReward?.tokens), text(summary.nextReward?.reward),
  ].join(' '));
  lines.push(`claims ${summary.claimable.length}`);
  for (const reward of summary.claimable) lines.push(['claim', num(reward.tokens), text(reward.reward)].join(' '));
  const ids = Object.keys(tracker.mapping.entries).sort();
  for (const id of ids) {
    const e = tracker.mapping.entries[id]!;
    lines.push(['lentry', id, text(e.label), renderRule(e.detect), text(e.confidence)].join(' '));
    const base = tracker.baseMapping.entries[id];
    if (JSON.stringify(base?.detect) !== JSON.stringify(e.detect)) {
      lines.push(['lev', id, text(e.evidence)].join(' '));
    }
  }
  for (const pool of tracker.pools) lines.push(['pool', pool.flags.join(','), pool.rows.join(',')].join(' '));
  if (previous) {
    for (const here of spec.identHere ?? [undefined]) {
      const { ask, auto } = tracker.identifications(previous, current, here);
      const tag = here === undefined ? 'none' : here.length ? texts(here) : 'empty';
      lines.push(['idn', tag, String(ask.length), String(auto.length)].join(' '));
      for (const a of ask) {
        lines.push([
          'ask', num(a.pick), a.id, a.flags.join(','), a.candidates.map(c => c.id).join(','),
          a.others ? a.others.map(c => c.id).join(',') : '-', text(a.categoryLabel), text(a.area),
        ].join(' '));
      }
      for (const a of auto) lines.push(['auto', a.flags.join(','), a.items.join(','), text(a.area)].join(' '));
    }
    const names = new Map<number, string>((spec.names ?? []).map(([k, v]) => [h(k), v]));
    const enums = new Map<number, string>((spec.enumNames ?? []).map(([k, v]) => [h(k), v]));
    const report = tracker.describeChanges(
      previous, current, 'fixture',
      names.size ? names : undefined,
      enums.size ? enums : undefined,
    );
    for (const row of report.known) {
      lines.push(['chg', row.key, row.type, text(row.old), text(row.new), text(row.name), row.entries ? texts(row.entries) : '-'].join(' '));
    }
    for (const row of report.unknown) {
      lines.push(['unk', row.key, row.type, text(row.old), text(row.new), text(row.name)].join(' '));
    }
    lines.push(`hidden ${num(report.hiddenNoise)}`);
  }
  return lines;
}

mkdirSync(join(dir, 'synth'), { recursive: true });
for (const [name, buf] of saveFiles) writeFileSync(join(dir, name), buf);
writeFileSync(join(dir, 'synth', 'checklist.json'), JSON.stringify(synthChecklist, null, 2) + '\n');
writeFileSync(join(dir, 'synth', 'mapping.json'), JSON.stringify(synthMapping, null, 2) + '\n');
writeFileSync(join(dir, 'cases.json'), JSON.stringify(cases, null, 2) + '\n');
writeFileSync(join(dir, 'answers.txt'), cases.flatMap(dump).join('\n') + '\n');
