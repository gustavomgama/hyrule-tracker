use std::path::PathBuf;

use app::live::rekarina::{read_rekarina_tables, RekarinaTables, MANAGER_POINTER};
use app::live::tables::{Layout, ValueKind, LAYOUTS};
use app::live::Mem;
use gamedata::parser::{parse_game_data, GameDataFile, TypeName};

const MANAGER: u64 = 0x2_0000_0000;
const SPAN: usize = 0x20_0000;
const VTABLE: u64 = 0x1_0000_2000;
const B64_AT: u64 = MANAGER + 0x1000;
const B64_COUNT_AT: u64 = 0xc58;
const B64_RECORDS_AT: u64 = 0xc60;
const MIN_KEYS: usize = 1000;
const KINDS: [ValueKind; 4] = [
    ValueKind::Bool,
    ValueKind::Int,
    ValueKind::Enum,
    ValueKind::Int64,
];

struct Fake {
    spans: Vec<(u64, Vec<u8>)>,
}

impl Mem for Fake {
    fn read(&self, addr: u64, len: usize) -> Option<Vec<u8>> {
        let (base, data) = self
            .spans
            .iter()
            .find(|(b, d)| addr >= *b && addr - *b + len as u64 <= d.len() as u64)?;
        let at = (addr - *base) as usize;
        Some(data[at..at + len].to_vec())
    }
}

#[derive(Clone, Copy)]
struct Block {
    kind: ValueKind,
    count: usize,
    stride: usize,
    records: u64,
    slots: u64,
}

struct Fixture {
    buf: Vec<u8>,
    reference: GameDataFile,
    blocks: Vec<Block>,
    keys: Vec<u64>,
}

fn put_u32(buf: &mut [u8], at: usize, v: u32) {
    buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn put_u64(buf: &mut [u8], at: usize, v: u64) {
    buf[at..at + 8].copy_from_slice(&v.to_le_bytes());
}

fn reference() -> GameDataFile {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/gamedata/types.bin");
    let bytes = std::fs::read(path).expect("types.bin");
    parse_game_data(&bytes).expect("types.bin parses")
}

fn layout(kind: ValueKind) -> &'static Layout {
    LAYOUTS
        .iter()
        .find(|l| l.kind == kind)
        .expect("every value kind has a layout")
}

fn type_of(kind: ValueKind) -> TypeName {
    match kind {
        ValueKind::Bool => TypeName::Bool,
        ValueKind::Int => TypeName::Int,
        ValueKind::Enum => TypeName::Enum,
        _ => TypeName::Int64,
    }
}

fn id(kind: ValueKind) -> u64 {
    match kind {
        ValueKind::Bool => 0,
        ValueKind::Int => 2,
        ValueKind::Enum => 6,
        _ => 22,
    }
}

fn hashes(reference: &GameDataFile, kind: ValueKind) -> Vec<u32> {
    let wanted = type_of(kind);
    reference
        .entries()
        .filter(|entry| entry.ty == wanted)
        .map(|entry| entry.hash)
        .collect()
}

impl Fixture {
    fn new() -> Self {
        let reference = reference();
        let mut keys: Vec<u64> = reference.bool64.iter().copied().collect();
        let mut next = keys.last().copied().unwrap_or(0) + 1;
        while keys.len() < MIN_KEYS {
            keys.push(next);
            next += 1;
        }
        let mut buf = vec![0u8; SPAN];
        put_u32(&mut buf, off(MANAGER + B64_COUNT_AT), keys.len() as u32);
        put_u64(&mut buf, off(MANAGER + B64_RECORDS_AT), B64_AT);
        for (i, key) in keys.iter().enumerate() {
            put_u64(&mut buf, off(B64_AT) + i * 16, *key);
        }
        let mut blocks = Vec::new();
        let mut cursor = 0x10_0000u64;
        for kind in KINDS {
            let layout = layout(kind);
            let wanted = hashes(&reference, kind);
            let count = layout.min_records.max(wanted.len());
            let records = MANAGER + cursor;
            cursor += (count * layout.stride) as u64;
            let slots = MANAGER + cursor;
            cursor += (count * 8) as u64;
            put_u64(&mut buf, off(records), VTABLE);
            put_u64(&mut buf, off(records) + (count - 1) * layout.stride, VTABLE);
            for (i, hash) in wanted.iter().enumerate() {
                put_u32(&mut buf, off(slots) + i * 8, *hash);
                put_u32(&mut buf, off(slots) + i * 8 + 4, (i % count) as u32);
            }
            let at = off(MANAGER + 0x10 + id(kind) * 0x60);
            put_u32(&mut buf, at, count as u32);
            put_u64(&mut buf, at + 8, records);
            put_u64(&mut buf, at + 0x10, slots);
            put_u32(&mut buf, at + 0x1c, count as u32);
            blocks.push(Block {
                kind,
                count,
                stride: layout.stride,
                records,
                slots,
            });
        }
        assert!(cursor as usize <= SPAN);
        Fixture {
            buf,
            reference,
            blocks,
            keys,
        }
    }

    fn mem(&self) -> Fake {
        let mut pointer = vec![0u8; 8];
        pointer[..8].copy_from_slice(&MANAGER.to_le_bytes());
        Fake {
            spans: vec![(MANAGER, self.buf.clone()), (MANAGER_POINTER, pointer)],
        }
    }

    fn set_u64(&mut self, addr: u64, v: u64) {
        put_u64(&mut self.buf, off(addr), v);
    }

    fn set_u32(&mut self, addr: u64, v: u32) {
        put_u32(&mut self.buf, off(addr), v);
    }

    fn block(&self, kind: ValueKind) -> Block {
        *self
            .blocks
            .iter()
            .find(|b| b.kind == kind)
            .expect("every kind has a block")
    }

    fn read(&self) -> Option<RekarinaTables> {
        read_rekarina_tables(&self.mem(), &self.reference, None)
    }
}

fn off(addr: u64) -> usize {
    (addr - MANAGER) as usize
}

#[test]
fn reads_the_tables_from_the_fixed_layout() {
    let fixture = Fixture::new();
    let found = fixture.read().expect("the rekarina tables are found");
    assert_eq!(found.manager, MANAGER);
    assert_eq!(found.tables.records.len(), KINDS.len());
    assert_eq!(found.tables.location, None);
    assert_eq!(found.tables.b64.start, B64_AT);
    assert_eq!(found.tables.b64.count, fixture.keys.len());
    assert!(found.tables.b64.unclassified);
    for kind in KINDS {
        let block = fixture.block(kind);
        let table = found
            .tables
            .records
            .iter()
            .find(|r| r.kind == kind)
            .expect("every kind has a table");
        assert_eq!(table.start, block.records);
        assert_eq!(table.count, block.count);
        assert_eq!(table.vtable, VTABLE);
        assert_eq!(table.index.len(), hashes(&fixture.reference, kind).len());
    }
}

#[test]
fn a_missing_manager_pointer_reads_as_not_found() {
    let fixture = Fixture::new();
    let mem = Fake {
        spans: vec![(MANAGER, fixture.buf.clone())],
    };
    assert!(read_rekarina_tables(&mem, &fixture.reference, None).is_none());
}

#[test]
fn a_changed_vtable_rejects_the_block() {
    let mut fixture = Fixture::new();
    let block = fixture.block(ValueKind::Bool);
    let last = block.records + ((block.count - 1) * block.stride) as u64;
    fixture.set_u64(last, VTABLE + 8);
    assert!(fixture.read().is_none());
}

#[test]
fn a_thin_index_rejects_the_block() {
    let mut fixture = Fixture::new();
    let block = fixture.block(ValueKind::Bool);
    fixture.set_u32(block.slots, 0);
    assert!(fixture.read().is_none());
}

#[test]
fn an_unsorted_bool_table_is_rejected() {
    let mut fixture = Fixture::new();
    let first = fixture.keys[0];
    let second = fixture.keys[1];
    fixture.set_u64(B64_AT, second);
    fixture.set_u64(B64_AT + 16, first);
    assert!(fixture.read().is_none());
}

#[test]
fn an_unchanged_layout_reuses_the_previous_tables() {
    let fixture = Fixture::new();
    let first = fixture.read().expect("first read");
    let second = read_rekarina_tables(&fixture.mem(), &fixture.reference, Some(&first))
        .expect("second read");
    assert_eq!(first, second);
}
