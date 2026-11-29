import fs from 'node:fs';
import { parseGameData, type TypeName, type Value } from '../../src/gamedata/parser.js';

function kindOf(t: TypeName): string {
  if (t === 'Bool' || t === 'BoolArray') return 'b';
  if (t.startsWith('Binary')) return 'x';
  if (t.startsWith('Vector2')) return 'v2';
  if (t.startsWith('Vector3')) return 'v3';
  if (t.startsWith('Int64') || t.startsWith('UInt64')) return 'q';
  if (t.startsWith('String') || t.startsWith('WString')) return 's';
  if (t.startsWith('Float')) return 'f';
  if (t.startsWith('Int')) return 'i';
  return 'u';
}

function fbits(f: number): string {
  const b = Buffer.alloc(4);
  b.writeFloatLE(f);
  return b.readUInt32LE(0).toString(16).padStart(8, '0');
}

function codepoints(s: string): string {
  return [...s].map(c => c.codePointAt(0)!.toString(16)).join(',');
}

function atom(v: Value): string {
  if (typeof v === 'boolean') return v ? '1' : '0';
  if (typeof v === 'bigint') return v.toString();
  if (typeof v === 'number') return '';
  if (typeof v === 'string') return codepoints(v);
  if (Array.isArray(v)) return '';
  if ('bytes' in v) return v.bytes;
  return '';
}

function atomOf(t: TypeName, v: Value): string {
  const k = kindOf(t);
  if (k === 'f') return fbits(v as number);
  if (k === 'i' || k === 'u') return String(v);
  if (k === 'v2') { const p = v as { x: number; y: number }; return fbits(p.x) + ',' + fbits(p.y); }
  if (k === 'v3') { const p = v as { x: number; y: number; z: number }; return fbits(p.x) + ',' + fbits(p.y) + ',' + fbits(p.z); }
  return atom(v);
}

function render(t: TypeName, v: Value): string {
  const k = kindOf(t);
  if (!t.endsWith('Array')) return k + ':' + atomOf(t, v);
  return k + ':[' + (v as Value[]).map(e => atomOf(t, e)).join(',') + ']';
}

function hex8(n: number): string {
  return n.toString(16).padStart(8, '0');
}

const file = process.argv[2];
if (!file) {
  console.error('usage: tsx dump.ts <file.sav>');
  process.exit(2);
}

let g;
try {
  g = parseGameData(fs.readFileSync(file));
} catch (e) {
  console.error('error ' + (e as Error).message);
  process.exit(1);
}

const out: string[] = [];
out.push(`header ${g.size} ${hex8(g.version)} ${hex8(g.dataStart)} ${g.entries.size} ${g.bool64.size} ${g.warnings.length}`);
for (const key of g.bool64) out.push('bool64 ' + key.toString(16).padStart(16, '0'));
for (const e of g.entries.values()) {
  out.push(`entry ${hex8(e.hash)} ${e.recordOffset.toString(16).padStart(6, '0')} ${e.type} ${render(e.type, e.value)}`);
}
process.stdout.write(out.join('\n') + '\n');
