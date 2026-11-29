import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import zlib from 'node:zlib';

import { murmur3 } from '../src/gamedata/murmur3.js';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const fixtures = join(root, 'fixtures');
const out = join(fixtures, 'sav');
const game = join(out, 'game');

type Node =
  | { t: 'u32'; v: number }
  | { t: 'u64'; v: bigint }
  | { t: 'str'; v: string }
  | { t: 'arr'; v: Node[] }
  | { t: 'map'; v: [string, Node][] };

const u32 = (v: number): Node => ({ t: 'u32', v });
const u64 = (v: bigint): Node => ({ t: 'u64', v });
const str = (v: string): Node => ({ t: 'str', v });
const arr = (v: Node[]): Node => ({ t: 'arr', v });
const map = (v: [string, Node][]): Node => ({ t: 'map', v });

const round4 = (n: number) => (n + 3) & ~3;

const TYPE: Record<Node['t'], number> = { u32: 0xd3, u64: 0xd5, str: 0xa0, arr: 0xc0, map: 0xc1 };

function byml(build: (node: (v: Node) => Node) => Node): Buffer {
  const keys: string[] = [];
  const strs: string[] = [];
  const nodes: Node[] = [];

  const keyIndex = (k: string) => {
    const at = keys.indexOf(k);
    if (at >= 0) return at;
    keys.push(k);
    return keys.length - 1;
  };
  const strIndex = (s: string) => {
    const at = strs.indexOf(s);
    if (at >= 0) return at;
    strs.push(s);
    return strs.length - 1;
  };

  const rootNode = build((v) => v);

  const collect = (n: Node): void => {
    if (n.t === 'str') {
      strIndex(n.v);
      return;
    }
    if (n.t === 'u32') return;
    if (n.t === 'u64') {
      nodes.push(n);
      return;
    }
    nodes.push(n);
    if (n.t === 'arr') {
      for (const child of n.v) collect(child);
      return;
    }
    for (const [key, child] of n.v) {
      keyIndex(key);
      collect(child);
    }
  };
  collect(rootNode);

  const tableSize = (items: string[]) =>
    round4(4 + 4 * items.length + items.reduce((n, s) => n + Buffer.byteLength(s) + 1, 0));

  const size = (n: Node) => {
    if (n.t === 'u64') return 8;
    if (n.t !== 'arr' && n.t !== 'map') return 0;
    const count = n.v.length;
    return n.t === 'arr' ? 4 + round4(count) + 4 * count : 4 + 8 * count;
  };

  let cursor = 16 + tableSize(keys) + tableSize(strs);
  const at = new Map<Node, number>();
  for (const n of nodes) {
    at.set(n, cursor);
    cursor += size(n);
  }
  const buf = Buffer.alloc(cursor);

  const offsetOf = (n: Node) => {
    const found = at.get(n);
    if (found === undefined) throw new Error('node not placed');
    return found;
  };
  const word = (n: Node) => {
    if (n.t === 'str') return strIndex(n.v) >>> 0;
    if (n.t === 'u32') return n.v >>> 0;
    return offsetOf(n) >>> 0;
  };
  const writeTable = (start: number, items: string[]) => {
    buf.writeUIntLE(items.length, start + 1, 3);
    let p = start + 4 + 4 * items.length;
    items.forEach((s, i) => {
      buf.writeUInt32LE(p - start, start + 4 + 4 * i);
      const bytes = Buffer.from(s, 'utf8');
      bytes.copy(buf, p);
      p += bytes.length + 1;
    });
  };

  buf.write('YB', 0, 'latin1');
  buf.writeUInt16LE(3, 2);
  buf.writeUInt32LE(16, 4);
  buf.writeUInt32LE(16 + tableSize(keys), 8);
  buf.writeUInt32LE(16 + tableSize(keys) + tableSize(strs), 12);
  writeTable(16, keys);
  writeTable(16 + tableSize(keys), strs);

  for (const n of nodes) {
    const start = offsetOf(n);
    if (n.t === 'u64') {
      buf.writeBigUInt64LE(n.v, start);
      continue;
    }
    if (n.t !== 'arr' && n.t !== 'map') continue;
    buf[start] = TYPE[n.t];
    buf.writeUIntLE(n.v.length, start + 1, 3);
    if (n.t === 'arr') {
      const values = start + 4 + round4(n.v.length);
      n.v.forEach((child, i) => {
        buf[start + 4 + i] = TYPE[child.t];
        buf.writeUInt32LE(word(child), values + 4 * i);
      });
      continue;
    }
    n.v.forEach(([key, child], i) => {
      const entry = start + 4 + 8 * i;
      buf.writeUIntLE(keyIndex(key), entry, 3);
      buf[entry + 3] = TYPE[child.t];
      buf.writeUInt32LE(word(child), entry + 4);
    });
  }
  return buf;
}

function sarc(files: [string, Buffer][]): Buffer {
  let names = Buffer.alloc(0);
  const nameAt: number[] = [];
  for (const [name] of files) {
    nameAt.push(names.length);
    const next = Buffer.alloc(round4(names.length + Buffer.byteLength(name) + 1));
    names.copy(next, 0);
    next.write(name, names.length, 'utf8');
    names = next;
  }
  const data = Buffer.concat(files.map(([, bytes]) => bytes));
  const dataOff = 0x14 + 0x0c + 16 * files.length + 0x08 + names.length;
  const total = dataOff + data.length;

  const header = Buffer.alloc(0x14);
  header.write('SARC', 0, 'latin1');
  header.writeUInt16LE(0x14, 4);
  header.writeUInt16LE(0xfeff, 6);
  header.writeUInt32LE(total, 8);
  header.writeUInt32LE(dataOff, 0x0c);
  header.writeUInt16LE(0x0100, 0x10);

  const sfat = Buffer.alloc(0x0c + 16 * files.length);
  sfat.write('SFAT', 0, 'latin1');
  sfat.writeUInt16LE(0x0c, 4);
  sfat.writeUInt16LE(files.length, 6);
  sfat.writeUInt32LE(0x65, 8);
  let cursor = 0;
  files.forEach(([, bytes], i) => {
    const entry = 0x0c + 16 * i;
    sfat.writeUInt32LE(0, entry);
    sfat.writeUInt32LE((0x01000000 | (nameAt[i] / 4)) >>> 0, entry + 4);
    sfat.writeUInt32LE(cursor, entry + 8);
    sfat.writeUInt32LE(cursor + bytes.length, entry + 12);
    cursor += bytes.length;
  });

  const sfnt = Buffer.alloc(0x08 + names.length);
  sfnt.write('SFNT', 0, 'latin1');
  names.copy(sfnt, 8);

  return Buffer.concat([header, sfat, sfnt, data]);
}

type Zstd = (buf: Buffer, opts?: { dictionary?: Buffer }) => Buffer;
const zstdCompress = (zlib as unknown as { zstdCompressSync: Zstd }).zstdCompressSync;
const compress = (bytes: Buffer, dictionary?: Buffer) =>
  zstdCompress(bytes, dictionary ? { dictionary } : undefined);

const HEAD = 'IsGet';
const direct = 'Npc_Foo';
const tail = 'Two';
const slash = 'Item_Bar';
const actor = 'Enemy_Bokoblin';
const mid = 'Saved.Flag';
const head = 'IsGet.One';
const wide = 'Weapon_Sword';
const member = 'Armor_Mail';
const nested = 'Obj_Chest';
const dicted = 'Horse_Epona';
const three = `${mid}.${tail}`;
const compound = `${HEAD}.${direct}`;
const triple = `${HEAD}.${direct}.${tail}`;

const hashOf = (name: string) => murmur3(name);

const dictionary = Buffer.from('hyrule-tracker-zstd-dictionary-0123456789');
const wrongDictionary = Buffer.from('not-the-dictionary-content');
const stray = Buffer.from('Skibidi_Skip_Me');

function gameDataList() {
  const row = (hash: number | bigint, raw?: string[]): Node => {
    const fields: [string, Node][] = [
      ['Hash', typeof hash === 'bigint' ? u64(hash) : u32(hash)],
      ['SaveFileIndex', u32(0)],
    ];
    if (raw) fields.push(['RawValues', arr(raw.map(str))]);
    return map(fields);
  };
  const rows = [direct, slash, actor, mid, three, head, wide, member, nested, dicted, compound, triple].map(
    (name) => row(hashOf(name)),
  );
  rows.push(row(0x1122334455667788n, ['Enum_Red', 'Enum_Blue']));
  return byml(() =>
    map([
      ['Data', map([['Bool', arr(rows)]])],
      ['MetaData', map([['SaveDirectory', arr([str('Save')])]])],
    ]),
  );
}

function write(rel: string, bytes: Buffer) {
  const path = join(game, rel);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, bytes);
}

rmSync(game, { recursive: true, force: true });
mkdirSync(out, { recursive: true });

write('GameData/GameDataList.Product.110.byml.zs', compress(gameDataList()));
write(
  'Pack/ZsDic.pack.zs',
  compress(
    sarc([
      ['zs.zsdic', wrongDictionary],
      ['pack.zsdic', dictionary],
    ]),
  ),
);
write(
  'Flags/strings.bin',
  Buffer.from(`${direct}\0Model/${slash}\0${actor}.bfevfl\0${head}\0${three}\0${stray}\0`, 'latin1'),
);
write('Flags/wide.bin', Buffer.from(`${wide}\0`, 'utf16le'));
write(
  'Archive/Files.sarc',
  sarc([
    ['Inner.txt', Buffer.from(`${member}\n`, 'latin1')],
    ['Skip.bntx.zs', stray],
    ['Nested.bin.zs', compress(Buffer.from(`${nested}\n`, 'latin1'), dictionary)],
  ]),
);
write('Misc/dict.zs', compress(Buffer.from(`${dicted}\n`, 'latin1'), dictionary));
write('Misc/broken.zs', Buffer.from('not a zstd frame at all', 'latin1'));

const names = {
  keys: {
    '0x00000001': 'Types.Bool',
    '0x00000003': 'Types.BoolArray',
    '0x00000008': 'Types.Enum',
    '0x00000901': 'Diff.Bool',
  },
  enums: {
    '0xB58C29C3': 'Enum_Label',
  },
};

type Case = {
  name: string;
  args: string[];
  code: number;
  out: string;
  err: string;
  names?: typeof names;
};

const cases: Case[] = [];
const fix = (rel: string) => `<FIXTURES>/sav/${rel}`;

function run(args: string[], table?: typeof names) {
  const cwd = join(out, '.cwd');
  rmSync(cwd, { recursive: true, force: true });
  mkdirSync(cwd, { recursive: true });
  if (table) {
    mkdirSync(join(cwd, 'local'), { recursive: true });
    writeFileSync(join(cwd, 'local', 'names.json'), JSON.stringify(table, null, 1));
  }
  const cli = join(root, 'node_modules', 'tsx', 'dist', 'cli.mjs');
  const real = args.map((arg) => arg.split('<FIXTURES>').join(fixtures));
  const result = spawnSync(process.execPath, [cli, join(root, 'src', 'cli', 'sav.ts'), ...real], {
    cwd,
    encoding: 'utf8',
  });
  const outPath = join(cwd, 'local', 'names.json');
  const norm = (text: string) =>
    (text ?? '').split(outPath).join('<out>').split(fixtures).join('<FIXTURES>');
  return {
    code: result.status ?? -1,
    out: norm(result.stdout),
    err: norm(result.stderr),
  };
}

function record(name: string, args: string[], table?: typeof names) {
  const result = run(args, table);
  cases.push({ name, args, ...result, names: table });
}

const bin = (name: string) => `<FIXTURES>/gamedata/${name}.bin`;

record('dump-types-text', ['dump', bin('types')]);
record('dump-types-json', ['dump', '--json', bin('types')]);
record('dump-types-nondefault', ['dump', '--nondefault', bin('types')]);
record('dump-types-type-bool', ['dump', '--type', 'Bool', bin('types')]);
record('dump-types-type-enum-json', ['dump', '--json', '--type', 'Enum', bin('types')]);
record('dump-types-grep', ['dump', '--grep', '1', bin('types')]);
record('dump-types-grep-miss', ['dump', '--grep', 'zzz', bin('types')]);
record('dump-floats-text', ['dump', bin('floats')]);
record('dump-floats-json', ['dump', '--json', bin('floats')]);
record('dump-strings-text', ['dump', bin('strings')]);
record('dump-bool64-text', ['dump', bin('bool64')]);
record('dump-bool64-json', ['dump', '--json', bin('bool64')]);
record('dump-bool64-type', ['dump', '--type', 'Bool64bitKey', bin('bool64')]);
record('info-types', ['info', bin('types')]);
record('info-floats', ['info', bin('floats')]);
record('info-empty-bool64', ['info', bin('empty-bool64')]);
record('info-unknown-version', ['info', bin('unknown-version')]);
record('diff-a-b', ['diff', bin('diff-a'), bin('diff-b')]);
record('diff-b-a', ['diff', bin('diff-b'), bin('diff-a')]);
record('diff-self', ['diff', bin('diff-a'), bin('diff-a')]);
record('diff-a-b-json', ['diff', '--json', bin('diff-a'), bin('diff-b')]);
record('diff-self-json', ['diff', '--json', bin('diff-a'), bin('diff-a')]);
record('dump-with-names', ['dump', bin('types')], names);
record('dump-with-names-json', ['dump', '--json', bin('types')], names);
record('diff-with-names', ['diff', bin('diff-a'), bin('diff-b')], names);
record('diff-with-names-json', ['diff', '--json', bin('diff-a'), bin('diff-b')], names);
record('dump-missing', ['dump', fix('missing.bin')]);
record('info-no-arg', ['info']);
record('dump-no-arg', ['dump']);
record('diff-no-arg', ['diff']);
record('diff-one-arg', ['diff', bin('types')]);
record('names-no-arg', ['names']);
record('names-run', ['names', fix('game')]);

const produced = JSON.parse(readFileSync(join(out, '.cwd', 'local', 'names.json'), 'utf8'));
delete produced.createdAt;
writeFileSync(join(out, 'names.json'), JSON.stringify(produced, null, 1));

rmSync(join(out, '.cwd'), { recursive: true, force: true });
writeFileSync(join(out, 'cli.json'), `${JSON.stringify(cases, null, 1)}\n`);

console.log(`wrote ${cases.length} cases to ${join(out, 'cli.json')}`);
