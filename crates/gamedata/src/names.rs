use std::collections::BTreeMap;
use std::fs;
use std::io::BufWriter;
use std::path::Path;

use serde::Serialize;
use serde_json::ser::{PrettyFormatter, Serializer};
use serde_json::Value;

use crate::murmur3::hex32;

pub struct NameTable {
    pub keys: BTreeMap<u32, String>,
    pub enums: BTreeMap<u32, String>,
}

impl NameTable {
    pub fn empty() -> Self {
        Self {
            keys: BTreeMap::new(),
            enums: BTreeMap::new(),
        }
    }
}

fn hex_key(key: &str) -> u32 {
    let digits = key
        .strip_prefix("0x")
        .or_else(|| key.strip_prefix("0X"))
        .unwrap_or(key);
    u64::from_str_radix(digits, 16)
        .map(|v| v as u32)
        .unwrap_or(0)
}

fn read_map(node: Option<&Value>) -> BTreeMap<u32, String> {
    let mut out = BTreeMap::new();
    if let Some(Value::Object(map)) = node {
        for (key, value) in map {
            if let Value::String(name) = value {
                out.insert(hex_key(key), name.clone());
            }
        }
    }
    out
}

pub fn load_names(path: &Path) -> NameTable {
    let Ok(text) = fs::read_to_string(path) else {
        return NameTable::empty();
    };
    let Ok(parsed) = serde_json::from_str::<Value>(&text) else {
        return NameTable::empty();
    };
    NameTable {
        keys: read_map(parsed.get("keys")),
        enums: read_map(parsed.get("enums")),
    }
}

fn hex_map(map: &BTreeMap<u32, String>) -> BTreeMap<String, String> {
    map.iter()
        .map(|(hash, name)| (hex32(*hash), name.clone()))
        .collect()
}

#[derive(Serialize)]
struct NamesFile<'a> {
    revision: &'a str,
    keys: BTreeMap<String, String>,
    enums: BTreeMap<String, String>,
}

pub fn save_names(path: &Path, table: &NameTable, revision: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| format!("{}: {err}", parent.display()))?;
    }
    let file = fs::File::create(path).map_err(|err| format!("{}: {err}", path.display()))?;
    let root = NamesFile {
        revision,
        keys: hex_map(&table.keys),
        enums: hex_map(&table.enums),
    };
    let mut ser =
        Serializer::with_formatter(BufWriter::new(file), PrettyFormatter::with_indent(b" "));
    root.serialize(&mut ser)
        .map_err(|err| format!("{}: {err}", path.display()))
}
