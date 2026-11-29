use std::collections::BTreeSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const DICT_ORDER: [&str; 4] = ["zs.zsdic", "bcett.byml.zsdic", "pack.zsdic", "bkprb.zsdic"];

fn zstd_decode(buf: &[u8], dict: Option<&[u8]>) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut reader: Box<dyn Read + '_> = match dict {
        Some(dict) => Box::new(zstd::stream::read::Decoder::with_dictionary(buf, dict)?),
        None => Box::new(zstd::stream::read::Decoder::new(buf)?),
    };
    reader.read_to_end(&mut out)?;
    Ok(out)
}

fn dict_rank(name: &str) -> usize {
    DICT_ORDER
        .iter()
        .position(|known| *known == name)
        .unwrap_or(99)
}

pub struct RomFs {
    root: PathBuf,
    dicts: Vec<Vec<u8>>,
}

impl RomFs {
    pub fn new(root: impl AsRef<Path>) -> Result<Self, String> {
        let root = root.as_ref().to_path_buf();
        let pack = root.join("Pack").join("ZsDic.pack.zs");
        let mut dicts = Vec::new();
        if pack.exists() {
            let raw = fs::read(&pack).map_err(|e| format!("{}: {e}", pack.display()))?;
            let plain = zstd_decode(&raw, None).map_err(|e| e.to_string())?;
            let mut items: Vec<(usize, Vec<u8>)> = parse_sarc(&plain)?
                .into_iter()
                .map(|(name, data)| (dict_rank(&name), data))
                .collect();
            items.sort_by_key(|(rank, _)| *rank);
            dicts = items.into_iter().map(|(_, data)| data).collect();
        }
        Ok(Self { root, dicts })
    }

    pub fn decompress(&self, buf: &[u8], name_hint: &str) -> Result<Vec<u8>, String> {
        let prefer = if name_hint.ends_with(".pack.zs") {
            2
        } else if name_hint.ends_with(".bcett.byml.zs") {
            1
        } else if name_hint.ends_with(".bkprb.zs") {
            3
        } else {
            0
        };
        let mut tries: Vec<Option<&[u8]>> = vec![self.dicts.get(prefer).map(Vec::as_slice)];
        for (i, dict) in self.dicts.iter().enumerate() {
            if i != prefer {
                tries.push(Some(dict.as_slice()));
            }
        }
        tries.push(None);
        for dict in tries {
            if let Ok(out) = zstd_decode(buf, dict) {
                return Ok(out);
            }
        }
        Err(format!("Could not decompress {name_hint}"))
    }

    pub fn read(&self, rel: &str) -> Result<Vec<u8>, String> {
        let path = self.root.join(rel);
        let buf = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if rel.ends_with(".zs") {
            self.decompress(&buf, rel)
        } else {
            Ok(buf)
        }
    }
}

fn need(buf: &[u8], at: usize, len: usize) -> Result<&[u8], String> {
    buf.get(at..at + len)
        .ok_or_else(|| format!("SARC read past end at 0x{at:x}"))
}

fn u16_at(buf: &[u8], at: usize, le: bool) -> Result<u16, String> {
    let bytes: [u8; 2] = need(buf, at, 2)?.try_into().expect("two bytes");
    Ok(if le {
        u16::from_le_bytes(bytes)
    } else {
        u16::from_be_bytes(bytes)
    })
}

fn u32_at(buf: &[u8], at: usize, le: bool) -> Result<u32, String> {
    let bytes: [u8; 4] = need(buf, at, 4)?.try_into().expect("four bytes");
    Ok(if le {
        u32::from_le_bytes(bytes)
    } else {
        u32::from_be_bytes(bytes)
    })
}

pub fn parse_sarc(buf: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    if buf.get(..4) != Some(b"SARC".as_slice()) {
        return Err("Not a SARC".into());
    }
    let le = u16_at(buf, 6, true)? == 0xfeff;
    let header_len = u16_at(buf, 4, le)? as usize;
    let data_off = u32_at(buf, 0x0c, le)? as usize;
    let sfat = header_len;
    let count = u16_at(buf, sfat + 6, le)? as usize;
    let sfnt = sfat + 0x0c + count * 16;
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    for i in 0..count {
        let at = sfat + 0x0c + i * 16;
        let attr = u32_at(buf, at + 4, le)?;
        let start = u32_at(buf, at + 8, le)? as usize;
        let end = u32_at(buf, at + 12, le)? as usize;
        let mut name = format!("#{i}");
        if attr & 0x0100_0000 != 0 {
            let at_name = sfnt + 8 + (attr & 0xffff) as usize * 4;
            let tail = buf
                .get(at_name..)
                .ok_or_else(|| format!("SARC name past end at 0x{at_name:x}"))?;
            let len = tail.iter().position(|c| *c == 0).unwrap_or(tail.len());
            name = String::from_utf8_lossy(&tail[..len]).into_owned();
        }
        let from = data_off.saturating_add(start);
        let to = data_off.saturating_add(end);
        let bytes = buf.get(from..to).unwrap_or(&[]).to_vec();
        match out.iter_mut().find(|(existing, _)| *existing == name) {
            Some(slot) => slot.1 = bytes,
            None => out.push((name, bytes)),
        }
    }
    Ok(out)
}

fn harvest_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'.' || c == b'/' || c == b'-'
}

pub fn harvest_strings(buf: &[u8], min_len: usize, out: &mut BTreeSet<String>) {
    let mut start: Option<usize> = None;
    for i in 0..=buf.len() {
        if i < buf.len() && harvest_byte(buf[i]) {
            if start.is_none() {
                start = Some(i);
            }
            continue;
        }
        if let Some(from) = start {
            if i - from >= min_len {
                out.insert(buf[from..i].iter().map(|c| *c as char).collect());
            }
        }
        start = None;
    }
    let mut start: Option<usize> = None;
    let mut i = 0;
    while i < buf.len() {
        if i + 1 < buf.len() && harvest_byte(buf[i]) && buf[i + 1] == 0 {
            if start.is_none() {
                start = Some(i);
            }
        } else if let Some(from) = start {
            if (i - from) / 2 >= min_len {
                out.insert(buf[from..i].iter().step_by(2).map(|c| *c as char).collect());
            }
            start = None;
        }
        i += 2;
    }
}
