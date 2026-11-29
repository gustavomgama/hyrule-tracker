use std::collections::{BTreeSet, HashMap};
use std::fmt;

use crate::murmur3::hex32;

pub const MAGIC: u32 = 0x0102_0304;
pub const KNOWN_VERSIONS: [u32; 1] = [0x002d_80eb];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TypeName {
    Bool,
    BoolArray,
    Int,
    IntArray,
    Float,
    FloatArray,
    Enum,
    EnumArray,
    Vector2,
    Vector2Array,
    Vector3,
    Vector3Array,
    String16,
    String16Array,
    String32,
    String32Array,
    String64,
    String64Array,
    Binary,
    BinaryArray,
    UInt,
    UIntArray,
    Int64,
    Int64Array,
    UInt64,
    UInt64Array,
    WString16,
    WString16Array,
    WString32,
    WString32Array,
    WString64,
    WString64Array,
    Bool64bitKey,
}

pub const TYPE_NAMES: [TypeName; 33] = [
    TypeName::Bool,
    TypeName::BoolArray,
    TypeName::Int,
    TypeName::IntArray,
    TypeName::Float,
    TypeName::FloatArray,
    TypeName::Enum,
    TypeName::EnumArray,
    TypeName::Vector2,
    TypeName::Vector2Array,
    TypeName::Vector3,
    TypeName::Vector3Array,
    TypeName::String16,
    TypeName::String16Array,
    TypeName::String32,
    TypeName::String32Array,
    TypeName::String64,
    TypeName::String64Array,
    TypeName::Binary,
    TypeName::BinaryArray,
    TypeName::UInt,
    TypeName::UIntArray,
    TypeName::Int64,
    TypeName::Int64Array,
    TypeName::UInt64,
    TypeName::UInt64Array,
    TypeName::WString16,
    TypeName::WString16Array,
    TypeName::WString32,
    TypeName::WString32Array,
    TypeName::WString64,
    TypeName::WString64Array,
    TypeName::Bool64bitKey,
];

impl TypeName {
    pub fn from_id(id: u32) -> Option<Self> {
        TYPE_NAMES.get(id as usize).copied()
    }

    pub fn name(self) -> &'static str {
        match self {
            TypeName::Bool => "Bool",
            TypeName::BoolArray => "BoolArray",
            TypeName::Int => "Int",
            TypeName::IntArray => "IntArray",
            TypeName::Float => "Float",
            TypeName::FloatArray => "FloatArray",
            TypeName::Enum => "Enum",
            TypeName::EnumArray => "EnumArray",
            TypeName::Vector2 => "Vector2",
            TypeName::Vector2Array => "Vector2Array",
            TypeName::Vector3 => "Vector3",
            TypeName::Vector3Array => "Vector3Array",
            TypeName::String16 => "String16",
            TypeName::String16Array => "String16Array",
            TypeName::String32 => "String32",
            TypeName::String32Array => "String32Array",
            TypeName::String64 => "String64",
            TypeName::String64Array => "String64Array",
            TypeName::Binary => "Binary",
            TypeName::BinaryArray => "BinaryArray",
            TypeName::UInt => "UInt",
            TypeName::UIntArray => "UIntArray",
            TypeName::Int64 => "Int64",
            TypeName::Int64Array => "Int64Array",
            TypeName::UInt64 => "UInt64",
            TypeName::UInt64Array => "UInt64Array",
            TypeName::WString16 => "WString16",
            TypeName::WString16Array => "WString16Array",
            TypeName::WString32 => "WString32",
            TypeName::WString32Array => "WString32Array",
            TypeName::WString64 => "WString64",
            TypeName::WString64Array => "WString64Array",
            TypeName::Bool64bitKey => "Bool64bitKey",
        }
    }

    pub fn kind(self) -> &'static str {
        match self {
            TypeName::Bool | TypeName::BoolArray | TypeName::Bool64bitKey => "b",
            TypeName::Binary | TypeName::BinaryArray => "x",
            TypeName::Vector2 | TypeName::Vector2Array => "v2",
            TypeName::Vector3 | TypeName::Vector3Array => "v3",
            TypeName::Int64 | TypeName::Int64Array | TypeName::UInt64 | TypeName::UInt64Array => {
                "q"
            }
            TypeName::String16
            | TypeName::String16Array
            | TypeName::String32
            | TypeName::String32Array
            | TypeName::String64
            | TypeName::String64Array
            | TypeName::WString16
            | TypeName::WString16Array
            | TypeName::WString32
            | TypeName::WString32Array
            | TypeName::WString64
            | TypeName::WString64Array => "s",
            TypeName::Float | TypeName::FloatArray => "f",
            TypeName::Int | TypeName::IntArray => "i",
            TypeName::Enum | TypeName::EnumArray | TypeName::UInt | TypeName::UIntArray => "u",
        }
    }

    pub fn is_inline(self) -> bool {
        matches!(
            self,
            TypeName::Bool | TypeName::Int | TypeName::Float | TypeName::Enum | TypeName::UInt
        )
    }

    pub fn element_size(self) -> Option<usize> {
        match self {
            TypeName::IntArray
            | TypeName::FloatArray
            | TypeName::EnumArray
            | TypeName::UIntArray => Some(4),
            TypeName::Vector2 | TypeName::Vector2Array => Some(8),
            TypeName::Vector3 | TypeName::Vector3Array => Some(12),
            TypeName::String16 | TypeName::String16Array => Some(16),
            TypeName::String32 | TypeName::String32Array => Some(32),
            TypeName::String64 | TypeName::String64Array => Some(64),
            TypeName::WString16 | TypeName::WString16Array => Some(32),
            TypeName::WString32 | TypeName::WString32Array => Some(64),
            TypeName::WString64 | TypeName::WString64Array => Some(128),
            TypeName::Int64 | TypeName::Int64Array | TypeName::UInt64 | TypeName::UInt64Array => {
                Some(8)
            }
            _ => None,
        }
    }
}

impl fmt::Display for TypeName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Bool(bool),
    Int(i32),
    UInt(u32),
    Float(f32),
    Int64(i64),
    UInt64(u64),
    Vector2([f32; 2]),
    Vector3([f32; 3]),
    Text(String),
    Binary(String),
    List(Vec<Value>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub hash: u32,
    pub ty: TypeName,
    pub value: Value,
    pub record_offset: usize,
    pub data_offset: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct GameDataFile {
    pub version: u32,
    pub data_start: usize,
    pub size: usize,
    entries: Vec<Entry>,
    index: HashMap<u32, usize>,
    pub bool64: BTreeSet<u64>,
    pub bool64_hash: Option<u32>,
    pub warnings: Vec<String>,
}

impl GameDataFile {
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter()
    }

    pub fn entry(&self, hash: u32) -> Option<&Entry> {
        self.index.get(&hash).map(|at| &self.entries[*at])
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn set_entry(&mut self, entry: Entry) {
        match self.index.get(&entry.hash) {
            Some(at) => self.entries[*at] = entry,
            None => {
                self.index.insert(entry.hash, self.entries.len());
                self.entries.push(entry);
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct GameDataError(pub String);

impl fmt::Display for GameDataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for GameDataError {}

struct Raw {
    hash: u32,
    ty: TypeName,
    value: u32,
    off: usize,
}

pub fn parse_game_data(buf: &[u8]) -> Result<GameDataFile, GameDataError> {
    if buf.len() < 0x28 {
        return Err(GameDataError(format!(
            "File too small ({} bytes)",
            buf.len()
        )));
    }
    let magic = u32_at(buf, 0)?;
    if magic != MAGIC {
        return Err(GameDataError(format!(
            "Not a GameData file (magic 0x{magic:x})"
        )));
    }
    let version = u32_at(buf, 4)?;
    let data_start = u32_at(buf, 8)? as usize;
    if data_start < 0x28 || data_start > buf.len() || !(data_start - 0x28).is_multiple_of(8) {
        return Err(GameDataError(format!(
            "Bad data offset 0x{data_start:x} (file is {} bytes)",
            buf.len()
        )));
    }

    let mut warnings = Vec::new();
    if !KNOWN_VERSIONS.contains(&version) {
        warnings.push(format!(
            "Unknown format version 0x{version:x}; decoding may be wrong"
        ));
    }

    let mut raw: Vec<Raw> = Vec::new();
    let mut type_id = 0u32;
    let mut o = 0x28;
    while o < data_start {
        let hash = u32_at(buf, o)?;
        let value = u32_at(buf, o + 4)?;
        if hash == 0 {
            if TypeName::from_id(value).is_none() {
                return Err(GameDataError(format!("Unknown type id {value} at 0x{o:x}")));
            }
            type_id = value;
            o += 8;
            continue;
        }
        let ty = TypeName::from_id(type_id)
            .ok_or_else(|| GameDataError(format!("Unknown type id {type_id} at 0x{o:x}")))?;
        raw.push(Raw {
            hash,
            ty,
            value,
            off: o,
        });
        o += 8;
    }

    let empty_bool64 = |r: &Raw| r.ty == TypeName::Bool64bitKey && r.value == 0;

    let offsets: Vec<u32> = raw
        .iter()
        .filter(|r| !r.ty.is_inline() && !empty_bool64(r))
        .map(|r| r.value)
        .collect();
    for (i, pair) in offsets.windows(2).enumerate() {
        if pair[1] < pair[0] {
            warnings.push(format!("Data offsets not ascending at entry {}", i + 1));
        }
    }

    let mut file = GameDataFile {
        version,
        data_start,
        size: buf.len(),
        entries: Vec::new(),
        index: HashMap::new(),
        bool64: BTreeSet::new(),
        bool64_hash: None,
        warnings,
    };
    let mut expected_next = data_start;

    for r in &raw {
        if r.ty.is_inline() {
            file.set_entry(Entry {
                hash: r.hash,
                ty: r.ty,
                value: decode_inline(r.ty, r.value),
                record_offset: r.off,
                data_offset: None,
            });
            continue;
        }
        if empty_bool64(r) {
            file.bool64_hash = Some(r.hash);
            continue;
        }
        let off = r.value as usize;
        if off != expected_next {
            file.warnings.push(format!(
                "{} {}: data at 0x{:x}, expected 0x{:x}",
                r.ty.name(),
                hex32(r.hash),
                off,
                expected_next
            ));
        }
        if off > buf.len() {
            return Err(GameDataError(format!(
                "{} {} points past end of file",
                r.ty.name(),
                hex32(r.hash)
            )));
        }

        if r.ty == TypeName::Bool64bitKey {
            file.bool64_hash = Some(r.hash);
            if !(buf.len() - off).is_multiple_of(8) {
                file.warnings
                    .push("Bool64bitKey area is not a multiple of 8 bytes".to_string());
            }
            let mut k = off;
            while k + 8 <= buf.len() {
                let key = u64_at(buf, k)?;
                if key != 0 {
                    file.bool64.insert(key);
                }
                k += 8;
            }
            expected_next = buf.len();
            continue;
        }

        let (value, end) = decode_at(buf, r.ty, off)?;
        file.set_entry(Entry {
            hash: r.hash,
            ty: r.ty,
            value,
            record_offset: r.off,
            data_offset: Some(off),
        });
        expected_next = end;
    }
    if expected_next != buf.len() {
        file.warnings.push(format!(
            "Data area ends at 0x{:x}, file is 0x{:x} bytes",
            expected_next,
            buf.len()
        ));
    }

    Ok(file)
}

fn slice_at(buf: &[u8], at: usize, len: usize) -> Result<&[u8], GameDataError> {
    buf.get(at..at + len)
        .ok_or_else(|| GameDataError(format!("read past end of file at 0x{at:x}")))
}

fn u32_at(buf: &[u8], at: usize) -> Result<u32, GameDataError> {
    let bytes: [u8; 4] = slice_at(buf, at, 4)?
        .try_into()
        .map_err(|_| GameDataError(format!("read past end of file at 0x{at:x}")))?;
    Ok(u32::from_le_bytes(bytes))
}

fn u64_at(buf: &[u8], at: usize) -> Result<u64, GameDataError> {
    let bytes: [u8; 8] = slice_at(buf, at, 8)?
        .try_into()
        .map_err(|_| GameDataError(format!("read past end of file at 0x{at:x}")))?;
    Ok(u64::from_le_bytes(bytes))
}

fn f32_at(buf: &[u8], at: usize) -> Result<f32, GameDataError> {
    Ok(f32::from_bits(u32_at(buf, at)?))
}

fn decode_inline(ty: TypeName, value: u32) -> Value {
    match ty {
        TypeName::Bool => Value::Bool(value != 0),
        TypeName::Int => Value::Int(value as i32),
        TypeName::Float => Value::Float(f32::from_bits(value)),
        _ => Value::UInt(value),
    }
}

fn field(buf: &[u8], at: usize, len: usize) -> &[u8] {
    let tail = buf.get(at..).unwrap_or(&[]);
    &tail[..len.min(tail.len())]
}

fn hex_slice(buf: &[u8], at: usize, len: usize) -> String {
    field(buf, at, len)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn read_scalar(buf: &[u8], ty: TypeName, at: usize) -> Result<Value, GameDataError> {
    Ok(match ty {
        TypeName::IntArray => Value::Int(u32_at(buf, at)? as i32),
        TypeName::FloatArray => Value::Float(f32_at(buf, at)?),
        TypeName::EnumArray | TypeName::UIntArray => Value::UInt(u32_at(buf, at)?),
        TypeName::Vector2 | TypeName::Vector2Array => {
            Value::Vector2([f32_at(buf, at)?, f32_at(buf, at + 4)?])
        }
        TypeName::Vector3 | TypeName::Vector3Array => {
            Value::Vector3([f32_at(buf, at)?, f32_at(buf, at + 4)?, f32_at(buf, at + 8)?])
        }
        TypeName::Int64 | TypeName::Int64Array => Value::Int64(u64_at(buf, at)? as i64),
        TypeName::UInt64 | TypeName::UInt64Array => Value::UInt64(u64_at(buf, at)?),
        TypeName::String16 | TypeName::String16Array => Value::Text(cstr(field(buf, at, 16))),
        TypeName::String32 | TypeName::String32Array => Value::Text(cstr(field(buf, at, 32))),
        TypeName::String64 | TypeName::String64Array => Value::Text(cstr(field(buf, at, 64))),
        TypeName::WString16 | TypeName::WString16Array => Value::Text(wstr(field(buf, at, 32))),
        TypeName::WString32 | TypeName::WString32Array => Value::Text(wstr(field(buf, at, 64))),
        TypeName::WString64 | TypeName::WString64Array => Value::Text(wstr(field(buf, at, 128))),
        other => {
            return Err(GameDataError(format!(
                "No scalar reader for {}",
                other.name()
            )))
        }
    })
}

fn decode_at(buf: &[u8], ty: TypeName, at: usize) -> Result<(Value, usize), GameDataError> {
    match ty {
        TypeName::Binary => {
            let size = u32_at(buf, at)? as usize;
            Ok((Value::Binary(hex_slice(buf, at + 4, size)), at + 4 + size))
        }
        TypeName::BoolArray => {
            let count = u32_at(buf, at)? as usize;
            let mut out = Vec::new();
            for i in 0..count {
                let word = u32_at(buf, at + 4 + (i >> 5) * 4)?;
                out.push(Value::Bool((word >> (i & 31)) & 1 == 1));
            }
            Ok((Value::List(out), at + 4 + count.div_ceil(32) * 4))
        }
        TypeName::BinaryArray => {
            let count = u32_at(buf, at)? as usize;
            let mut o = at + 4;
            let mut out = Vec::new();
            for _ in 0..count {
                let size = u32_at(buf, o)? as usize;
                out.push(Value::Binary(hex_slice(buf, o + 4, size)));
                o += 4 + size;
            }
            Ok((Value::List(out), o))
        }
        _ => {
            let size = ty
                .element_size()
                .ok_or_else(|| GameDataError(format!("Unsupported type {}", ty.name())))?;
            if ty.name().ends_with("Array") {
                let count = u32_at(buf, at)? as usize;
                let mut out = Vec::new();
                for i in 0..count {
                    out.push(read_scalar(buf, ty, at + 4 + i * size)?);
                }
                Ok((Value::List(out), at + 4 + count * size))
            } else {
                Ok((read_scalar(buf, ty, at)?, at + size))
            }
        }
    }
}

fn cstr(s: &[u8]) -> String {
    let first_zero = s.iter().position(|&c| c == 0);
    if first_zero == Some(0) && s.iter().any(|&c| c != 0) {
        let rest = &s[1..];
        let end = rest.iter().position(|&c| c == 0).unwrap_or(rest.len());
        return format!("\\0{}", String::from_utf8_lossy(&rest[..end]));
    }
    let end = first_zero.unwrap_or(s.len());
    String::from_utf8_lossy(&s[..end]).into_owned()
}

fn wstr(s: &[u8]) -> String {
    let mut end = s.len();
    let mut i = 0;
    while i + 1 < s.len() {
        if s[i] == 0 && s[i + 1] == 0 {
            end = i;
            break;
        }
        i += 2;
    }
    let units: Vec<u16> = s[..end]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    String::from_utf16_lossy(&units)
}
