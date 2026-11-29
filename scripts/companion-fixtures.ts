import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { companionProgress, extendChecklist, type CompanionData } from '../src/core/companion.js';
import type { ChecklistFile, MappingFile } from '../src/core/tracker.js';
import { keyOf, type Rule } from '../src/gamedata/detect.js';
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

  string16(hash: number, text: string): this { return this.data('String16', hash, fixed(text, 16)); }

  int64(hash: number, value: bigint): this { return this.data('Int64', hash, le64(value)); }
  uint64(hash: number, value: bigint): this { return this.data('UInt64', hash, le64(value)); }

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
const dir = join(root, 'fixtures', 'companion');

const h = (name: string) => keyOf({ name });

const item = (id: string, number: number, name: string, chapter?: string) =>
  chapter ? { id, number, name, chapter, iconId: 'fixture' } : { id, number, name, iconId: 'fixture' };

const leaf = (name: string, extra: Record<string, unknown> = {}): Rule => ({ name, ...extra } as Rule);
const entry = (label: string, detect: Rule | null) => ({ label, detect, confidence: 'likely' as const, evidence: 'fixture' });

const synthCompanion: CompanionData = {
  enemyCounters: [murmur3('Enemy_Scrub_Mad'), murmur3('Enemy_Dekubaba')],
  statues: [
    { actor: 'Enemy_Stalfos_Weak', key: 0xa1, requires: [0xb1], boss: true },
    { actor: 'Enemy_Dekubaba', key: 0, requires: [0xb2], boss: false },
    { actor: 'Enemy_Poe_Big', requires: [], boss: true },
    { actor: 'Enemy_Unknown_Thing', requires: [], boss: false },
  ],
  rematches: [
    { id: 0x695a031e, completed: 0xa5, timeKeys: [{ field: murmur3('BestTimeFrame'), key: 0xc1 }] },
    { id: 1, actor: 'EnemyTeam_Twinrova', completed: 0, timeKeys: [] },
    {
      id: 0x9c44144a,
      actor: 'Enemy_MiddleBoss_GerudoThief',
      timeKeys: [{ field: 123, key: 0xc2 }, { field: murmur3('BestTimeFrame'), key: 0xc3 }],
    },
    { id: 2, timeKeys: [] },
  ],
  chests: [
    { hash: 0xd1, stage: 'KokiriForest', item: 'Item_Heart_Piece' },
    { hash: 0xd2, stage: 'SomeWeirdRoom', item: '' },
    { hash: 0xd3 },
  ],
  notes: [{ hash: 0xe1, stage: 'Market', item: 'Fixture note A' }],
  scarecrows: [{ hash: 0xe2 }],
  grottos: [{ hash: 0xe3, stage: 'HyruleField' }, { hash: 0xe4 }],
};

const synthChecklist: ChecklistFile = {
  categories: [
    {
      id: 'masks', label: 'Máscaras', part: 'A', countsToward100: true, kind: 'list',
      items: [item('masks.keaton', 1, 'Keaton Mask', 'Mercado'), item('masks.skull', 2, 'Skull Mask')],
    },
    {
      id: 'side_quests', label: 'Missões secundárias', part: 'A', countsToward100: true, kind: 'list',
      items: [
        item('side_quests.to_the_great_fairy', 1, 'To the Great Fairy'),
        item('side_quests.other', 2, 'Other Quest'),
      ],
    },
    {
      id: 'great_fairies', label: 'Grandes Fadas', part: 'A', countsToward100: true, kind: 'list',
      items: [item('great_fairies.one', 1, 'Great Fairy One'), item('great_fairies.two', 2, 'Great Fairy Two')],
    },
    {
      id: 'heart_pieces', label: 'Pedaços de coração', part: 'A', countsToward100: true, kind: 'list',
      items: [item('heart_pieces.029', 29, 'Heart Piece 29')],
    },
  ],
};

const synthMapping: MappingFile = {
  entries: {
    'masks.keaton': entry('Keaton Mask', leaf('Fixture_Keaton')),
    'masks.skull': entry('Skull Mask', null),
    'side_quests.to_the_great_fairy': entry('To the Great Fairy', { always: true }),
    'side_quests.other': entry('Other Quest', null),
    'great_fairies.one': entry('Great Fairy One', leaf('Fixture_Fairy_One')),
    'great_fairies.two': entry('Great Fairy Two', null),
    'heart_pieces.029': entry('Heart Piece 29', leaf('Fixture_Heart_029')),
  },
  counters: {},
  derived: {
    maxHearts: { name: 'Fixture_MaxLife', scale: 0.25 },
    heartPiecesHeld: { name: 'Fixture_Pieces' },
    goldSkulltulaTokens: { name: 'Fixture_Tokens' },
    skulltulaRewards: { list: [[10, 'Adult Wallet'], [20, 'Echo Gem']] },
  },
};

const saveFiles: [string, Buffer][] = [
  ['prog-vars.bin', new Builder()
    .int(h('PlayerStatus.CurrentRupee'), 250)
    .int(0xe573f564, 3600)
    .uint(h('Enemy_Scrub_Mad'), 7)
    .float(h('Enemy_Dekubaba'), 3)
    .bool(h('IsVisitLocation.Market'), true)
    .bool(h('IsVisitLocation.KakarikoVillage'), true)
    .int(h('IsVisitLocation.ZoraRiver'), 1)
    .int(h('MiniGame_HitTarget_BestScore'), 42)
    .float(h('MiniGame_HitTarget_Kakariko_BestScore'), 12.5)
    .bool(h('DreamBossStage_HaveRecordedTime_BossRush'), true)
    .int(h('DreamWorld_BossRushBestTime'), 5000)
    .bool(h('DreamBossStage_HaveRecordedTime_BossRush_01'), false)
    .enum(h('Step_Meet_DekuTree'), murmur3('Complete'))
    .enum(h('Step_Get_StoneOfForest'), murmur3('NotReady'))
    .int(h('Step_Goto_HyruleCastle'), 7)
    .bool(h('Step_Defeat_Ganon'), true)
    .int(0xc1, 60)
    .uint(0xc3, 90)
    .build()],
  ['prog-int64.bin', new Builder()
    .int64(h('PlayerStatus.CurrentRupee'), 2n)
    .int64(0xa6454431, 4n)
    .uint64(0x4ac3ff5d, 5n)
    .int64(0x2a24450a, -3n)
    .build()],
  ['prog-mask-evidence.bin', new Builder()
    .bool(h('IsGet.Armor_Child_Mask_Skull'), true)
    .bool(h('IsGet.Armor_Child_Mask_Spooky'), true)
    .bool(h('IsGet.Armor_Child_Mask_Bunny'), false)
    .bool(h('IsAfterSell_Mask_Bunny'), false)
    .build()],
  ['prog-mask-step-zero.bin', new Builder()
    .enum(h('Step_SubEvent_MaskSalesman'), murmur3('Step02'))
    .bool(h('IsGet.Armor_Child_Mask_Truth'), true)
    .build()],
  ['prog-empty.bin', new Builder().int(0x1234, 1).build()],
];

const saves = new Map<string, GameDataFile>();
for (const [name, buf] of saveFiles) saves.set(name, parseGameData(buf));

function save(name: string): GameDataFile {
  const cached = saves.get(name);
  if (cached) return cached;
  const parsed = parseGameData(readFileSync(join(dir, name)));
  saves.set(name, parsed);
  return parsed;
}

const companionRoot = (spec: string) =>
  spec === 'real' ? join(root, 'data', 'companion.json') : join(dir, spec);
const loadChecklist = (spec: string) =>
  JSON.parse(readFileSync(spec === 'real' ? join(root, 'data', 'checklist.json') : join(dir, spec), 'utf8')) as ChecklistFile;
const loadMapping = (spec: string) =>
  JSON.parse(readFileSync(spec === 'real' ? join(root, 'data', 'save-mapping.json') : join(dir, spec), 'utf8')) as MappingFile;
const loadCompanion = (spec: string) =>
  JSON.parse(readFileSync(companionRoot(spec), 'utf8')) as CompanionData;

const text = (s: string | null | undefined) =>
  s === null || s === undefined ? '-' : s === '' ? '_' : [...s].map(c => c.codePointAt(0)!).join(',');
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
  companion: string;
  checklist: string;
  mapping: string;
  saves: string[];
};

const cases: CaseSpec[] = [
  {
    name: 'real',
    companion: 'real',
    checklist: 'real',
    mapping: 'real',
    saves: ['../tracker/real-b.bin'],
  },
  {
    name: 'synth',
    companion: 'synth/companion.json',
    checklist: 'synth/checklist.json',
    mapping: 'synth/mapping.json',
    saves: saveFiles.map(([name]) => name),
  },
];

const PROGRESS_FIELDS = ['rupees', 'playSeconds', 'jumps', 'rolls', 'swings', 'enemies', 'maskSales'] as const;

function dump(spec: CaseSpec): string[] {
  const checklist = loadChecklist(spec.checklist);
  const mapping = loadMapping(spec.mapping);
  const base = JSON.parse(JSON.stringify(mapping)) as MappingFile;
  const data = loadCompanion(spec.companion);
  extendChecklist(checklist, mapping, data);
  const lines: string[] = [`case ${spec.name}`];
  checklist.categories.forEach((cat, index) => {
    lines.push(['cat', index, cat.id, cat.part, cat.kind, bit(cat.countsToward100), text(cat.label), cat.items.length].join(' '));
    cat.items.forEach((it, at) => {
      lines.push(['item', cat.id, at, text(it.id), num(it.number), text(it.name), text(it.iconId), text(it.chapter), text(it.where)].join(' '));
    });
  });
  for (const id of Object.keys(mapping.entries).sort()) {
    if (JSON.stringify(base.entries[id]) === JSON.stringify(mapping.entries[id])) continue;
    const e = mapping.entries[id]!;
    lines.push(['map', text(id), text(e.label), renderRule(e.detect), text(e.confidence), text(e.evidence)].join(' '));
  }
  for (const name of spec.saves) {
    const progress = companionProgress(data, save(name));
    lines.push(`save ${name}`);
    for (const field of PROGRESS_FIELDS) lines.push(`prog ${field} ${num(progress[field])}`);
    lines.push(`prog visited ${progress.visited.length ? progress.visited.join(',') : '-'}`);
    for (const id of Object.keys(progress.minigameScores).sort()) {
      lines.push(`prog score ${id} ${num(progress.minigameScores[id])}`);
    }
    for (const trial of progress.trials) {
      lines.push(['prog', 'trial', trial.id, text(trial.label), bit(trial.done), num(trial.frames)].join(' '));
    }
    for (const rematch of progress.rematches) lines.push(['prog', 'rematch', rematch.id, num(rematch.frames)].join(' '));
    for (const chapter of progress.chapters) {
      lines.push(['prog', 'chapter', chapter.id, text(chapter.title)].join(' '));
      chapter.stages.forEach((stage, at) => {
        lines.push(['prog', 'stage', chapter.id, at, text(stage.label), bit(stage.done), bit(stage.started)].join(' '));
      });
    }
  }
  return lines;
}

mkdirSync(join(dir, 'synth'), { recursive: true });
for (const [name, buf] of saveFiles) writeFileSync(join(dir, name), buf);
writeFileSync(join(dir, 'synth', 'companion.json'), JSON.stringify(synthCompanion, null, 2) + '\n');
writeFileSync(join(dir, 'synth', 'checklist.json'), JSON.stringify(synthChecklist, null, 2) + '\n');
writeFileSync(join(dir, 'synth', 'mapping.json'), JSON.stringify(synthMapping, null, 2) + '\n');
writeFileSync(join(dir, 'cases.json'), JSON.stringify(cases, null, 2) + '\n');
writeFileSync(join(dir, 'answers.txt'), cases.flatMap(dump).join('\n') + '\n');
