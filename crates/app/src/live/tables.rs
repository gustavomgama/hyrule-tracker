use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

use gamedata::parser::{Entry, GameDataFile, TypeName, Value};

use super::find;
use super::mem::{Mem, Region};

pub const GUEST_BASE: u64 = 0x1000_0000_0000;
pub const DAY_NIGHT_KEY: u32 = 0xd457_ee3a;
pub const STAGE_KEY: u32 = 0x1d61_89da;
pub const LOCATION_KEY: u32 = 0xc458_f1eb;

const B64_STRIDE: usize = 16;
const B64_VALUE: usize = 12;
const B64_MIN: usize = 1000;
const LOC_STRIDE: usize = 0x90;
const LOC_COUNT: usize = 0x80;
const LOC_PTR: usize = 0x88;
const LOC_ELEM: usize = 0x50;
const LOC_TEXT: usize = 0x0c;
const LOC_MAX: usize = 16;
const CHUNK: usize = 64 << 10;
const PAGE: usize = 4 << 10;
const MIN_RANGE: u64 = 4 << 20;
const MAX_RANGE: u64 = 8 << 30;
const MAPPED: u32 = 0x40000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ValueKind {
    Bool,
    Int,
    Enum,
    String64,
    Int64,
}

impl ValueKind {
    fn type_name(self) -> TypeName {
        match self {
            ValueKind::Bool => TypeName::Bool,
            ValueKind::Int => TypeName::Int,
            ValueKind::Enum => TypeName::Enum,
            ValueKind::String64 => TypeName::String64,
            ValueKind::Int64 => TypeName::Int64,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub kind: ValueKind,
    pub stride: usize,
    pub value_offset: usize,
    pub min_records: usize,
    pub optional: bool,
}

pub const LAYOUTS: [Layout; 5] = [
    Layout {
        kind: ValueKind::Bool,
        stride: 0x18,
        value_offset: 0x16,
        min_records: 2000,
        optional: false,
    },
    Layout {
        kind: ValueKind::Int,
        stride: 0x28,
        value_offset: 0x1c,
        min_records: 200,
        optional: false,
    },
    Layout {
        kind: ValueKind::Enum,
        stride: 0x38,
        value_offset: 0x1c,
        min_records: 30,
        optional: false,
    },
    Layout {
        kind: ValueKind::String64,
        stride: 0x108,
        value_offset: 0x74,
        min_records: 5,
        optional: true,
    },
    Layout {
        kind: ValueKind::Int64,
        stride: 0x30,
        value_offset: 0x20,
        min_records: 10,
        optional: true,
    },
];

fn layout(kind: ValueKind) -> &'static Layout {
    LAYOUTS
        .iter()
        .find(|l| l.kind == kind)
        .expect("every value kind has a layout")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordTable {
    pub kind: ValueKind,
    pub start: u64,
    pub count: usize,
    pub index: BTreeMap<u32, usize>,
    pub vtable: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct B64Table {
    pub start: u64,
    pub count: usize,
    pub unclassified: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocationTable {
    pub record: u64,
    pub vtable: u64,
    pub base: u64,
    pub checked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveTables {
    pub records: Vec<RecordTable>,
    pub b64: B64Table,
    pub location: Option<LocationTable>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgreementKind {
    Bool,
    Int,
    Enum,
    String64,
    Int64,
    Bool64bitKey,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Agreement {
    pub kind: Option<AgreementKind>,
    pub checked: usize,
    pub agree: usize,
    pub ref_true: usize,
    pub live_true_of_ref_true: usize,
}

#[derive(Clone, Debug)]
pub struct LiveRead {
    pub data: GameDataFile,
    pub raw: Vec<Vec<u8>>,
    pub agreement: Vec<Agreement>,
    pub resettable: BTreeSet<u64>,
    pub resettable_known: bool,
    pub missing: Vec<u64>,
    pub missing_flags: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordRun {
    pub start: u64,
    pub count: usize,
    pub offset: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct B64Run {
    pub start: u64,
    pub count: usize,
}

pub fn find_record_runs(
    buf: &[u8],
    base: u64,
    stride: usize,
    min_records: usize,
    host_pointers: bool,
) -> Vec<RecordRun> {
    let mut out = Vec::new();
    if buf.len() < 8 || stride == 0 {
        return out;
    }
    let last = buf.len() - 8;
    let mut o = 0usize;
    while o + stride * 2 <= last {
        let p = u64_at(buf, o);
        let wanted = if host_pointers {
            p >= 0x10000
        } else {
            p != 0 && p < 0x1_0000_0000
        };
        if !wanted || u64_at(buf, o + stride) != p || u64_at(buf, o + stride * 2) != p {
            o += 8;
            continue;
        }
        let mut s = o;
        while s >= stride && u64_at(buf, s - stride) == p {
            s -= stride;
        }
        let mut count = 0usize;
        let mut e = s;
        while e <= last && u64_at(buf, e) == p {
            count += 1;
            e += stride;
        }
        if count >= min_records {
            out.push(RecordRun {
                start: base + s as u64,
                count,
                offset: s,
            });
        }
        o = s + count * stride;
    }
    out
}

pub fn read_index_map(
    buf: &[u8],
    end: usize,
    count: usize,
    wanted: &BTreeSet<u32>,
) -> BTreeMap<u32, usize> {
    let mut index = BTreeMap::new();
    let lo = end.saturating_sub((count * 128).max(64 << 10));
    let mut o = match (end & !7).checked_sub(8) {
        Some(o) => o,
        None => return index,
    };
    loop {
        let h = u32_at(buf, o);
        if wanted.contains(&h) && !index.contains_key(&h) {
            let i = u32_at(buf, o + 4) as usize;
            if i < count {
                index.insert(h, i);
            }
        }
        if o < lo || o < 8 {
            break;
        }
        o -= 8;
    }
    index
}

pub fn find_b64_runs(buf: &[u8], base: u64, min_entries: usize) -> Vec<B64Run> {
    let mut out = Vec::new();
    let mut o = 0usize;
    while o + B64_STRIDE * 2 <= buf.len() {
        let mut count = 0usize;
        let mut prev = 0u64;
        let mut e = o;
        while e + B64_STRIDE <= buf.len() {
            let k = u64_at(buf, e);
            if k == 0 || (count > 0 && k <= prev) {
                break;
            }
            prev = k;
            count += 1;
            e += B64_STRIDE;
        }
        if count >= min_entries {
            out.push(B64Run {
                start: base + o as u64,
                count,
            });
            o = e - 8;
        } else {
            o += 8;
        }
    }
    out
}

pub fn locate(
    mem: &dyn Mem,
    reference: &GameDataFile,
    hint: u64,
    window: u64,
    host_pointers: bool,
) -> Option<LiveTables> {
    let lo = hint.saturating_sub(window);
    let buf = read_window(mem, lo, (window * 2) as usize)?;
    let by_type = ref_by_type(reference);
    let mut records = Vec::new();
    for l in LAYOUTS.iter() {
        let wanted_entries = by_type.get(&l.kind).filter(|m| !m.is_empty());
        let Some(wanted_entries) = wanted_entries else {
            if l.optional {
                continue;
            }
            return None;
        };
        let wanted: BTreeSet<u32> = wanted_entries.keys().copied().collect();
        let mut best: Option<(RecordTable, f64)> = None;
        for run in find_record_runs(&buf, lo, l.stride, l.min_records, host_pointers) {
            let index = read_index_map(&buf, run.offset, run.count, &wanted);
            if (index.len() as f64) < wanted.len() as f64 * 0.9 {
                continue;
            }
            let mut agree = 0usize;
            for (&h, &i) in index.iter() {
                let value = read_value(&buf, run.offset + i * l.stride + l.value_offset, l.kind);
                if let Some(entry) = wanted_entries.get(&h) {
                    if value == entry.value {
                        agree += 1;
                    }
                }
            }
            let table = RecordTable {
                kind: l.kind,
                start: run.start,
                count: run.count,
                vtable: u64_at(&buf, run.offset),
                index,
            };
            let score = agree as f64 / table.index.len() as f64;
            if best.as_ref().is_none_or(|(_, s)| score > *s) {
                best = Some((table, score));
            }
        }
        match best {
            Some((table, _)) => records.push(table),
            None if l.optional => {}
            None => return None,
        }
    }

    let ref_keys: Vec<u64> = reference.bool64.iter().copied().collect();
    let mut best: Option<B64Run> = None;
    let mut best_hits = -1i64;
    for run in find_b64_runs(&buf, lo, B64_MIN) {
        let mut keys = BTreeSet::new();
        let off = (run.start - lo) as usize;
        for j in 0..run.count {
            keys.insert(u64_at(&buf, off + j * B64_STRIDE));
        }
        let hits = ref_keys.iter().filter(|k| keys.contains(k)).count() as i64;
        if hits > best_hits || (hits == best_hits && run.count > best.map_or(0, |b| b.count)) {
            best_hits = hits;
            best = Some(run);
        }
    }
    let b64 = best?;
    if !ref_keys.is_empty() && (best_hits as f64) < ref_keys.len() as f64 * 0.9 {
        return None;
    }

    Some(LiveTables {
        records,
        b64: B64Table {
            start: b64.start,
            count: b64.count,
            unclassified: false,
        },
        location: find_location(mem, &buf, lo, host_pointers),
    })
}

fn ref_by_type(reference: &GameDataFile) -> HashMap<ValueKind, BTreeMap<u32, &Entry>> {
    let mut by_type: HashMap<ValueKind, BTreeMap<u32, &Entry>> = HashMap::new();
    for entry in reference.entries() {
        if let Some(kind) = kind_of(entry.ty) {
            by_type.entry(kind).or_default().insert(entry.hash, entry);
        }
    }
    by_type
}

fn kind_of(ty: TypeName) -> Option<ValueKind> {
    Some(match ty {
        TypeName::Bool => ValueKind::Bool,
        TypeName::Int => ValueKind::Int,
        TypeName::Enum => ValueKind::Enum,
        TypeName::String64 => ValueKind::String64,
        TypeName::Int64 => ValueKind::Int64,
        _ => return None,
    })
}

fn find_location(mem: &dyn Mem, buf: &[u8], lo: u64, host_pointers: bool) -> Option<LocationTable> {
    let wanted = BTreeSet::from([LOCATION_KEY]);
    for run in find_record_runs(buf, lo, LOC_STRIDE, 2, host_pointers) {
        let index = read_index_map(buf, run.offset, run.count, &wanted);
        let Some(&i) = index.get(&LOCATION_KEY) else {
            continue;
        };
        let o = run.offset + i * LOC_STRIDE;
        let count = u32_at(buf, o + LOC_COUNT) as usize;
        let p = u64_at(buf, o + LOC_PTR);
        if !(1..=LOC_MAX).contains(&count) || p == 0 || p >= GUEST_BASE {
            continue;
        }
        let base = location_base(mem, buf, lo, p, count);
        return Some(LocationTable {
            record: run.start + (i * LOC_STRIDE) as u64,
            vtable: u64_at(buf, run.offset),
            base: base.unwrap_or(GUEST_BASE),
            checked: base.is_some(),
        });
    }
    None
}

fn elements_at(b: Option<&[u8]>, p: u64, count: usize) -> bool {
    let Some(b) = b else {
        return false;
    };
    if b.len() < count * LOC_ELEM {
        return false;
    }
    (0..count).all(|i| u64_at(b, i * LOC_ELEM) == p + (i * LOC_ELEM + LOC_TEXT) as u64)
}

fn location_base(mem: &dyn Mem, buf: &[u8], lo: u64, p: u64, count: usize) -> Option<u64> {
    if elements_at(
        mem.read(GUEST_BASE + p, count * LOC_ELEM).as_deref(),
        p,
        count,
    ) {
        return Some(GUEST_BASE);
    }
    let want = (p + LOC_TEXT as u64).to_le_bytes();
    let mut from = 0usize;
    while let Some(rel) = find(&buf[from..], &want) {
        let o = from + rel;
        let end = o + count * LOC_ELEM;
        if end <= buf.len() && elements_at(Some(&buf[o..end]), p, count) {
            return Some(lo + o as u64 - p);
        }
        from = o + 1;
    }
    None
}

fn read_location_raw(mem: &dyn Mem, loc: &LocationTable) -> Option<Vec<u8>> {
    let record = mem.read(loc.record, LOC_STRIDE)?;
    if u64_at(&record, 0) != loc.vtable {
        return None;
    }
    let count = u32_at(&record, LOC_COUNT) as usize;
    let p = u64_at(&record, LOC_PTR);
    if !(1..=LOC_MAX).contains(&count) || p == 0 || p >= GUEST_BASE {
        return None;
    }
    let b = mem.read(loc.base + p, count * LOC_ELEM)?;
    if loc.checked && !elements_at(Some(&b), p, count) {
        return None;
    }
    Some(b)
}

pub fn sweep_ranges(regions: &[Region]) -> Vec<(u64, u64)> {
    let mut spans: Vec<(u64, u64)> = regions
        .iter()
        .filter(|r| r.kind == MAPPED)
        .map(|r| (r.base, r.size))
        .collect();
    spans.sort_by_key(|s| s.0);
    merge(spans)
        .into_iter()
        .filter(|&(lo, hi)| hi - lo >= MIN_RANGE)
        .collect::<Vec<_>>()
        .tap_biggest_first()
}

pub fn readable_ranges(regions: &[Region]) -> Vec<(u64, u64)> {
    let mut spans: Vec<(u64, u64)> = regions.iter().map(|r| (r.base, r.size)).collect();
    spans.sort_by_key(|s| s.0);
    merge(spans)
        .into_iter()
        .filter(|&(lo, hi)| (MIN_RANGE..=MAX_RANGE).contains(&(hi - lo)))
        .collect::<Vec<_>>()
        .tap_biggest_first()
}

fn merge(spans: Vec<(u64, u64)>) -> Vec<(u64, u64)> {
    let mut out: Vec<(u64, u64)> = Vec::new();
    for (base, size) in spans {
        let end = base.saturating_add(size);
        match out.last_mut() {
            Some(last) if last.1 == base => last.1 = end,
            _ => out.push((base, end)),
        }
    }
    out
}

trait BiggestFirst {
    fn tap_biggest_first(self) -> Vec<(u64, u64)>;
}

impl BiggestFirst for Vec<(u64, u64)> {
    fn tap_biggest_first(mut self) -> Self {
        self.sort_by_key(|r| std::cmp::Reverse(r.1 - r.0));
        self
    }
}

fn read_window(mem: &dyn Mem, lo: u64, len: usize) -> Option<Vec<u8>> {
    let mut out = vec![0u8; len];
    let mut any = false;
    let mut o = 0usize;
    while o < len {
        let n = CHUNK.min(len - o);
        if copy_span(mem, lo + o as u64, n, &mut out, o) {
            any = true;
        }
        o += CHUNK;
    }
    any.then_some(out)
}

fn copy_span(mem: &dyn Mem, addr: u64, len: usize, out: &mut [u8], offset: usize) -> bool {
    if let Some(got) = mem.read(addr, len) {
        let n = got.len().min(len);
        out[offset..offset + n].copy_from_slice(&got[..n]);
        return true;
    }
    if len <= PAGE {
        return false;
    }
    let mut any = false;
    let mut done = 0usize;
    while done < len {
        let at = addr + done as u64;
        let into = (at & (PAGE as u64 - 1)) as usize;
        let n = if into == 0 { PAGE } else { PAGE - into }.min(len - done);
        if let Some(page) = mem.read(at, n) {
            let got = page.len().min(n);
            out[offset + done..offset + done + got].copy_from_slice(&page[..got]);
            any = true;
        }
        done += n;
    }
    any
}

pub fn location_strings(b: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut o = 0usize;
    while o + LOC_ELEM <= b.len() {
        out.push(text_at(b, o + LOC_TEXT));
        o += LOC_ELEM;
    }
    out
}

pub fn area_from(stage: &str, list: Option<&Value>) -> String {
    let Some(Value::List(items)) = list else {
        return stage.to_string();
    };
    let inner: Vec<&str> = items
        .iter()
        .skip(1)
        .filter_map(|v| match v {
            Value::Text(s) if !s.is_empty() && !s.starts_with("\\0") => Some(s.as_str()),
            _ => None,
        })
        .collect();
    match inner.last() {
        Some(last) => format!("{stage}/{last}"),
        None => stage.to_string(),
    }
}

pub fn read_tables(mem: &dyn Mem, tables: &LiveTables) -> Option<Vec<Vec<u8>>> {
    let mut raw = Vec::new();
    for t in &tables.records {
        if t.count == 0 {
            return None;
        }
        let l = layout(t.kind);
        let buf = mem.read(t.start, t.count * l.stride)?;
        if u64_at(&buf, 0) != t.vtable || u64_at(&buf, (t.count - 1) * l.stride) != t.vtable {
            return None;
        }
        raw.push(buf);
    }
    raw.push(mem.read(tables.b64.start, tables.b64.count * B64_STRIDE)?);
    let location = tables
        .location
        .as_ref()
        .and_then(|l| read_location_raw(mem, l))
        .unwrap_or_default();
    raw.push(location);
    Some(raw)
}

pub fn fingerprint(tables: &LiveTables, raw: &[Vec<u8>], watch_ints: &BTreeSet<u32>) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (n, t) in tables.records.iter().enumerate() {
        let l = layout(t.kind);
        let buf = &raw[n];
        if t.kind == ValueKind::Bool {
            let bits: Vec<u8> = (0..t.count)
                .map(|i| byte_at(buf, i * l.stride + l.value_offset))
                .collect();
            parts.push(hex(&bits));
            continue;
        }
        let mut vals: Vec<String> = Vec::new();
        for (&h, &i) in t.index.iter() {
            let at = i * l.stride + l.value_offset;
            if t.kind == ValueKind::String64 {
                vals.push(h.to_string());
                vals.push(text_at(buf, at));
            } else if t.kind == ValueKind::Enum || watch_ints.contains(&h) {
                vals.push(h.to_string());
                vals.push(u32_at(buf, at).to_string());
            }
        }
        parts.push(vals.join(","));
    }
    let b = &raw[tables.records.len()];
    let set: Vec<u8> = (0..tables.b64.count)
        .map(|j| byte_at(b, j * B64_STRIDE + B64_VALUE))
        .collect();
    parts.push(hex(&set));
    let location = &raw[tables.records.len() + 1];
    if !location.is_empty() {
        parts.push(location_strings(location).join(","));
    }
    parts.join("|")
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

pub fn read_live(
    mem: &dyn Mem,
    tables: &LiveTables,
    reference: &GameDataFile,
    permanent: Option<&BTreeSet<u32>>,
) -> Option<LiveRead> {
    let raw = read_tables(mem, tables)?;
    Some(build_live(tables, &raw, reference, permanent))
}

pub fn build_live(
    tables: &LiveTables,
    raw: &[Vec<u8>],
    reference: &GameDataFile,
    permanent: Option<&BTreeSet<u32>>,
) -> LiveRead {
    let mut data = reference.clone();
    let mut agreement = Vec::new();
    let mut missing_flags = Vec::new();
    for (n, t) in tables.records.iter().enumerate() {
        let l = layout(t.kind);
        let buf = &raw[n];
        let mut a = Agreement {
            kind: Some(match t.kind {
                ValueKind::Bool => AgreementKind::Bool,
                ValueKind::Int => AgreementKind::Int,
                ValueKind::Enum => AgreementKind::Enum,
                ValueKind::String64 => AgreementKind::String64,
                ValueKind::Int64 => AgreementKind::Int64,
            }),
            ..Agreement::default()
        };
        for (&h, &i) in t.index.iter() {
            let Some(prev) = reference.entry(h) else {
                continue;
            };
            if prev.ty != t.kind.type_name() {
                continue;
            }
            let value = read_value(buf, i * l.stride + l.value_offset, t.kind);
            a.checked += 1;
            if value == prev.value {
                a.agree += 1;
            }
            if t.kind == ValueKind::Bool && prev.value == Value::Bool(true) {
                a.ref_true += 1;
                if value == Value::Bool(true) {
                    a.live_true_of_ref_true += 1;
                }
            }
            if t.kind == ValueKind::Bool
                && prev.value == Value::Bool(true)
                && value == Value::Bool(false)
            {
                if permanent.is_some_and(|p| p.contains(&h)) {
                    missing_flags.push(h);
                }
                continue;
            }
            if value != prev.value {
                data.set_entry(Entry {
                    value,
                    ..prev.clone()
                });
            }
        }
        agreement.push(a);
    }

    let b = &raw[tables.records.len()];
    let mut bool64 = BTreeSet::new();
    let mut resettable = BTreeSet::new();
    for j in 0..tables.b64.count {
        let o = j * B64_STRIDE;
        let k = u64_at(b, o);
        if byte_at(b, o + B64_VALUE) == 1 {
            bool64.insert(k);
        }
        if !tables.b64.unclassified && byte_at(b, o + 8) & 0x40 != 0 {
            resettable.insert(k);
        }
    }
    let missing: Vec<u64> = if tables.b64.unclassified {
        Vec::new()
    } else {
        reference
            .bool64
            .iter()
            .copied()
            .filter(|k| !bool64.contains(k) && !resettable.contains(k))
            .collect()
    };
    agreement.push(Agreement {
        kind: Some(AgreementKind::Bool64bitKey),
        checked: reference.bool64.len(),
        agree: reference.bool64.len() - missing.len(),
        ..Agreement::default()
    });
    for k in &missing {
        bool64.insert(*k);
    }

    let location = &raw[tables.records.len() + 1];
    if !location.is_empty() {
        let prev = reference.entry(LOCATION_KEY);
        data.set_entry(Entry {
            hash: LOCATION_KEY,
            ty: TypeName::String64Array,
            value: Value::List(
                location_strings(location)
                    .into_iter()
                    .map(Value::Text)
                    .collect(),
            ),
            record_offset: prev.map_or(0, |p| p.record_offset),
            data_offset: None,
        });
    }
    data.bool64 = bool64;
    data.warnings = Vec::new();

    LiveRead {
        data,
        raw: raw.to_vec(),
        agreement,
        resettable,
        resettable_known: !tables.b64.unclassified,
        missing,
        missing_flags,
    }
}

pub fn matches_reference(agreement: &[Agreement]) -> bool {
    let Some(bool) = agreement
        .iter()
        .find(|a| a.kind == Some(AgreementKind::Bool))
    else {
        return false;
    };
    let Some(b64) = agreement
        .iter()
        .find(|a| a.kind == Some(AgreementKind::Bool64bitKey))
    else {
        return false;
    };
    let kept = if bool.ref_true > 0 {
        bool.live_true_of_ref_true as f64 / bool.ref_true as f64
    } else {
        1.0
    };
    kept >= 0.9 && b64.checked.saturating_sub(b64.agree) <= 3
}

fn read_value(buf: &[u8], at: usize, kind: ValueKind) -> Value {
    match kind {
        ValueKind::Bool => Value::Bool(byte_at(buf, at) != 0),
        ValueKind::String64 => Value::Text(text_at(buf, at)),
        ValueKind::Int => Value::Int(i32_at(buf, at)),
        ValueKind::Int64 => Value::Int64(i64_at(buf, at)),
        ValueKind::Enum => Value::UInt(u32_at(buf, at)),
    }
}

fn text_at(buf: &[u8], at: usize) -> String {
    let start = at.min(buf.len());
    let end = (at + 64).min(buf.len());
    let bytes = &buf[start..end];
    let z = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    bytes[..z].iter().map(|b| *b as char).collect()
}

fn byte_at(buf: &[u8], at: usize) -> u8 {
    buf.get(at).copied().unwrap_or(0)
}

fn u32_at(buf: &[u8], at: usize) -> u32 {
    slice::<4>(buf, at).map(u32::from_le_bytes).unwrap_or(0)
}

fn u64_at(buf: &[u8], at: usize) -> u64 {
    slice::<8>(buf, at).map(u64::from_le_bytes).unwrap_or(0)
}

fn i32_at(buf: &[u8], at: usize) -> i32 {
    u32_at(buf, at) as i32
}

fn i64_at(buf: &[u8], at: usize) -> i64 {
    u64_at(buf, at) as i64
}

fn slice<const N: usize>(buf: &[u8], at: usize) -> Option<[u8; N]> {
    buf.get(at..at + N)?.try_into().ok()
}
