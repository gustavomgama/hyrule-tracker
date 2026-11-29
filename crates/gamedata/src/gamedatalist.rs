use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::byml::{parse_byml, Byml};
use crate::murmur3::murmur3_str;
use crate::romfs::RomFs;

pub struct GameDataList {
    pub revision: String,
    pub keys: BTreeSet<(bool, u64)>,
    pub enum_names: BTreeMap<u32, String>,
}

impl GameDataList {
    pub fn want_hashes(&self) -> BTreeSet<u32> {
        self.keys
            .iter()
            .filter(|(wide, _)| !wide)
            .map(|(_, value)| *value as u32)
            .collect()
    }
}

fn is_list_name(name: &str) -> bool {
    match name
        .strip_prefix("GameDataList.Product.")
        .and_then(|rest| rest.strip_suffix(".byml.zs"))
    {
        Some(digits) => !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()),
        None => false,
    }
}

pub fn find_game_data_list(root: &Path) -> Option<String> {
    let mut names: Vec<String> = fs::read_dir(root.join("GameData"))
        .ok()?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| is_list_name(name))
        .collect();
    names.sort();
    names.pop().map(|name| format!("GameData/{name}"))
}

fn hash_key(node: Option<&Byml>) -> Option<(bool, u64)> {
    match node? {
        Byml::U32(value) => Some((false, u64::from(*value))),
        Byml::Int(value) => Some((false, u64::from(*value as u32))),
        Byml::U64(value) => Some((true, *value)),
        Byml::I64(value) => Some((true, *value as u64)),
        _ => None,
    }
}

fn revision_of(rel: &str) -> String {
    let mut digits = String::new();
    if let Some(at) = rel.find("Product.") {
        for c in rel[at + 8..].chars() {
            if c.is_ascii_digit() {
                digits.push(c);
            } else {
                break;
            }
        }
    }
    if digits.is_empty() {
        String::from("?")
    } else {
        digits
    }
}

pub fn load_game_data_list(root: &Path) -> Result<GameDataList, String> {
    let rel = find_game_data_list(root)
        .ok_or_else(|| format!("No GameDataList found under {}", root.display()))?;
    let rom = RomFs::new(root)?;
    let file = parse_byml(&rom.read(&rel)?).map_err(|err| err.to_string())?;
    let data = file.get("Data").and_then(Byml::as_map).unwrap_or(&[]);
    let mut keys = BTreeSet::new();
    let mut enum_names = BTreeMap::new();
    for (_, list) in data {
        for entry in list.as_array().unwrap_or(&[]) {
            let Some(hash) = hash_key(entry.get("Hash")) else {
                continue;
            };
            if let Some(raw) = entry.get("RawValues").and_then(Byml::as_array) {
                for name in raw {
                    if let Some(name) = name.as_str() {
                        enum_names.insert(murmur3_str(name), name.to_string());
                    }
                }
            }
            keys.insert(hash);
        }
    }
    Ok(GameDataList {
        revision: revision_of(&rel),
        keys,
        enum_names,
    })
}
