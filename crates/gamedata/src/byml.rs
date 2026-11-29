use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Byml {
    Null,
    Bool(bool),
    Int(i32),
    Float(f32),
    U32(u32),
    I64(i64),
    U64(u64),
    Double(f64),
    Str(String),
    Bin(Vec<u8>),
    Array(Vec<Byml>),
    Map(Vec<(String, Byml)>),
    Hash32(Vec<(u32, Byml)>),
    Hash64(Vec<(u64, Byml)>),
}

impl Byml {
    pub fn get(&self, key: &str) -> Option<&Byml> {
        match self {
            Byml::Map(items) => items.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Byml]> {
        match self {
            Byml::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_map(&self) -> Option<&[(String, Byml)]> {
        match self {
            Byml::Map(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Byml::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_u32(&self) -> Option<u32> {
        match self {
            Byml::U32(n) => Some(*n),
            Byml::Int(n) => u32::try_from(*n).ok(),
            _ => None,
        }
    }

    pub fn as_i32(&self) -> Option<i32> {
        match self {
            Byml::Int(n) => Some(*n),
            Byml::U32(n) => i32::try_from(*n).ok(),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BymlError(pub String);

impl fmt::Display for BymlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for BymlError {}

fn need(b: &[u8], at: usize, len: usize) -> Result<&[u8], BymlError> {
    b.get(at..at + len)
        .ok_or_else(|| BymlError(format!("BYML read past end at 0x{at:x}")))
}

fn u8_at(b: &[u8], at: usize) -> Result<u8, BymlError> {
    Ok(need(b, at, 1)?[0])
}

fn u24_at(b: &[u8], at: usize, be: bool) -> Result<usize, BymlError> {
    let s = need(b, at, 3)?;
    Ok(if be {
        (usize::from(s[0]) << 16) | (usize::from(s[1]) << 8) | usize::from(s[2])
    } else {
        (usize::from(s[2]) << 16) | (usize::from(s[1]) << 8) | usize::from(s[0])
    })
}

fn u32_at(b: &[u8], at: usize, be: bool) -> Result<u32, BymlError> {
    let s = need(b, at, 4)?;
    let quad = [s[0], s[1], s[2], s[3]];
    Ok(if be {
        u32::from_be_bytes(quad)
    } else {
        u32::from_le_bytes(quad)
    })
}

fn u64_at(b: &[u8], at: usize, be: bool) -> Result<u64, BymlError> {
    let s = need(b, at, 8)?;
    let oct = [s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]];
    Ok(if be {
        u64::from_be_bytes(oct)
    } else {
        u64::from_le_bytes(oct)
    })
}

fn string_table(b: &[u8], at: usize, be: bool) -> Result<Vec<String>, BymlError> {
    if at == 0 {
        return Ok(Vec::new());
    }
    let count = u24_at(b, at + 1, be)?;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let rel = u32_at(b, at + 4 + i * 4, be)? as usize;
        let start = at + rel;
        let tail = b
            .get(start..)
            .ok_or_else(|| BymlError(format!("BYML string past end at 0x{start:x}")))?;
        let len = tail
            .iter()
            .position(|c| *c == 0)
            .ok_or_else(|| BymlError(format!("unterminated BYML string at 0x{start:x}")))?;
        out.push(String::from_utf8_lossy(&tail[..len]).into_owned());
    }
    Ok(out)
}

pub fn parse_byml(b: &[u8]) -> Result<Byml, BymlError> {
    let be = match need(b, 0, 2)? {
        [b'B', b'Y'] => true,
        [b'Y', b'B'] => false,
        _ => return Err(BymlError("Not a BYML file".into())),
    };
    let keys = string_table(b, u32_at(b, 4, be)? as usize, be)?;
    let strs = string_table(b, u32_at(b, 8, be)? as usize, be)?;
    let root = u32_at(b, 12, be)? as usize;
    if root == 0 {
        return Ok(Byml::Null);
    }
    node(b, be, &keys, &strs, root)
}

fn node(
    b: &[u8],
    be: bool,
    keys: &[String],
    strs: &[String],
    at: usize,
) -> Result<Byml, BymlError> {
    let ty = u8_at(b, at)?;
    let count = u24_at(b, at + 1, be)?;
    match ty {
        0xc0 => {
            let values = at + 4 + ((count + 3) & !3);
            let mut out = Vec::with_capacity(count);
            for i in 0..count {
                let elem_ty = u8_at(b, at + 4 + i)?;
                let at_value = u32_at(b, values + i * 4, be)? as usize;
                out.push(value(b, be, keys, strs, elem_ty, at_value)?);
            }
            Ok(Byml::Array(out))
        }
        0xc1 => {
            let mut out = Vec::with_capacity(count);
            for i in 0..count {
                let entry = at + 4 + i * 8;
                let key = u24_at(b, entry, be)?;
                let name = keys
                    .get(key)
                    .ok_or_else(|| BymlError(format!("BYML key index {key} out of range")))?
                    .clone();
                let elem_ty = u8_at(b, entry + 3)?;
                let at_value = u32_at(b, entry + 4, be)? as usize;
                out.push((name, value(b, be, keys, strs, elem_ty, at_value)?));
            }
            Ok(Byml::Map(out))
        }
        0x20 | 0x21 => {
            let width = if ty == 0x20 { 8 } else { 12 };
            let types = at + 4 + count * width;
            let mut narrow = Vec::new();
            let mut wide = Vec::new();
            for i in 0..count {
                let entry = at + 4 + i * width;
                let elem_ty = u8_at(b, types + i)?;
                let at_value = u32_at(b, entry + width - 4, be)? as usize;
                let item = value(b, be, keys, strs, elem_ty, at_value)?;
                if ty == 0x20 {
                    narrow.push((u32_at(b, entry, be)?, item));
                } else {
                    wide.push((u64_at(b, entry, be)?, item));
                }
            }
            if ty == 0x20 {
                Ok(Byml::Hash32(narrow))
            } else {
                Ok(Byml::Hash64(wide))
            }
        }
        _ => Err(BymlError(format!("Unknown BYML node 0x{ty:x} at 0x{at:x}"))),
    }
}

fn value(
    b: &[u8],
    be: bool,
    keys: &[String],
    strs: &[String],
    ty: u8,
    at: usize,
) -> Result<Byml, BymlError> {
    Ok(match ty {
        0xa0 => Byml::Str(
            strs.get(at)
                .ok_or_else(|| BymlError(format!("BYML string index {at} out of range")))?
                .clone(),
        ),
        0xa1 => {
            let len = u32_at(b, at, be)? as usize;
            Byml::Bin(need(b, at + 4, len)?.to_vec())
        }
        0xd0 => Byml::Bool(at != 0),
        0xd1 => Byml::Int(at as i32),
        0xd2 => Byml::Float(f32::from_bits(at as u32)),
        0xd3 => Byml::U32(at as u32),
        0xd4 => Byml::I64(u64_at(b, at, be)? as i64),
        0xd5 => Byml::U64(u64_at(b, at, be)?),
        0xd6 => Byml::Double(f64::from_bits(u64_at(b, at, be)?)),
        0xff => Byml::Null,
        _ => node(b, be, keys, strs, at)?,
    })
}
