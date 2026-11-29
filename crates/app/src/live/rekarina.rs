use std::collections::{BTreeMap, BTreeSet};

use gamedata::parser::{GameDataFile, TypeName};

use super::mem::Mem;
use super::tables::{B64Table, LiveTables, RecordTable, ValueKind, LAYOUTS};

pub const REKARINA_MAIN_BASE: u64 = 0x70_0000_0000;
pub const REKARINA_MIN_ADDRESS: u64 = 0x0001_0000_0000;

pub const MANAGER_POINTER: u64 = REKARINA_MAIN_BASE + 0x04e8_42a8;
const ADDRESS_LIMIT: u64 = 0x80_0000_0000;
const BLOCK_START: u64 = 0x10;
const BLOCK_STRIDE: u64 = 0x60;
const BLOCK_SIZE: usize = 0x20;
const B64_COUNT: u64 = 0xc58;
const B64_RECORDS: u64 = 0xc60;
const B64_STRIDE: usize = 0x10;
const MAX_ENTRIES: usize = 1 << 20;
const MIN_B64: usize = 1000;
const MAX_B64: usize = 100_000;

const REQUIRED: [ValueKind; 3] = [ValueKind::Bool, ValueKind::Int, ValueKind::Enum];
const SIGNED: [ValueKind; 4] = [
    ValueKind::Bool,
    ValueKind::Int,
    ValueKind::Enum,
    ValueKind::Int64,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RekarinaTables {
    pub manager: u64,
    pub signature: String,
    pub tables: LiveTables,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Block {
    kind: ValueKind,
    count: usize,
    records: u64,
    slots: u64,
    capacity: usize,
    vtable: u64,
}

fn type_id(kind: ValueKind) -> u64 {
    match kind {
        ValueKind::Bool => 0,
        ValueKind::Int => 2,
        ValueKind::Enum => 6,
        _ => 22,
    }
}

fn type_name(kind: ValueKind) -> &'static str {
    match kind {
        ValueKind::Bool => "Bool",
        ValueKind::Int => "Int",
        ValueKind::Enum => "Enum",
        _ => "Int64",
    }
}

fn type_of(kind: ValueKind) -> TypeName {
    match kind {
        ValueKind::Bool => TypeName::Bool,
        ValueKind::Int => TypeName::Int,
        ValueKind::Enum => TypeName::Enum,
        _ => TypeName::Int64,
    }
}

fn in_range(addr: u64, len: u64) -> bool {
    addr >= REKARINA_MIN_ADDRESS
        && addr
            .checked_add(len)
            .is_some_and(|end| end <= ADDRESS_LIMIT)
}

fn u32_at(buf: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(buf.get(at..at + 4)?.try_into().ok()?))
}

fn u64_at(buf: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(buf.get(at..at + 8)?.try_into().ok()?))
}

fn read_u32(mem: &dyn Mem, addr: u64) -> Option<u32> {
    let buf = mem.read(addr, 4)?;
    if buf.len() != 4 {
        return None;
    }
    u32_at(&buf, 0)
}

fn read_u64(mem: &dyn Mem, addr: u64) -> Option<u64> {
    let buf = mem.read(addr, 8)?;
    if buf.len() != 8 {
        return None;
    }
    u64_at(&buf, 0)
}

fn type_block(mem: &dyn Mem, manager: u64, kind: ValueKind) -> Option<Block> {
    let layout = LAYOUTS.iter().find(|l| l.kind == kind)?;
    let at = manager + BLOCK_START + type_id(kind) * BLOCK_STRIDE;
    let buf = mem.read(at, BLOCK_SIZE)?;
    if buf.len() != BLOCK_SIZE {
        return None;
    }
    let count = u32_at(&buf, 0)? as usize;
    let records = u64_at(&buf, 8)?;
    let slots = u64_at(&buf, 0x10)?;
    let capacity = u32_at(&buf, 0x1c)? as usize;
    if count < layout.min_records
        || count > MAX_ENTRIES
        || capacity < count
        || capacity > MAX_ENTRIES
    {
        return None;
    }
    let stride = layout.stride as u64;
    if !in_range(records, count as u64 * stride) || !in_range(slots, capacity as u64 * 8) {
        return None;
    }
    let first = read_u64(mem, records)?;
    let last = read_u64(mem, records + (count - 1) as u64 * stride)?;
    if first == 0 || first != last || !in_range(first, 8) {
        return None;
    }
    Some(Block {
        kind,
        count,
        records,
        slots,
        capacity,
        vtable: first,
    })
}

fn index_map(mem: &dyn Mem, block: &Block, wanted: &BTreeSet<u32>) -> Option<BTreeMap<u32, usize>> {
    let len = block.capacity * 8;
    let bytes = mem.read(block.slots, len)?;
    if bytes.len() != len {
        return None;
    }
    let mut index = BTreeMap::new();
    for chunk in bytes.as_chunks::<8>().0 {
        let hash = u32_at(chunk, 0)?;
        if hash == 0 {
            continue;
        }
        let record = u32_at(chunk, 4)? as usize;
        if record >= block.count {
            return None;
        }
        if !wanted.contains(&hash) {
            continue;
        }
        if let Some(seen) = index.get(&hash) {
            if *seen != record {
                return None;
            }
        }
        index.insert(hash, record);
    }
    if index.len() * 10 < wanted.len() * 9 {
        return None;
    }
    Some(index)
}

fn b64_table(mem: &dyn Mem, manager: u64, reference: &GameDataFile) -> Option<B64Table> {
    let count = read_u32(mem, manager + B64_COUNT)? as usize;
    let records = read_u64(mem, manager + B64_RECORDS)?;
    if !(MIN_B64..=MAX_B64).contains(&count) || !in_range(records, count as u64 * B64_STRIDE as u64)
    {
        return None;
    }
    let len = count * B64_STRIDE;
    let bytes = mem.read(records, len)?;
    if bytes.len() != len {
        return None;
    }
    let mut keys = BTreeSet::new();
    let mut previous = 0u64;
    for chunk in bytes.as_chunks::<B64_STRIDE>().0 {
        let key = u64_at(chunk, 0)?;
        if key <= previous {
            return None;
        }
        keys.insert(key);
        previous = key;
    }
    if !reference.bool64.is_empty() {
        let found = reference
            .bool64
            .iter()
            .filter(|key| keys.contains(key))
            .count();
        if found * 10 < reference.bool64.len() * 9 {
            return None;
        }
    }
    Some(B64Table {
        start: records,
        count,
        unclassified: true,
    })
}

fn hashes_of(reference: &GameDataFile, kind: ValueKind) -> Vec<u32> {
    let wanted = type_of(kind);
    let mut hashes: Vec<u32> = reference
        .entries()
        .filter(|entry| entry.ty == wanted)
        .map(|entry| entry.hash)
        .collect();
    hashes.sort_unstable();
    hashes
}

fn ref_signature(reference: &GameDataFile) -> String {
    SIGNED
        .iter()
        .map(|kind| {
            let hashes: Vec<String> = hashes_of(reference, *kind)
                .iter()
                .map(u32::to_string)
                .collect();
            format!("{}:{}", type_name(*kind), hashes.join(","))
        })
        .collect::<Vec<_>>()
        .join("|")
}

pub fn read_rekarina_tables(
    mem: &dyn Mem,
    reference: &GameDataFile,
    previous: Option<&RekarinaTables>,
) -> Option<RekarinaTables> {
    let manager = read_u64(mem, MANAGER_POINTER)?;
    if !in_range(manager, B64_RECORDS + 8) {
        return None;
    }
    let mut blocks = Vec::new();
    for kind in REQUIRED {
        blocks.push(type_block(mem, manager, kind)?);
    }
    if !hashes_of(reference, ValueKind::Int64).is_empty() {
        blocks.push(type_block(mem, manager, ValueKind::Int64)?);
    }
    let b64 = b64_table(mem, manager, reference)?;
    let mut parts = vec![format!("{manager:x}")];
    for block in &blocks {
        parts.push(format!(
            "{}:{}:{:x}:{:x}:{}",
            type_name(block.kind),
            block.count,
            block.records,
            block.slots,
            block.capacity
        ));
    }
    parts.push(b64.count.to_string());
    parts.push(format!("{:x}", b64.start));
    parts.push(ref_signature(reference));
    let signature = parts.join(":");
    if let Some(previous) = previous {
        if previous.manager == manager && previous.signature == signature {
            return Some(previous.clone());
        }
    }
    let mut records = Vec::new();
    for block in &blocks {
        let wanted: BTreeSet<u32> = hashes_of(reference, block.kind).into_iter().collect();
        let index = index_map(mem, block, &wanted)?;
        records.push(RecordTable {
            kind: block.kind,
            start: block.records,
            count: block.count,
            index,
            vtable: block.vtable,
        });
    }
    Some(RekarinaTables {
        manager,
        signature,
        tables: LiveTables {
            records,
            b64,
            location: None,
        },
    })
}
