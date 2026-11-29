import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  evaluateLogic, lintLogic, locationNeeds, Logic, missingLabel, parseExpr, requirementLabels,
  type LogicFile, type RowRef,
} from '../src/core/logic.js';
import { applyDescriptions, type ChecklistFile, type DescriptionsFile } from '../src/core/tracker.js';
import { keyOf } from '../src/gamedata/detect.js';
import { parseGameData, TYPE_NAMES, type GameDataFile, type TypeName } from '../src/gamedata/parser.js';

type Rec = { hash: number; value: number; payload?: Buffer };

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

  bool(hash: number, value: boolean): this { return this.add('Bool', hash, value ? 1 : 0); }
  int(hash: number, value: number): this { return this.add('Int', hash, value >>> 0); }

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
const dir = join(root, 'fixtures', 'logic');

const h = (name: string) => keyOf({ name });

const realLogic = JSON.parse(readFileSync(join(root, 'data', 'logic.json'), 'utf8')) as LogicFile;
const realChecklist = JSON.parse(readFileSync(join(root, 'data', 'checklist.json'), 'utf8')) as ChecklistFile;
const descriptions = JSON.parse(readFileSync(join(root, 'data', 'descriptions.json'), 'utf8')) as DescriptionsFile;

const miniLogic: LogicFile = {
  start: { child: 'Home', adult: 'Home' },
  canBeAdult: 'false',
  items: { Mid: { name: 'Have.Mid' }, Big: { name: 'Have.Big' }, Key: { name: 'Have.Key' } },
  numbers: {},
  macros: { Loop: 'Loop' },
  regionAliases: {},
  regions: { Home: { exits: { Far: 'Key' } }, Far: { exits: {} } },
  warps: [],
  locations: {},
  progressive: {
    bag: {
      rows: ['capacity#7', 'capacity#8'],
      have: ['Mid', 'Big'],
      sources: [{ name: 'home game', region: 'Home' }, { name: 'far game', region: 'Far' }],
    },
  },
};

const rows: RowRef[] = realChecklist.categories.flatMap(c =>
  c.items.map(i => ({ id: i.id, key: `${c.id}#${i.number}`, chapter: i.chapter })));
const rowKeys = new Set(rows.map(r => r.key));

const text = (s: string | null | undefined) =>
  s === null || s === undefined ? '-' : s === '' ? '_' : [...s].map(c => c.codePointAt(0)!).join(',');
const texts = (xs: string[]) => (xs.length ? xs.map(text).join(';') : '-');
const ageList = (xs: string[]) => (xs.length ? xs.join(',') : '-');
const optBit = (v: boolean | undefined) => (v === undefined ? '-' : v ? '1' : '0');

type Ex = ReturnType<typeof parseExpr>;
function exprText(e: Ex): string {
  switch (e.op) {
    case 'and': return `and(${e.args.map(exprText).join(',')})`;
    case 'or': return `or(${e.args.map(exprText).join(',')})`;
    case 'atom': return `atom:${e.name}`;
    case 'num': return `num:${e.name}>=${e.min}`;
    case 'const': return `const:${e.value ? 1 : 0}`;
  }
}

const files = new Map<string, Buffer>();

function save(name: string, keys: string[], numbers: [string, number][] = []): void {
  const builder = new Builder();
  for (const key of keys) builder.bool(h(key), true);
  for (const [key, value] of numbers) builder.int(h(key), value);
  files.set(name, builder.build());
}

const deku = 'HavePlayedEvent.Dm_Deku_BossOut';
const letter = 'IsGet.Item_ZeldaLetter';
const sword = 'IsGet.Weapon_Sword_Kokiri';
const lullaby = 'IsGet.Item_Melody_ZeldaLullaby';
const ocarina = 'IsGet.Item_Ocarina_Fairy';
const slingshot = 'IsGet.Weapon_Range_SlingShot';
const letterLullaby = [deku, ocarina, letter, lullaby];

save('empty.bin', []);
save('deku.bin', [deku]);
save('zelda.bin', [letter]);
save('sword.bin', [sword]);
save('lullaby.bin', [sword, lullaby]);
save('sword-zelda.bin', [sword, letter]);
save('ranch-base.bin', [deku, ocarina]);
save('ranch.bin', [deku, ocarina, 'Talon_AfterWakeUp']);
save('bag-base.bin', [deku, slingshot]);
save('bag-medium.bin', [deku, slingshot, 'IsGet.Item_BulletBag_Medium']);
save('bag-both.bin', [deku, slingshot, 'IsGet.Item_BulletBag_Medium', 'LostWood_HitTargetOfDekuScrub_FirstClear']);
save('letter-lullaby.bin', letterLullaby);
save('bombs.bin', [...letterLullaby, 'IsGet.Item_BombBag_Small']);
save('shield.bin', ['IsGet.Weapon_Shield_Deku']);
save('tokens-30.bin', [], [['PouchData.Item_Token_Gold.StockNum', 30]]);
save('tokens-50.bin', [], [['PouchData.Item_Token_Gold.StockNum', 50]]);
save('mini-mid.bin', ['Have.Mid']);
save('mini-key.bin', ['Have.Mid', 'Have.Key']);

type CaseSpec = { name: string; data: 'real' | 'mini'; save: string };

const cases: CaseSpec[] = [
  { name: 'empty', data: 'real', save: 'empty.bin' },
  { name: 'deku', data: 'real', save: 'deku.bin' },
  { name: 'zelda', data: 'real', save: 'zelda.bin' },
  { name: 'sword', data: 'real', save: 'sword.bin' },
  { name: 'lullaby', data: 'real', save: 'lullaby.bin' },
  { name: 'sword-zelda', data: 'real', save: 'sword-zelda.bin' },
  { name: 'ranch-base', data: 'real', save: 'ranch-base.bin' },
  { name: 'ranch', data: 'real', save: 'ranch.bin' },
  { name: 'bag-base', data: 'real', save: 'bag-base.bin' },
  { name: 'bag-medium', data: 'real', save: 'bag-medium.bin' },
  { name: 'bag-both', data: 'real', save: 'bag-both.bin' },
  { name: 'letter-lullaby', data: 'real', save: 'letter-lullaby.bin' },
  { name: 'bombs', data: 'real', save: 'bombs.bin' },
  { name: 'shield', data: 'real', save: 'shield.bin' },
  { name: 'tokens-30', data: 'real', save: 'tokens-30.bin' },
  { name: 'tokens-50', data: 'real', save: 'tokens-50.bin' },
  { name: 'real-a', data: 'real', save: '../tracker/real-a.bin' },
  { name: 'real-b', data: 'real', save: '../tracker/real-b.bin' },
  { name: 'mini-empty', data: 'mini', save: 'empty.bin' },
  { name: 'mini-mid', data: 'mini', save: 'mini-mid.bin' },
  { name: 'mini-key', data: 'mini', save: 'mini-key.bin' },
];

type FailSpec = { data: 'real' | 'mini'; save: string; src: string };

const fails: FailSpec[] = [
  { data: 'real', save: 'empty.bin', src: 'NoSuchName' },
  { data: 'real', save: 'empty.bin', src: 'Tokens>=50 and' },
  { data: 'real', save: 'empty.bin', src: '(child' },
  { data: 'real', save: 'empty.bin', src: 'child adult' },
  { data: 'real', save: 'empty.bin', src: 'Foo>=3' },
  { data: 'mini', save: 'empty.bin', src: 'Loop' },
];

const parsed = new Map<string, GameDataFile>();
function loadSave(path: string): GameDataFile {
  const hit = parsed.get(path);
  if (hit) return hit;
  const data = parseGameData(readFileSync(join(dir, path)));
  parsed.set(path, data);
  return data;
}

const dataOf = (spec: string) => (spec === 'mini' ? miniLogic : realLogic);

function mutants(): [string, LogicFile][] {
  const out: [string, LogicFile][] = [];
  const add = (name: string, mutate: (data: LogicFile) => void) => {
    const data = structuredClone(realLogic);
    mutate(data);
    out.push([name, data]);
  };
  add('macro-name', d => { d.macros.Broken = 'NoSuchThing'; });
  add('macro-parse', d => { d.macros.Broken = 'Broken and ('; });
  add('can-be-adult', d => { d.canBeAdult = '(MasterSword'; });
  add('exit-region', d => { d.regions['Kokiri Forest']!.exits.Nowhere = 'true'; });
  add('exit-expr', d => { d.regions['Kokiri Forest']!.exits['Hyrule Field'] = 'NoSuchThing'; });
  add('warp-region', d => { d.warps.push({ to: 'Nowhere', needs: 'true' }); });
  add('warp-expr', d => { d.warps[0]!.needs = 'NoSuchThing'; });
  add('start', d => { d.start.child = 'Nowhere'; });
  add('location-row', d => { d.locations['nope#1'] = { needs: 'true' }; });
  add('location-region', d => { d.locations['heart_pieces#1']!.region = 'Nowhere'; });
  add('location-name', d => { d.locations['heart_pieces#1']!.needs = 'NoSuchThing'; });
  add('category', d => { d.categoryNeeds!.gold_skulltulas = 'NoSuchThing'; });
  add('rows-differ', d => { d.progressive!.seed_bag!.rows = ['capacity#7']; });
  add('progressive-row', d => { d.progressive!.seed_bag!.rows[0] = 'capacity#999'; });
  add('progressive-have', d => { d.progressive!.seed_bag!.have[0] = 'NoSuchThing'; });
  add('progressive-region', d => { d.progressive!.seed_bag!.sources[0]!.region = 'Nowhere'; });
  add('progressive-done', d => { d.progressive!.seed_bag!.sources[0]!.done = 'NoSuchThing'; });
  add('alias', d => { d.regionAliases.Nowhere = 'Nowhere'; });
  add('no-label', d => { delete d.labels!.Explosives; });
  return out;
}

function fixedLines(): string[] {
  const lines: string[] = [];
  for (const name of ['Explosives', 'HookshotItem', 'Tokens 50', 'Tokens 30', 'adult', 'Nope']) {
    lines.push(['label', text(name), text(missingLabel(realLogic, name))].join(' '));
  }
  const labelled = [
    '(child and DinsFireItem and BlastOrSmash) or (adult and Hookshot)',
    'Tokens>=50',
    'child or Hookshot or Hookshot',
    '',
  ];
  for (const src of labelled) lines.push(['labels', text(src), texts(requirementLabels(realLogic, src))].join(' '));
  lines.push(['labels', '-', texts(requirementLabels(realLogic, undefined))].join(' '));
  const sources = ['child and A or adult and B', '(child or adult) and Bombs', 'Tokens>=50', 'true', 'not', 'A and (B or C)'];
  for (const src of sources) lines.push(['expr', text(src), text(exprText(parseExpr(src)))].join(' '));
  for (const row of rows) lines.push(['nav', text(row.key), text(locationNeeds(realLogic, row.key))].join(' '));
  const described = applyDescriptions(realChecklist, descriptions);
  const before = new Map(realChecklist.categories.flatMap(c => c.items).map(i => [i.id, i]));
  for (const category of described.categories) {
    for (const item of category.items) {
      const old = before.get(item.id)!;
      if (old.name === item.name && old.where === item.where) continue;
      lines.push(['desc', text(item.id), text(item.name), text(item.where)].join(' '));
    }
  }
  for (const [name, data] of [['real', realLogic], ['mini', miniLogic]] as [string, LogicFile][]) {
    lines.push(`lint ${name}`);
    for (const err of lintLogic(data, rowKeys).sort()) lines.push(`err ${text(err)}`);
  }
  for (const [name, data] of mutants()) {
    lines.push(`lint ${name}`);
    for (const err of lintLogic(data, rowKeys).sort()) lines.push(`err ${text(err)}`);
  }
  for (const spec of fails) {
    let message = '';
    try {
      new Logic(dataOf(spec.data), loadSave(spec.save)).test(spec.src, 'child');
    } catch (err) {
      message = (err as Error).message;
    }
    lines.push(['fail', spec.data, spec.save, text(spec.src), text(message)].join(' '));
  }
  return lines;
}

function caseLines(spec: CaseSpec): string[] {
  const data = dataOf(spec.data);
  const save = loadSave(spec.save);
  const logic = new Logic(data, save);
  const lines = [
    `case ${spec.name}`,
    `data ${spec.data}`,
    `adult ${logic.canBeAdult() ? 1 : 0}`,
    `reach child ${texts([...logic.reachable('child')].sort())}`,
    `reach adult ${texts([...logic.reachable('adult')].sort())}`,
  ];
  const status = evaluateLogic(data, save, rows);
  for (const row of rows) {
    const s = status.get(row.id);
    if (!s) continue;
    lines.push([
      'row', text(row.key), text(row.id), ageList(s.ages), text(s.region), text(s.needs),
      optBit(s.night), optBit(s.unsure), text(s.note), texts(s.missing),
    ].join(' '));
  }
  return lines;
}

mkdirSync(dir, { recursive: true });
for (const [name, buf] of files) writeFileSync(join(dir, name), buf);
writeFileSync(join(dir, 'mini.json'), JSON.stringify(miniLogic, null, 2) + '\n');
writeFileSync(join(dir, 'cases.json'), JSON.stringify(cases, null, 2) + '\n');
writeFileSync(join(dir, 'answers.txt'), fixedLines().concat(cases.flatMap(caseLines)).join('\n') + '\n');
