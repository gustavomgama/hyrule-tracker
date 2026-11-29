use std::collections::HashMap;
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::process;

const MAGIC: u32 = 0x0102_0304;
const KNOWN_VERSIONS: [u32; 1] = [0x002d_80eb];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Type {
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

impl Type {
    fn from_id(id: u32) -> Option<Type> {
        let all = [
            Type::Bool,
            Type::BoolArray,
            Type::Int,
            Type::IntArray,
            Type::Float,
            Type::FloatArray,
            Type::Enum,
            Type::EnumArray,
            Type::Vector2,
            Type::Vector2Array,
            Type::Vector3,
            Type::Vector3Array,
            Type::String16,
            Type::String16Array,
            Type::String32,
            Type::String32Array,
            Type::String64,
            Type::String64Array,
            Type::Binary,
            Type::BinaryArray,
            Type::UInt,
            Type::UIntArray,
            Type::Int64,
            Type::Int64Array,
            Type::UInt64,
            Type::UInt64Array,
            Type::WString16,
            Type::WString16Array,
            Type::WString32,
            Type::WString32Array,
            Type::WString64,
            Type::WString64Array,
            Type::Bool64bitKey,
        ];
        all.get(id as usize).copied()
    }

    fn name(self) -> &'static str {
        match self {
            Type::Bool => "Bool",
            Type::BoolArray => "BoolArray",
            Type::Int => "Int",
            Type::IntArray => "IntArray",
            Type::Float => "Float",
            Type::FloatArray => "FloatArray",
            Type::Enum => "Enum",
            Type::EnumArray => "EnumArray",
            Type::Vector2 => "Vector2",
            Type::Vector2Array => "Vector2Array",
            Type::Vector3 => "Vector3",
            Type::Vector3Array => "Vector3Array",
            Type::String16 => "String16",
            Type::String16Array => "String16Array",
            Type::String32 => "String32",
            Type::String32Array => "String32Array",
            Type::String64 => "String64",
            Type::String64Array => "String64Array",
            Type::Binary => "Binary",
            Type::BinaryArray => "BinaryArray",
            Type::UInt => "UInt",
            Type::UIntArray => "UIntArray",
            Type::Int64 => "Int64",
            Type::Int64Array => "Int64Array",
            Type::UInt64 => "UInt64",
            Type::UInt64Array => "UInt64Array",
            Type::WString16 => "WString16",
            Type::WString16Array => "WString16Array",
            Type::WString32 => "WString32",
            Type::WString32Array => "WString32Array",
            Type::WString64 => "WString64",
            Type::WString64Array => "WString64Array",
            Type::Bool64bitKey => "Bool64bitKey",
        }
    }

    fn kind(self) -> &'static str {
        match self {
            Type::Bool | Type::BoolArray => "b",
            Type::Binary | Type::BinaryArray => "x",
            Type::Vector2 | Type::Vector2Array => "v2",
            Type::Vector3 | Type::Vector3Array => "v3",
            Type::Int64 | Type::Int64Array | Type::UInt64 | Type::UInt64Array => "q",
            Type::String16
            | Type::String16Array
            | Type::String32
            | Type::String32Array
            | Type::String64
            | Type::String64Array
            | Type::WString16
            | Type::WString16Array
            | Type::WString32
            | Type::WString32Array
            | Type::WString64
            | Type::WString64Array => "s",
            Type::Float | Type::FloatArray => "f",
            Type::Int | Type::IntArray => "i",
            Type::Enum | Type::EnumArray | Type::UInt | Type::UIntArray => "u",
            Type::Bool64bitKey => "k",
        }
    }

    fn is_inline(self) -> bool {
        matches!(
            self,
            Type::Bool | Type::Int | Type::Float | Type::Enum | Type::UInt
        )
    }

    fn element_size(self) -> Option<usize> {
        match self {
            Type::IntArray | Type::FloatArray | Type::EnumArray | Type::UIntArray => Some(4),
            Type::Vector2 | Type::Vector2Array => Some(8),
            Type::Vector3 | Type::Vector3Array => Some(12),
            Type::String16 | Type::String16Array => Some(16),
            Type::String32 | Type::String32Array => Some(32),
            Type::String64 | Type::String64Array => Some(64),
            Type::WString16 | Type::WString16Array => Some(32),
            Type::WString32 | Type::WString32Array => Some(64),
            Type::WString64 | Type::WString64Array => Some(128),
            Type::Int64 | Type::Int64Array | Type::UInt64 | Type::UInt64Array => Some(8),
            _ => None,
        }
    }
}

enum Value {
    Bool(bool),
    Int(i32),
    UInt(u32),
    Float(f32),
    Int64(i64),
    UInt64(u64),
    Vector2([f32; 2]),
    Vector3([f32; 3]),
    Text(String),
    Binary(Vec<u8>),
    List(Vec<Value>),
}

struct Entry {
    hash: u32,
    record_offset: usize,
    ty: Type,
    value: Value,
}

struct GameData {
    version: u32,
    data_start: usize,
    size: usize,
    entries: Vec<Entry>,
    bool64: Vec<u64>,
    warnings: Vec<String>,
}

fn u32_at(buf: &[u8], o: usize) -> Result<u32, String> {
    let slice = buf
        .get(o..o + 4)
        .ok_or_else(|| format!("read past end of file at 0x{:x}", o))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn u64_at(buf: &[u8], o: usize) -> Result<u64, String> {
    let slice = buf
        .get(o..o + 8)
        .ok_or_else(|| format!("read past end of file at 0x{:x}", o))?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn f32_at(buf: &[u8], o: usize) -> Result<f32, String> {
    Ok(f32::from_bits(u32_at(buf, o)?))
}

fn i32_at(buf: &[u8], o: usize) -> Result<i32, String> {
    Ok(u32_at(buf, o)? as i32)
}

fn parse(buf: &[u8]) -> Result<GameData, String> {
    if buf.len() < 0x28 {
        return Err(format!("File too small ({} bytes)", buf.len()));
    }
    let magic = u32_at(buf, 0)?;
    if magic != MAGIC {
        return Err(format!("Not a GameData file (magic 0x{:x})", magic));
    }
    let version = u32_at(buf, 4)?;
    let data_start = u32_at(buf, 8)? as usize;
    if data_start < 0x28 || data_start > buf.len() || (data_start - 0x28) % 8 != 0 {
        return Err(format!(
            "Bad data offset 0x{:x} (file is {} bytes)",
            data_start,
            buf.len()
        ));
    }

    let mut warnings: Vec<String> = Vec::new();
    if !KNOWN_VERSIONS.contains(&version) {
        warnings.push(format!(
            "Unknown format version 0x{:x}; decoding may be wrong",
            version
        ));
    }

    struct Raw {
        hash: u32,
        ty: Type,
        value: u32,
        off: usize,
    }

    let mut raw: Vec<Raw> = Vec::new();
    let mut type_id = 0u32;
    let mut o = 0x28;
    while o < data_start {
        let hash = u32_at(buf, o)?;
        let value = u32_at(buf, o + 4)?;
        if hash == 0 {
            if Type::from_id(value).is_none() {
                return Err(format!("Unknown type id {} at 0x{:x}", value, o));
            }
            type_id = value;
            o += 8;
            continue;
        }
        let ty = Type::from_id(type_id)
            .ok_or_else(|| format!("Unknown type id {} at 0x{:x}", type_id, o))?;
        raw.push(Raw {
            hash,
            ty,
            value,
            off: o,
        });
        o += 8;
    }

    let empty_bool64 = |r: &Raw| r.ty == Type::Bool64bitKey && r.value == 0;

    let offsets: Vec<u32> = raw
        .iter()
        .filter(|r| !r.ty.is_inline() && !empty_bool64(r))
        .map(|r| r.value)
        .collect();
    for i in 1..offsets.len() {
        if offsets[i] < offsets[i - 1] {
            warnings.push(format!("Data offsets not ascending at entry {}", i));
        }
    }

    let mut entries: Vec<Entry> = Vec::new();
    let mut index: HashMap<u32, usize> = HashMap::new();
    let mut bool64: Vec<u64> = Vec::new();
    let mut expected_next = data_start;

    for r in &raw {
        if r.ty.is_inline() {
            let value = decode_inline(r.ty, r.value);
            place(
                &mut entries,
                &mut index,
                Entry {
                    hash: r.hash,
                    record_offset: r.off,
                    ty: r.ty,
                    value,
                },
            );
            continue;
        }
        if empty_bool64(r) {
            continue;
        }
        let off = r.value as usize;
        if off != expected_next {
            warnings.push(format!(
                "{} {:08x}: data at 0x{:x}, expected 0x{:x}",
                r.ty.name(),
                r.hash,
                off,
                expected_next
            ));
        }
        if off > buf.len() {
            return Err(format!(
                "{} {:08x} points past end of file",
                r.ty.name(),
                r.hash
            ));
        }

        if r.ty == Type::Bool64bitKey {
            if (buf.len() - off) % 8 != 0 {
                warnings.push("Bool64bitKey area is not a multiple of 8 bytes".to_string());
            }
            let mut k = off;
            while k + 8 <= buf.len() {
                let key = u64_at(buf, k)?;
                if key != 0 {
                    bool64.push(key);
                }
                k += 8;
            }
            expected_next = buf.len();
            continue;
        }

        let (value, end) = decode_at(buf, r.ty, off)?;
        place(
            &mut entries,
            &mut index,
            Entry {
                hash: r.hash,
                record_offset: r.off,
                ty: r.ty,
                value,
            },
        );
        expected_next = end;
    }
    if expected_next != buf.len() {
        warnings.push(format!(
            "Data area ends at 0x{:x}, file is 0x{:x} bytes",
            expected_next,
            buf.len()
        ));
    }

    Ok(GameData {
        version,
        data_start,
        size: buf.len(),
        entries,
        bool64,
        warnings,
    })
}

fn place(entries: &mut Vec<Entry>, index: &mut HashMap<u32, usize>, entry: Entry) {
    match index.get(&entry.hash) {
        Some(&at) => entries[at] = entry,
        None => {
            index.insert(entry.hash, entries.len());
            entries.push(entry);
        }
    }
}

fn decode_inline(ty: Type, v: u32) -> Value {
    match ty {
        Type::Bool => Value::Bool(v != 0),
        Type::Int => Value::Int(v as i32),
        Type::Float => Value::Float(f32::from_bits(v)),
        _ => Value::UInt(v),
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
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    String::from_utf16_lossy(&units)
}

fn read_scalar(buf: &[u8], ty: Type, o: usize) -> Result<Value, String> {
    match ty {
        Type::IntArray => Ok(Value::Int(i32_at(buf, o)?)),
        Type::FloatArray => Ok(Value::Float(f32_at(buf, o)?)),
        Type::EnumArray | Type::UIntArray => Ok(Value::UInt(u32_at(buf, o)?)),
        Type::Vector2 | Type::Vector2Array => Ok(Value::Vector2([
            f32_at(buf, o)?,
            f32_at(buf, o + 4)?,
        ])),
        Type::Vector3 | Type::Vector3Array => Ok(Value::Vector3([
            f32_at(buf, o)?,
            f32_at(buf, o + 4)?,
            f32_at(buf, o + 8)?,
        ])),
        Type::Int64 | Type::Int64Array => Ok(Value::Int64(u64_at(buf, o)? as i64)),
        Type::UInt64 | Type::UInt64Array => Ok(Value::UInt64(u64_at(buf, o)?)),
        Type::String16 | Type::String16Array => Ok(Value::Text(cstr(slot(buf, o, 16)))),
        Type::String32 | Type::String32Array => Ok(Value::Text(cstr(slot(buf, o, 32)))),
        Type::String64 | Type::String64Array => Ok(Value::Text(cstr(slot(buf, o, 64)))),
        Type::WString16 | Type::WString16Array => Ok(Value::Text(wstr(slot(buf, o, 32)))),
        Type::WString32 | Type::WString32Array => Ok(Value::Text(wstr(slot(buf, o, 64)))),
        Type::WString64 | Type::WString64Array => Ok(Value::Text(wstr(slot(buf, o, 128)))),
        other => Err(format!("No scalar reader for {}", other.name())),
    }
}

fn slot(buf: &[u8], o: usize, len: usize) -> &[u8] {
    let start = o.min(buf.len());
    let end = (o + len).min(buf.len());
    &buf[start..end]
}

fn decode_at(buf: &[u8], ty: Type, off: usize) -> Result<(Value, usize), String> {
    if ty == Type::Binary {
        let size = u32_at(buf, off)? as usize;
        let bytes = slot(buf, off + 4, size).to_vec();
        return Ok((Value::Binary(bytes), off + 4 + size));
    }
    if ty == Type::BoolArray {
        let count = u32_at(buf, off)? as usize;
        let words = count.div_ceil(32);
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let word = u32_at(buf, off + 4 + (i >> 5) * 4)?;
            out.push(Value::Bool((word >> (i & 31)) & 1 == 1));
        }
        return Ok((Value::List(out), off + 4 + words * 4));
    }
    if ty == Type::BinaryArray {
        let count = u32_at(buf, off)? as usize;
        let mut o = off + 4;
        let mut out = Vec::with_capacity(count);
        for _ in 0..count {
            let size = u32_at(buf, o)? as usize;
            out.push(Value::Binary(slot(buf, o + 4, size).to_vec()));
            o += 4 + size;
        }
        return Ok((Value::List(out), o));
    }
    let size = ty
        .element_size()
        .ok_or_else(|| format!("Unsupported type {}", ty.name()))?;
    if ty.name().ends_with("Array") {
        let count = u32_at(buf, off)? as usize;
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            out.push(read_scalar(buf, ty, off + 4 + i * size)?);
        }
        return Ok((Value::List(out), off + 4 + count * size));
    }
    Ok((read_scalar(buf, ty, off)?, off + size))
}

fn hex_bytes(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{:02x}", b);
    }
    s
}

fn atom(value: &Value) -> String {
    match value {
        Value::Bool(b) => {
            if *b {
                "1".to_string()
            } else {
                "0".to_string()
            }
        }
        Value::Binary(bytes) => hex_bytes(bytes),
        Value::Int(v) => v.to_string(),
        Value::UInt(v) => v.to_string(),
        Value::Float(v) => format!("{:08x}", v.to_bits()),
        Value::Int64(v) => v.to_string(),
        Value::UInt64(v) => v.to_string(),
        Value::Vector2(p) => format!("{:08x},{:08x}", p[0].to_bits(), p[1].to_bits()),
        Value::Vector3(p) => format!(
            "{:08x},{:08x},{:08x}",
            p[0].to_bits(),
            p[1].to_bits(),
            p[2].to_bits()
        ),
        Value::Text(s) => s
            .chars()
            .map(|c| format!("{:x}", c as u32))
            .collect::<Vec<_>>()
            .join(","),
        Value::List(_) => String::new(),
    }
}

fn render(ty: Type, value: &Value) -> String {
    match value {
        Value::List(items) => {
            let parts: Vec<String> = items.iter().map(atom).collect();
            format!("{}:[{}]", ty.kind(), parts.join(","))
        }
        other => format!("{}:{}", ty.kind(), atom(other)),
    }
}

fn dump(g: &GameData) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "header {} {:08x} {:08x} {} {} {}",
        g.size,
        g.version,
        g.data_start,
        g.entries.len(),
        g.bool64.len(),
        g.warnings.len()
    );
    for key in &g.bool64 {
        let _ = writeln!(out, "bool64 {:016x}", key);
    }
    for e in &g.entries {
        let _ = writeln!(
            out,
            "entry {:08x} {:06x} {} {}",
            e.hash,
            e.record_offset,
            e.ty.name(),
            render(e.ty, &e.value)
        );
    }
    out
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let path = match args.first() {
        Some(p) => p,
        None => {
            eprintln!("usage: gamedata <file.sav>");
            process::exit(2);
        }
    };
    let buf = match fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("error cannot read {}: {}", path, e);
            process::exit(1);
        }
    };
    match parse(&buf) {
        Ok(g) => print!("{}", dump(&g)),
        Err(e) => {
            eprintln!("error {}", e);
            process::exit(1);
        }
    }
}
