import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { diffGameData, type Change } from '../src/gamedata/diff.js';
import { murmur3 } from '../src/gamedata/murmur3.js';
import { parseGameData, TYPE_NAMES, type GameDataFile, type TypeName, type Value } from '../src/gamedata/parser.js';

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

function fixedW(text: string, width: number): Buffer {
  const src = Buffer.from(text, 'utf16le');
  if (src.length > width) throw new Error(`"${text}" does not fit in ${width} wide bytes`);
  const out = Buffer.alloc(width);
  src.copy(out);
  return out;
}

class Builder {
  version = 0x002d80eb;
  private sections: { id: number; records: Rec[] }[] = [];
  private tail: Buffer = Buffer.alloc(0);

  rawSection(id: number): this {
    this.sections.push({ id, records: [] });
    return this;
  }

  withTail(bytes: Buffer): this {
    this.tail = bytes;
    return this;
  }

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

  boolArray(hash: number, bits: boolean[]): this {
    const words = new Array<number>(Math.ceil(bits.length / 32)).fill(0);
    bits.forEach((bit, i) => {
      if (bit) words[i >> 5] = (words[i >> 5] | (1 << (i & 31))) >>> 0;
    });
    return this.data('BoolArray', hash, Buffer.concat([le32(bits.length), le32(...words)]));
  }

  intArray(hash: number, values: number[]): this {
    return this.data('IntArray', hash, le32(values.length, ...values));
  }

  floatArray(hash: number, values: number[]): this {
    return this.data('FloatArray', hash, Buffer.concat([le32(values.length), ...values.map(f32)]));
  }

  enumArray(hash: number, values: number[]): this {
    return this.data('EnumArray', hash, le32(values.length, ...values));
  }

  uintArray(hash: number, values: number[]): this {
    return this.data('UIntArray', hash, le32(values.length, ...values));
  }

  vector2(hash: number, x: number, y: number): this {
    return this.data('Vector2', hash, Buffer.concat([f32(x), f32(y)]));
  }

  vector2Array(hash: number, points: [number, number][]): this {
    return this.data('Vector2Array', hash, Buffer.concat([
      le32(points.length),
      ...points.map(([x, y]) => Buffer.concat([f32(x), f32(y)])),
    ]));
  }

  vector3(hash: number, x: number, y: number, z: number): this {
    return this.data('Vector3', hash, Buffer.concat([f32(x), f32(y), f32(z)]));
  }

  vector3Array(hash: number, points: [number, number, number][]): this {
    return this.data('Vector3Array', hash, Buffer.concat([
      le32(points.length),
      ...points.map(([x, y, z]) => Buffer.concat([f32(x), f32(y), f32(z)])),
    ]));
  }

  string16(hash: number, text: string): this { return this.data('String16', hash, fixed(text, 16)); }
  string32(hash: number, text: string): this { return this.data('String32', hash, fixed(text, 32)); }
  string64(hash: number, text: string): this { return this.data('String64', hash, fixed(text, 64)); }

  string16Array(hash: number, list: string[]): this {
    return this.data('String16Array', hash, Buffer.concat([le32(list.length), ...list.map(t => fixed(t, 16))]));
  }

  string32Array(hash: number, list: string[]): this {
    return this.data('String32Array', hash, Buffer.concat([le32(list.length), ...list.map(t => fixed(t, 32))]));
  }

  string64Array(hash: number, list: string[]): this {
    return this.data('String64Array', hash, Buffer.concat([le32(list.length), ...list.map(t => fixed(t, 64))]));
  }

  wstring16(hash: number, text: string): this { return this.data('WString16', hash, fixedW(text, 32)); }
  wstring32(hash: number, text: string): this { return this.data('WString32', hash, fixedW(text, 64)); }
  wstring64(hash: number, text: string): this { return this.data('WString64', hash, fixedW(text, 128)); }

  wstring16Array(hash: number, list: string[]): this {
    return this.data('WString16Array', hash, Buffer.concat([le32(list.length), ...list.map(t => fixedW(t, 32))]));
  }

  wstring32Array(hash: number, list: string[]): this {
    return this.data('WString32Array', hash, Buffer.concat([le32(list.length), ...list.map(t => fixedW(t, 64))]));
  }

  wstring64Array(hash: number, list: string[]): this {
    return this.data('WString64Array', hash, Buffer.concat([le32(list.length), ...list.map(t => fixedW(t, 128))]));
  }

  binary(hash: number, bytes: Buffer): this {
    return this.data('Binary', hash, Buffer.concat([le32(bytes.length), bytes]));
  }

  binaryArray(hash: number, items: Buffer[]): this {
    return this.data('BinaryArray', hash, Buffer.concat([
      le32(items.length),
      ...items.map(b => Buffer.concat([le32(b.length), b])),
    ]));
  }

  int64(hash: number, value: bigint): this { return this.data('Int64', hash, le64(value)); }

  int64Array(hash: number, list: bigint[]): this {
    return this.data('Int64Array', hash, Buffer.concat([le32(list.length), ...list.map(le64)]));
  }

  uint64(hash: number, value: bigint): this { return this.data('UInt64', hash, le64(value)); }

  uint64Array(hash: number, list: bigint[]): this {
    return this.data('UInt64Array', hash, Buffer.concat([le32(list.length), ...list.map(le64)]));
  }

  bool64(hash: number, keys: bigint[], zeroWords = 0): this {
    const padding = Array.from({ length: zeroWords }, () => Buffer.alloc(8));
    return this.data('Bool64bitKey', hash, Buffer.concat([...keys.map(le64), ...padding]));
  }

  bool64Raw(hash: number, bytes: Buffer): this {
    return this.data('Bool64bitKey', hash, bytes);
  }

  build(): { buf: Buffer; at: Map<number, number> } {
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
    const buf = Buffer.alloc(cursor + this.tail.length);
    buf.writeUInt32LE(0x01020304, 0);
    buf.writeUInt32LE(this.version, 4);
    buf.writeUInt32LE(dataStart, 8);
    const at = new Map<number, number>();
    let o = 0x28;
    for (const record of records) {
      at.set(record.hash, o);
      buf.writeUInt32LE(record.hash, o);
      buf.writeUInt32LE(record.payload ? (offsets.get(record.hash) ?? 0) : record.value, o + 4);
      o += 8;
    }
    Buffer.concat(chunks).copy(buf, dataStart);
    this.tail.copy(buf, cursor);
    return { buf, at };
  }
}

function kindOf(type: TypeName): string {
  if (type === 'Bool' || type === 'BoolArray' || type === 'Bool64bitKey') return 'b';
  if (type.startsWith('Binary')) return 'x';
  if (type.startsWith('Vector2')) return 'v2';
  if (type.startsWith('Vector3')) return 'v3';
  if (type.startsWith('Int64') || type.startsWith('UInt64')) return 'q';
  if (type.startsWith('String') || type.startsWith('WString')) return 's';
  if (type.startsWith('Float')) return 'f';
  if (type.startsWith('Int')) return 'i';
  return 'u';
}

function hex8(n: number): string {
  return n.toString(16).padStart(8, '0');
}

function fbits(f: number): string {
  return f32(f).readUInt32LE(0).toString(16).padStart(8, '0');
}

function codepoints(text: string): string {
  return [...text].map(c => c.codePointAt(0)!.toString(16)).join(',');
}

function atomOf(type: TypeName, value: Value): string {
  const kind = kindOf(type);
  if (kind === 'b') return value ? '1' : '0';
  if (kind === 'f') return fbits(value as number);
  if (kind === 'i' || kind === 'u') return String(value);
  if (kind === 'q') return String(value);
  if (kind === 'x') return (value as { bytes: string }).bytes;
  if (kind === 'v2') { const p = value as { x: number; y: number }; return `${fbits(p.x)},${fbits(p.y)}`; }
  if (kind === 'v3') {
    const p = value as { x: number; y: number; z: number };
    return [p.x, p.y, p.z].map(fbits).join(',');
  }
  return codepoints(value as string);
}

function render(type: TypeName, value: Value): string {
  const kind = kindOf(type);
  if (!type.endsWith('Array')) return `${kind}:${atomOf(type, value)}`;
  return `${kind}:[${(value as Value[]).map(item => atomOf(type, item)).join(',')}]`;
}

function dumpFile(buf: Buffer): string {
  let game: GameDataFile;
  try {
    game = parseGameData(buf);
  } catch (error) {
    return `error ${(error as Error).message}\n`;
  }
  const lines = [
    `header ${game.size} ${hex8(game.version)} ${hex8(game.dataStart)} ${game.entries.size} ${game.bool64.size} ${game.warnings.length}`,
  ];
  for (const warning of game.warnings) lines.push(`warning ${warning}`);
  for (const key of game.bool64) lines.push(`bool64 ${key.toString(16).padStart(16, '0')}`);
  for (const entry of game.entries.values()) {
    const offset = entry.dataOffset === undefined ? '-' : entry.dataOffset.toString(16);
    lines.push(`entry ${hex8(entry.hash)} ${entry.recordOffset.toString(16).padStart(6, '0')} ${entry.type} ${offset} ${render(entry.type, entry.value)}`);
  }
  return lines.join('\n') + '\n';
}

function renderChange(change: Change): string {
  const key = typeof change.key === 'number' ? `hash:${hex8(change.key)}` : change.key;
  const old = change.old === undefined ? 'none' : render(change.type as TypeName, change.old);
  const now = change.new === undefined ? 'none' : render(change.type as TypeName, change.new);
  const indices = change.indices === undefined ? '-' : `[${change.indices.join(',')}]`;
  return `change ${key} ${change.type} ${old} ${now} ${indices}`;
}

const out = join(dirname(fileURLToPath(import.meta.url)), '..', 'fixtures', 'gamedata');
mkdirSync(out, { recursive: true });

function emit(name: string, buf: Buffer): void {
  writeFileSync(join(out, `${name}.bin`), buf);
  writeFileSync(join(out, `${name}.dump`), dumpFile(buf));
}

const types = new Builder();
types.bool(0x00000001, true);
types.bool(0x00000002, false);
types.boolArray(0x00000003, [true, false, true, ...new Array<boolean>(30).fill(false), true]);
types.int(0x00000004, -2);
types.intArray(0x00000005, [0, -1, 2147483647, -2147483648]);
types.float(0x00000006, 1.5);
types.floatArray(0x00000007, [0.5, -0.25]);
types.enum(0x00000008, 0xb58c29c3);
types.enumArray(0x00000009, [0xa1389237, 1]);
types.vector2(0x0000000a, 1.5, -2.5);
types.vector2Array(0x0000000b, [[1, 2], [3, 4]]);
types.vector3(0x0000000c, 1, 2, 3);
types.vector3Array(0x0000000d, [[4, 5, 6]]);
types.string16(0x0000000e, 'Kokiri');
types.string16Array(0x0000000f, ['a', 'bb']);
types.string32(0x00000010, 'Floresta Kokiri');
types.string32Array(0x00000011, ['x']);
types.string64(0x00000012, 'Temple of Time');
types.string64Array(0x00000013, ['y']);
types.binary(0x00000014, Buffer.from([0xde, 0xad, 0xbe, 0xef]));
types.binaryArray(0x00000015, [Buffer.from([1]), Buffer.alloc(0)]);
types.uint(0x00000016, 4000000000);
types.uintArray(0x00000017, [0, 4294967295]);
types.int64(0x00000018, -9007199254740993n);
types.int64Array(0x00000019, [-1n, 1n]);
types.uint64(0x0000001a, 18446744073709551615n);
types.uint64Array(0x0000001b, [1n, 2n]);
types.wstring16(0x0000001c, 'Hyrule');
types.wstring16Array(0x0000001d, ['ab', 'cd']);
types.wstring32(0x0000001e, 'オカリナ');
types.wstring32Array(0x0000001f, ['オ']);
types.wstring64(0x00000020, 'ゼルダ');
types.wstring64Array(0x00000021, ['リンク']);
types.bool64(0x00000022, [1n, 0x1000000000000001n]);
emit('types', types.build().buf);

const strings = new Builder();
strings.string32(0x00000100, '\0escondido');
strings.string16(0x00000101, '0123456789abcdef');
strings.string64(0x00000102, 'Floresta');
strings.string16(0x00000103, '');
strings.string32(0x00000104, 'Árvore');
strings.wstring16(0x00000105, 'Árvore');
strings.wstring16(0x00000106, '');
strings.wstring32(0x00000107, '日本');
strings.string16Array(0x00000108, ['a', '']);
strings.wstring64Array(0x00000109, ['リンク', '']);
emit('strings', strings.build().buf);

const floats = new Builder();
floats.float(0x00000200, NaN);
floats.float(0x00000201, -0);
floats.float(0x00000202, Infinity);
floats.float(0x00000203, -Infinity);
floats.float(0x00000204, 1.401298464324817e-45);
floats.float(0x00000205, 3.4028234663852886e38);
floats.floatArray(0x00000206, [NaN, -0, Infinity]);
floats.vector2(0x00000207, -0, NaN);
floats.vector3(0x00000208, Infinity, -Infinity, -0);
floats.vector2Array(0x00000209, [[NaN, -0]]);
emit('floats', floats.build().buf);

const keys = new Builder();
keys.bool64(0x00000300, [1n, 2n, 0xffffffffffffffffn, 0n], 1);
emit('bool64', keys.build().buf);

const emptyKeys = new Builder();
emptyKeys.bool64(0x00000400, []);
emptyKeys.int(0x00000401, 3);
emit('empty-bool64', emptyKeys.build().buf);

const unknown = new Builder();
unknown.version = 0x12345678;
unknown.int(0x00000500, 7);
emit('unknown-version', unknown.build().buf);

const unordered = new Builder();
unordered.vector2(0x00000510, 1, 2);
unordered.vector2(0x00000511, 3, 4);
unordered.int(0x00000512, 7);
const swapped = unordered.build();
const first = swapped.at.get(0x00000510)!;
const second = swapped.at.get(0x00000511)!;
const firstOffset = swapped.buf.readUInt32LE(first + 4);
const secondOffset = swapped.buf.readUInt32LE(second + 4);
swapped.buf.writeUInt32LE(secondOffset, first + 4);
swapped.buf.writeUInt32LE(firstOffset, second + 4);
emit('unordered', swapped.buf);

const tail = new Builder();
tail.int(0x00000600, 5);
tail.withTail(Buffer.from([1, 2, 3, 4, 5]));
emit('tail', tail.build().buf);

const misaligned = new Builder();
misaligned.bool64Raw(0x00000700, Buffer.concat([le64(7n), Buffer.alloc(4)]));
emit('misaligned', misaligned.build().buf);

const bool64Eof = new Builder();
bool64Eof.bool64(0x00000701, [5n]);
bool64Eof.string16(0x00000702, 'eof');
emit('bool64-eof', bool64Eof.build().buf);

const small = Buffer.alloc(16);
emit('error-small', small);

const magic = new Builder();
magic.int(0x00000800, 1);
const magicBuf = magic.build().buf;
magicBuf.writeUInt32LE(0xdeadbeef, 0);
emit('error-magic', magicBuf);

const badOffset = new Builder();
badOffset.int(0x00000801, 1);
const badOffsetBuf = badOffset.build().buf;
badOffsetBuf.writeUInt32LE(0x2b, 8);
emit('error-offset', badOffsetBuf);

const unknownType = new Builder();
unknownType.rawSection(99);
emit('error-type', unknownType.build().buf);

const before = new Builder();
before.bool(0x00000900, true);
before.bool(0x00000901, false);
before.int(0x00000902, 1);
before.intArray(0x00000903, [1, 2, 3, 4]);
before.string16(0x00000904, 'igual');
before.bool64(0x00000905, [10n, 11n]);
const beforeBuf = before.build().buf;

const after = new Builder();
after.bool(0x00000900, true);
after.bool(0x00000901, true);
after.int(0x00000902, 1);
after.intArray(0x00000903, [1, 9, 3, 4, 5]);
after.string32(0x00000906, 'novo');
after.bool64(0x00000905, [10n, 12n]);
const afterBuf = after.build().buf;

emit('diff-a', beforeBuf);
emit('diff-b', afterBuf);

const diffText = [
  'diff diff-a.bin diff-b.bin',
  ...diffGameData(parseGameData(beforeBuf), parseGameData(afterBuf)).map(renderChange),
  'diff diff-b.bin diff-a.bin',
  ...diffGameData(parseGameData(afterBuf), parseGameData(beforeBuf)).map(renderChange),
].join('\n') + '\n';
writeFileSync(join(out, 'diff.txt'), diffText);

const hexCode = (n: bigint | number, width: number) => '0x' + n.toString(16).toUpperCase().padStart(width, '0');
const murmurCases = ['', 'a', 'ab', 'abc', 'abcd', 'AttackByWeapon', 'abcdefghijklmnopqrstuvwxyz', 'Kokiri Floresta', 'リンク', 'Zelda\u00e9', 'x'.repeat(101)];
const murmurText = [
  ...murmurCases.map(text => `murmur ${codepoints(text) || '-'} ${hexCode(murmur3(text), 8)}`),
  ...murmurCases.map(text => `seed ${codepoints(text) || '-'} 12345 ${hexCode(murmur3(text, 12345), 8)}`),
  ...murmurCases.map(text => `seed ${codepoints(text) || '-'} 4294967295 ${hexCode(murmur3(text, 0xffffffff), 8)}`),
  `hex32 0 ${hexCode(0, 8)}`,
  `hex32 4294967295 ${hexCode(4294967295, 8)}`,
  `hex64 0 ${hexCode(0n, 16)}`,
  `hex64 18446744073709551615 ${hexCode(BigInt.asUintN(64, -1n), 16)}`,
].join('\n') + '\n';
writeFileSync(join(out, 'murmur.txt'), murmurText);

console.log(`gamedata fixtures written to ${out}`);
