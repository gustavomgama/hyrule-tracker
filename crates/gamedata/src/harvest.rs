use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::gamedatalist::load_game_data_list;
use crate::murmur3::murmur3_str;
use crate::names::{save_names, NameTable};
use crate::romfs::{harvest_strings, parse_sarc, RomFs};

const SKIP_SUFFIXES: [&str; 14] = [
    ".bwav",
    ".bntx.zs",
    ".extm",
    ".hght",
    ".mate",
    ".bcul.zs",
    ".bfres.zs",
    ".bphsh.zs",
    ".bphsc.zs",
    ".bphnm.zs",
    ".bkprb.zs",
    ".bars.zs",
    ".bkres.zs",
    ".bpvsts.zs",
];

const ACTOR_PREFIXES: [&str; 15] = [
    "Item", "Armor", "Weapon", "Npc", "Enemy", "Obj", "Dm", "Demo", "Event", "Gimmick", "Animal",
    "Horse", "Player", "Field", "Dungeon",
];

const ACTOR_SUFFIXES: [&str; 8] = [
    "Temple", "Cavern", "Well", "Castle", "Fortress", "Grounds", "Belly", "Tree",
];

fn skip(name: &str) -> bool {
    SKIP_SUFFIXES.iter().any(|suffix| name.ends_with(suffix))
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|err| format!("{}: {err}", dir.display()))?;
        let path = entry.path();
        let is_dir = entry
            .file_type()
            .map_err(|err| format!("{}: {err}", path.display()))?
            .is_dir();
        if is_dir {
            walk(&path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

fn extension_like(s: &str) -> bool {
    let Some(at) = s.rfind('.') else {
        return false;
    };
    let ext = &s[at + 1..];
    if matches!(ext, "zs" | "ainb" | "byml" | "bgyml" | "pack") {
        return true;
    }
    let mut chars = ext.chars();
    matches!(chars.next(), Some('b')) && ext.len() >= 2 && chars.all(|c| c.is_ascii_lowercase())
}

fn variants(s: &str) -> Vec<String> {
    let mut out = vec![s.to_string()];
    if s.contains('/') {
        for part in s.split('/') {
            if !part.is_empty() {
                out.push(part.to_string());
            }
        }
    }
    if let Some(dot) = s.find('.') {
        if dot > 0 && extension_like(s) {
            out.push(s[..dot].to_string());
        }
    }
    out
}

fn actor_like(s: &str) -> bool {
    if let Some((head, rest)) = s.split_once('_') {
        if ACTOR_PREFIXES.contains(&head)
            && (1..=60).contains(&rest.len())
            && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            return true;
        }
    }
    let letters = !s.is_empty()
        && s.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        && s.chars().all(|c| c.is_ascii_alphabetic());
    letters
        && ACTOR_SUFFIXES.iter().any(|suffix| {
            s.strip_suffix(suffix)
                .is_some_and(|head| (3..=31).contains(&head.chars().count()))
        })
}

fn word_like(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_uppercase())
        && (3..=41).contains(&s.chars().count())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn eat(
    rom: &RomFs,
    bytes: &[u8],
    depth: usize,
    strings: &mut BTreeSet<String>,
) -> Result<(), String> {
    if bytes.len() > 4 && bytes.starts_with(b"SARC") && depth < 3 {
        for (name, data) in parse_sarc(bytes)? {
            if skip(&name) {
                continue;
            }
            let decoded = if name.ends_with(".zs") {
                rom.decompress(&data, &name)
            } else {
                Ok(data)
            };
            if let Ok(decoded) = decoded {
                let _ = eat(rom, &decoded, depth + 1, strings);
            }
        }
    } else {
        harvest_strings(bytes, 3, strings);
    }
    Ok(())
}

pub fn build_name_table(
    romfs_root: &Path,
    out_file: &Path,
    log: &mut dyn FnMut(&str),
) -> Result<NameTable, String> {
    let gdl = load_game_data_list(romfs_root)?;
    let want = gdl.want_hashes();
    log(&format!(
        "GameDataList revision {}: {} keys ({} with 32-bit hashes)",
        gdl.revision,
        gdl.keys.len(),
        want.len()
    ));

    let rom = RomFs::new(romfs_root)?;
    let mut strings: BTreeSet<String> = BTreeSet::new();
    let mut files: Vec<PathBuf> = Vec::new();
    walk(romfs_root, &mut files)?;
    let files: Vec<PathBuf> = files
        .into_iter()
        .filter(|path| !skip(&path.to_string_lossy()))
        .collect();
    let total = files.len();
    let mut failed = 0usize;
    for (n, path) in files.iter().enumerate() {
        let rel = path
            .strip_prefix(romfs_root)
            .map(|rel| rel.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| path.to_string_lossy().into_owned());
        match rom.read(&rel) {
            Ok(bytes) => {
                if eat(&rom, &bytes, 0, &mut strings).is_err() {
                    failed += 1;
                }
            }
            Err(_) => failed += 1,
        }
        if (n + 1) % 5000 == 0 {
            log(&format!(
                "  scanned {}/{} files, {} strings",
                n + 1,
                total,
                strings.len()
            ));
        }
    }
    for dir in ["../.hookshot_exefs", "../.triforce_exefs", "../exefs"] {
        let dir = romfs_root.join(dir);
        if !dir.is_dir() {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if let Ok(bytes) = fs::read(entry.path()) {
                harvest_strings(&bytes, 3, &mut strings);
            }
        }
    }
    log(&format!(
        "{} distinct strings ({} files unreadable)",
        strings.len(),
        failed
    ));

    let mut table = NameTable {
        keys: Default::default(),
        enums: gdl.enum_names.clone(),
    };
    for s in &strings {
        for variant in variants(s) {
            let hash = murmur3_str(&variant);
            if want.contains(&hash) && !table.keys.contains_key(&hash) {
                table.keys.insert(hash, variant);
            }
        }
    }

    let mut heads: BTreeSet<String> = BTreeSet::new();
    let mut tails: BTreeSet<String> = BTreeSet::new();
    let mut mids: BTreeSet<String> = BTreeSet::new();
    for name in table.keys.values() {
        let parts: Vec<&str> = name.split('.').collect();
        if parts.len() < 2 {
            continue;
        }
        heads.insert(parts[0].to_string());
        if parts.len() >= 3 {
            tails.insert(parts[parts.len() - 1].to_string());
        }
        for part in parts {
            mids.insert(part.to_string());
        }
    }
    for s in &strings {
        if actor_like(s) {
            mids.insert(s.clone());
        }
    }
    let mut composed = 0usize;
    let tail_list: Vec<String> = tails.iter().cloned().collect();
    for head in &heads {
        for mid in &mids {
            let mut candidates: Vec<String> = vec![format!("{head}.{mid}")];
            for tail in &tail_list {
                candidates.push(format!("{head}.{mid}.{tail}"));
            }
            candidates.push(format!("{mid}.{head}"));
            for candidate in candidates {
                let hash = murmur3_str(&candidate);
                if want.contains(&hash) && !table.keys.contains_key(&hash) {
                    table.keys.insert(hash, candidate);
                    composed += 1;
                }
            }
        }
    }

    let mut suffixes: BTreeSet<String> = BTreeSet::new();
    for name in table.keys.values() {
        let parts: Vec<&str> = name.split('.').collect();
        if parts.len() == 2 {
            suffixes.insert(parts[1].to_string());
        }
    }
    if std::env::var_os("OOT_NAMES_DEEP").is_some() {
        for word in strings.iter().filter(|s| word_like(s)) {
            for suffix in &suffixes {
                let candidate = format!("{word}.{suffix}");
                let hash = murmur3_str(&candidate);
                if want.contains(&hash) && !table.keys.contains_key(&hash) {
                    table.keys.insert(hash, candidate);
                    composed += 1;
                }
            }
        }
    }
    log(&format!("Compound names: +{composed}"));

    save_names(out_file, &table, &gdl.revision)?;
    log(&format!(
        "Matched {} of {} key names. Wrote {}",
        table.keys.len(),
        want.len(),
        out_file.display()
    ));
    Ok(table)
}
