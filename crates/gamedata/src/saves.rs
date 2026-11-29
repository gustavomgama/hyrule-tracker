use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use model::tracker::SaveFolderChoice;

use crate::parser::{parse_game_data, GameDataFile, MAGIC};

pub const OOT_TITLE_ID: &str = "0400486024DEC000";
pub const EMULATOR_EXES: [&str; 2] = ["fritchii.exe", "lichii.exe"];
pub const NATIVE_EXES: [&str; 9] = [
    "Triforce.exe",
    "hookshot.exe",
    "HeyListen.exe",
    "Longshot.exe",
    "nx2navi.exe",
    "relink-game.exe",
    "ocarina-reborn-game.exe",
    "ocarina-reborn.exe",
    "OcarinaReborn.exe",
];
pub const NX2SARIA_EXES: [&str; 2] = ["ocarina.exe", "nx2saria.exe"];
pub const REKARINA_EXE: &str = "Rekarina.exe";

const EMULATOR_DIRS: [&str; 6] = [
    "fritchii",
    "lichii",
    "eden",
    "orchid",
    "eglantine",
    "pokedinner",
];
const NATIVE_NAMES: [&str; 10] = [
    "Hookshot",
    "HeyListen",
    "Longshot",
    "Triforce",
    "NX2navi",
    "NX2Saria",
    "Rekarina",
    "Ocarina Reborn",
    "OcarinaReborn",
    "ReLink",
];
const INSTALLATIONS: [(&str, &str); 19] = [
    ("fritchii", "Fritchii"),
    ("lichii", "Lichii"),
    ("eden", "Eden"),
    ("orchid", "Orchid"),
    ("eglantine", "Eglantine"),
    ("pokedinner", "PokeDinner"),
    ("triforce", "Triforce"),
    ("longshot", "Longshot"),
    ("hookshot", "Hookshot"),
    ("heylisten", "HeyListen"),
    ("nx2navi", "NX2navi"),
    ("nx2saria", "NX2Saria"),
    ("rekarina", "Rekarina"),
    ("ocarina reborn", "Ocarina Reborn"),
    ("ocarina-reborn", "Ocarina Reborn"),
    ("ocarinareborn", "Ocarina Reborn"),
    ("ocarina-reborn-game", "Ocarina Reborn"),
    ("relink", "ReLink"),
    ("relink-game", "ReLink"),
];
const DRIVE_LETTERS: [&str; 24] = [
    "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U",
    "V", "W", "X", "Y", "Z",
];
const SCAN_LIMIT: usize = 2500;
const PROFILE_DAT_SIZE: usize = 0x650;
const USER_RAW_SIZE: usize = 0xc8;
const MAX_USERS: usize = 8;
const TIME_FIELDS: [u32; 6] = [
    0x9811_a3f7,
    0xdfd8_40d3,
    0xbd46_f485,
    0x23f3_d75e,
    0x2785_3bf7,
    0x5ee5_0bed,
];

#[derive(Clone, Debug, PartialEq)]
pub struct Roots {
    pub home: PathBuf,
    pub roaming: PathBuf,
    pub local: PathBuf,
    pub volumes: Vec<PathBuf>,
}

impl Roots {
    pub fn from_env() -> Roots {
        let home = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .unwrap_or_default();
        let roaming = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData").join("Roaming"));
        let local = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData").join("Local"));
        Roots {
            home,
            roaming,
            local,
            volumes: volume_roots(),
        }
    }

    pub fn storage(&self) -> Vec<PathBuf> {
        vec![
            self.roaming.clone(),
            self.local.clone(),
            self.local.join("Programs"),
            self.home.join("Games"),
        ]
    }
}

fn volume_roots() -> Vec<PathBuf> {
    if !cfg!(windows) {
        return Vec::new();
    }
    DRIVE_LETTERS
        .iter()
        .map(|letter| PathBuf::from(format!("{letter}:\\")))
        .filter(|root| root.exists())
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct SaveTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl SaveTime {
    pub fn epoch_ms(&self) -> i64 {
        let days = days_from_civil(self.year, self.month, self.day);
        let secs = days * 86_400
            + i64::from(self.hour) * 3_600
            + i64::from(self.minute) * 60
            + i64::from(self.second);
        secs * 1_000
    }
}

impl fmt::Display for SaveTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = i64::from(y - era * 400);
    let m = i64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    i64::from(era) * 146_097 + doe - 719_468
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        _ => 0,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SlotInfo {
    pub name: String,
    pub dir: PathBuf,
    pub progress: PathBuf,
    pub caption: PathBuf,
    pub mtime_ms: f64,
    pub save_time: Option<SaveTime>,
}

impl SlotInfo {
    pub fn saved_at_ms(&self) -> Option<f64> {
        self.save_time.as_ref().map(|time| time.epoch_ms() as f64)
    }

    pub fn last_saved_ms(&self) -> f64 {
        self.saved_at_ms().unwrap_or(self.mtime_ms)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProfileInfo {
    pub id: String,
    pub dir: PathBuf,
    pub last_saved_ms: f64,
    pub name: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SaveError {
    Missing,
    Incomplete(String),
    Parse(String),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::Missing => f.write_str("save file is missing"),
            SaveError::Incomplete(message) => f.write_str(message),
            SaveError::Parse(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for SaveError {}

#[derive(Clone, Debug)]
pub struct StableSave {
    pub data: GameDataFile,
    pub mtime_ms: f64,
}

fn basename(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn lossy(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn readdir(dir: &Path) -> Vec<String> {
    match fs::read_dir(dir) {
        Ok(entries) => entries
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect(),
        Err(_) => Vec::new(),
    }
}

#[derive(Clone, Debug)]
struct DirEntry {
    name: String,
    is_file: bool,
    is_dir: bool,
}

fn readdir_entries(dir: &Path) -> Option<Vec<DirEntry>> {
    let entries = fs::read_dir(dir).ok()?;
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let file_type = entry.file_type().ok()?;
        out.push(DirEntry {
            name: entry.file_name().to_string_lossy().into_owned(),
            is_file: file_type.is_file(),
            is_dir: file_type.is_dir(),
        });
    }
    Some(out)
}

fn is_hex32(name: &str) -> bool {
    name.len() == 32 && name.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn is_slot_name(name: &str) -> bool {
    name.strip_prefix("slot_")
        .map(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
        == Some(true)
}

fn is_slot_name_any_case(name: &str) -> bool {
    name.len() > 5
        && name[..5].eq_ignore_ascii_case("slot_")
        && name[5..].bytes().all(|b| b.is_ascii_digit())
}

fn dedupe(items: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    items
        .into_iter()
        .filter(|item| seen.insert(item.clone()))
        .collect()
}

fn mtime_ms(path: &Path) -> Option<f64> {
    let modified = fs::metadata(path).ok()?.modified().ok()?;
    let since = modified.duration_since(UNIX_EPOCH).ok()?;
    Some(since.as_secs_f64() * 1000.0)
}

pub fn program_name(file: &str) -> String {
    let lower = file.to_lowercase();
    for suffix in [".exe", ".appimage", ".x86_64"] {
        if let Some(stem) = lower.strip_suffix(suffix) {
            return stem.to_string();
        }
    }
    lower
}

fn game_files() -> Vec<String> {
    let mut files: Vec<String> = NATIVE_EXES
        .iter()
        .chain(EMULATOR_EXES.iter())
        .chain(NX2SARIA_EXES.iter())
        .map(|name| program_name(name))
        .collect();
    files.push(program_name("ReLink.exe"));
    files.push(program_name(REKARINA_EXE));
    files
}

pub fn is_game_file(file: &str) -> bool {
    let name = program_name(file);
    game_files().contains(&name)
}

fn game_names(name: &str) -> bool {
    let lower = name.to_lowercase();
    [
        "zelda",
        "ocarina",
        "hookshot",
        "heylisten",
        "longshot",
        "triforce",
        "nx2navi",
        "nx2saria",
        "rekarina",
        "relink",
        "fritchii",
        "lichii",
        "eden",
        "orchid",
        "eglantine",
        "pokedinner",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

fn search_group(name: &str) -> bool {
    let lower = name.to_lowercase();
    matches!(
        lower.as_str(),
        "app"
            | "apps"
            | "program"
            | "programs"
            | "game"
            | "games"
            | "jogos"
            | "emulator"
            | "emulators"
            | "emuladores"
            | "downloads"
            | "desktop"
            | "documents"
            | "gamesbuild"
            | "gamesbuilds"
            | "build"
            | "builds"
            | "port"
            | "ports"
            | "steamapps"
            | "common"
            | "quiverlauncher"
    )
}

fn installation(folder: &str) -> Option<String> {
    INSTALLATIONS
        .iter()
        .find(|(name, _)| *name == folder)
        .map(|(_, label)| (*label).to_string())
}

fn strip_version(folder: &str) -> &str {
    let bytes = folder.as_bytes();
    for index in 0..bytes.len() {
        if !matches!(bytes[index], b'-' | b'_' | b'.' | b' ') {
            continue;
        }
        let next_is_digit = bytes
            .get(index + 1)
            .is_some_and(|byte| byte.is_ascii_digit());
        let next_is_version = bytes.get(index + 1) == Some(&b'v')
            && bytes
                .get(index + 2)
                .is_some_and(|byte| byte.is_ascii_digit());
        if next_is_digit || next_is_version {
            return &folder[..index];
        }
    }
    folder
}

fn is_hex_len(name: &str, min: usize, max: usize) -> bool {
    name.len() >= min && name.len() <= max && name.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn is_skippable_folder(folder: &str) -> bool {
    matches!(folder, "save" | "user" | "nand") || is_hex_len(folder, 16, 32)
}

pub fn installation_label(save_dir: &Path) -> Option<String> {
    let mut dirs = Vec::new();
    let mut dir = save_dir.to_path_buf();
    loop {
        match dir.parent() {
            Some(parent) if parent != dir && dirs.len() < 9 => {
                dirs.push(dir.clone());
                dir = parent.to_path_buf();
            }
            _ => break,
        }
    }
    for dir in dirs {
        let folder = basename(&dir).to_lowercase();
        let brand = strip_version(&folder);
        if let Some(label) = installation(&folder) {
            return Some(label);
        }
        if let Some(label) = installation(brand) {
            return Some(label);
        }
        if is_skippable_folder(&folder) {
            continue;
        }
        let game = readdir(&dir).into_iter().find(|file| {
            is_game_file(file)
                && fs::metadata(dir.join(file))
                    .map(|meta| meta.is_file())
                    .unwrap_or(false)
        });
        if let Some(game) = game {
            let name = program_name(&game);
            if NX2SARIA_EXES.iter().any(|exe| program_name(exe) == name) {
                return Some("NX2Saria".to_string());
            }
            return installation(&name);
        }
    }
    None
}

pub fn is_user_folder(dir: &Path) -> bool {
    readdir(dir)
        .into_iter()
        .any(|name| is_slot_name(&name) && dir.join(&name).join("progress.sav").exists())
}

pub fn resolve_user_folders(start: &Path) -> Vec<PathBuf> {
    if !start.exists() {
        return Vec::new();
    }
    if is_user_folder(start) {
        return vec![start.to_path_buf()];
    }
    if let Some(parent) = start.parent() {
        if is_slot_name_any_case(&basename(start)) && is_user_folder(parent) {
            return vec![parent.to_path_buf()];
        }
    }
    let tries = [
        start.to_path_buf(),
        start.join("save"),
        start.join("user").join("save"),
        start.join("profile").join("save"),
        start.join("game").join("profile").join("save"),
    ];
    let mut out = Vec::new();
    for (index, dir) in tries.iter().enumerate() {
        if index > 0 && is_user_folder(dir) {
            out.push(dir.clone());
        }
        for name in readdir(dir) {
            if is_hex32(&name) {
                let candidate = dir.join(&name);
                if is_user_folder(&candidate) {
                    out.push(candidate);
                }
            }
        }
    }
    out.extend(emulator_user_folders(start));
    dedupe(out)
}

fn emulator_user_folders(start: &Path) -> Vec<PathBuf> {
    let save_dirs = [
        start.to_path_buf(),
        start.join("save"),
        start.join("nand").join("user").join("save"),
        start.join("user").join("nand").join("user").join("save"),
    ];
    let mut account_dirs: Vec<PathBuf> = save_dirs.to_vec();
    account_dirs.extend(save_dirs.iter().map(|dir| dir.join("0000000000000000")));
    let mut out = Vec::new();
    for account_dir in account_dirs {
        let accounts: Vec<PathBuf> = if is_hex32(&basename(&account_dir)) {
            vec![account_dir.clone()]
        } else {
            readdir(&account_dir)
                .into_iter()
                .filter(|name| is_hex32(name))
                .map(|name| account_dir.join(name))
                .collect()
        };
        for account in accounts {
            let title = readdir(&account)
                .into_iter()
                .find(|name| name.to_uppercase() == OOT_TITLE_ID);
            if let Some(title) = title {
                let candidate = account.join(title);
                if is_user_folder(&candidate) {
                    out.push(candidate);
                }
            }
        }
    }
    out
}

pub fn emulator_data_dirs(app_data: Option<&Path>) -> Vec<PathBuf> {
    let base = match app_data {
        Some(base) => base.to_path_buf(),
        None => Roots::from_env().roaming,
    };
    EMULATOR_DIRS.iter().map(|name| base.join(name)).collect()
}

fn config_paths(base: &Path, file: &str, keys: &[&str]) -> Vec<PathBuf> {
    let text = match fs::read(base.join(file)) {
        Ok(bytes) => String::from_utf8_lossy(&bytes)
            .trim_start_matches('\u{feff}')
            .to_string(),
        Err(_) => return Vec::new(),
    };
    let config: serde_json::Value = match serde_json::from_str(&text) {
        Ok(value) => value,
        Err(_) => return Vec::new(),
    };
    let mut values = vec![config.clone()];
    if let Some(builds) = config.get("builds").and_then(|builds| builds.as_array()) {
        values.extend(builds.iter().cloned());
    }
    let mut out = Vec::new();
    for value in values {
        for key in keys {
            if let Some(path) = value.get(*key).and_then(|item| item.as_str()) {
                let path = PathBuf::from(path);
                if path.is_absolute() {
                    out.push(path);
                }
            }
        }
    }
    out
}

fn folders_in(roots: &Roots) -> Vec<PathBuf> {
    let mut out = emulator_data_dirs(Some(&roots.roaming));
    out.extend(emulator_data_dirs(Some(&roots.local)));
    for base in roots.storage() {
        out.extend(NATIVE_NAMES.iter().map(|name| base.join(name)));
    }
    out.extend(config_paths(
        &roots.local,
        "Ocarina Reborn/Config/settings.json",
        &["game_dir"],
    ));
    out.extend(config_paths(
        &roots.local,
        "Ocarina Reborn/Config/build-state.json",
        &["dest"],
    ));
    out.extend(config_paths(
        &roots.local,
        "LongshotLauncher/builds.json",
        &["folder"],
    ));
    out.extend(config_paths(
        &roots.local,
        "LongshotLauncher/settings.json",
        &["buildsFolder"],
    ));
    out.extend(config_paths(&roots.local, "ReLink/install.json", &["Out"]));
    out.extend(config_paths(
        &roots.roaming,
        "Rekarina/launcher.json",
        &["dest"],
    ));
    out
}

pub fn known_game_folders(roots: &Roots) -> Vec<PathBuf> {
    dedupe(folders_in(roots))
}

fn looks_like_game(dir: &Path, entries: &[DirEntry]) -> bool {
    entries
        .iter()
        .any(|entry| entry.is_file && is_game_file(&entry.name))
        || entries
            .iter()
            .any(|entry| entry.is_dir && entry.name.to_lowercase() == "user")
        || (game_names(&basename(dir))
            && entries.iter().any(|entry| {
                entry.is_dir && matches!(entry.name.to_lowercase().as_str(), "save" | "nand")
            }))
}

fn subdirs_to_scan(entries: &[DirEntry], depth: usize, library: bool) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for entry in entries {
        if !entry.is_dir {
            continue;
        }
        let named = game_names(&entry.name);
        let grouping = search_group(&entry.name);
        if named || grouping || (library && depth >= 2 && !entry.name.starts_with('.')) {
            out.push((entry.name.clone(), named || grouping));
        }
    }
    out
}

fn scan_roots(roots: &Roots) -> Vec<PathBuf> {
    let mut out = roots.volumes.clone();
    out.push(roots.home.clone());
    out.extend(roots.storage());
    out.push(roots.home.join("Downloads"));
    out.push(roots.home.join("Desktop"));
    out.push(roots.home.join("Documents"));
    out
}

pub fn candidate_game_folders(roots: &Roots) -> Vec<PathBuf> {
    let mut found = known_game_folders(roots);
    let mut inspected: HashSet<String> = HashSet::new();
    for root in scan_roots(roots) {
        let library = search_group(&basename(&root));
        scan_one(&mut found, &mut inspected, root, 4, library);
    }
    for root in roots
        .volumes
        .iter()
        .filter(|root| !lossy(root).to_lowercase().starts_with("c:"))
    {
        for name in readdir(root)
            .into_iter()
            .filter(|name| !name.starts_with('.') && !name.starts_with('$'))
        {
            scan_one(&mut found, &mut inspected, root.join(name), 1, false);
        }
    }
    found
}

fn scan_one(
    found: &mut Vec<PathBuf>,
    inspected: &mut HashSet<String>,
    dir: PathBuf,
    depth: usize,
    library: bool,
) {
    let key = lossy(&dir).to_lowercase();
    if inspected.contains(&key) || inspected.len() >= SCAN_LIMIT {
        return;
    }
    inspected.insert(key);
    let entries = match readdir_entries(&dir) {
        Some(entries) => entries,
        None => return,
    };
    if looks_like_game(&dir, &entries) && !found.contains(&dir) {
        found.push(dir.clone());
    }
    if depth == 0 {
        return;
    }
    for (name, library) in subdirs_to_scan(&entries, depth, library) {
        scan_one(found, inspected, dir.join(name), depth - 1, library);
    }
}

pub fn resolve_picked_folder(dir: &Path, max_depth: usize) -> Vec<PathBuf> {
    let direct = resolve_user_folders(dir);
    if !direct.is_empty() {
        return direct;
    }
    if !dir.exists() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut level = vec![dir.to_path_buf()];
    let mut visited = 0;
    for _ in 0..max_depth {
        if level.is_empty() || !out.is_empty() {
            break;
        }
        let mut next = Vec::new();
        for parent in &level {
            let entries = match readdir_entries(parent) {
                Some(entries) => entries,
                None => continue,
            };
            for entry in entries {
                if !entry.is_dir
                    || entry.name.starts_with('.')
                    || entry.name.starts_with('$')
                    || is_slot_name_any_case(&entry.name)
                {
                    continue;
                }
                visited += 1;
                if visited > 200 {
                    return dedupe(out);
                }
                let candidate = parent.join(&entry.name);
                let found = resolve_user_folders(&candidate);
                if found.is_empty() {
                    next.push(candidate);
                } else {
                    out.extend(found);
                }
            }
        }
        level = next;
    }
    dedupe(out)
}

pub fn user_folder_for_exe(exe: &Path, app_data: Option<&Path>) -> Option<PathBuf> {
    let mut dir = exe.parent()?.to_path_buf();
    if basename(&dir).eq_ignore_ascii_case("bin") {
        dir = dir.parent()?.to_path_buf();
    }
    let exe_text = lossy(exe).to_lowercase();
    let image = program_name(&basename(exe));
    let priority = if exe_text.contains("fritchii") {
        Some("fritchii")
    } else if exe_text.contains("lichii") {
        Some("lichii")
    } else {
        None
    };
    let emulator_roots = emulator_data_dirs(app_data);
    if let Some(portable) = latest_user_folder(resolve_user_folders(&dir)) {
        return Some(portable);
    }
    if EMULATOR_EXES.iter().any(|exe| program_name(exe) == image) {
        let preferred = emulator_roots
            .iter()
            .find(|root| Some(basename(root).as_str()) == priority);
        if let Some(found) =
            preferred.and_then(|root| latest_user_folder(resolve_user_folders(root)))
        {
            return Some(found);
        }
        return latest_user_folder(
            emulator_roots
                .iter()
                .flat_map(|root| resolve_user_folders(root))
                .collect(),
        );
    }
    let roaming = match app_data {
        Some(path) => path.to_path_buf(),
        None => Roots::from_env().roaming,
    };
    let brand = if exe_text.contains("longshot") {
        Some("Longshot")
    } else if exe_text.contains("ocarina reborn")
        || exe_text.contains("ocarina-reborn")
        || exe_text.contains("ocarinareborn")
    {
        Some("Ocarina Reborn")
    } else if exe_text.contains("heylisten") {
        Some("HeyListen")
    } else if lossy(&dir).to_lowercase().contains("hookshot") {
        Some("Hookshot")
    } else {
        None
    };
    brand.and_then(|brand| latest_user_folder(resolve_user_folders(&roaming.join(brand))))
}

pub fn latest_save_folders_by_program(
    folders: &[PathBuf],
    profile: Option<&str>,
) -> Vec<SaveFolderChoice> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut latest: Vec<(Option<String>, SaveFolderChoice)> = Vec::new();
    for dir in dedupe(
        folders
            .iter()
            .flat_map(|folder| resolve_user_folders(folder))
            .collect(),
    ) {
        let real = match fs::canonicalize(&dir) {
            Ok(real) => lossy(&real),
            Err(_) => continue,
        };
        if !seen.insert(real) {
            continue;
        }
        let slot = match most_recent_slot(&list_slots(&dir)) {
            Some(slot) => slot.clone(),
            None => continue,
        };
        let program = installation_label(&dir);
        let last_saved_ms = slot.last_saved_ms();
        let existing = latest.iter_mut().find(|(key, _)| *key == program);
        match existing {
            Some((_, choice)) if last_saved_ms > choice.last_saved_ms => {
                choice.dir = lossy(&dir);
                choice.last_saved_ms = last_saved_ms;
            }
            Some(_) => {}
            None => latest.push((
                program.clone(),
                SaveFolderChoice {
                    dir: lossy(&dir),
                    program,
                    last_saved_ms,
                    icon: None,
                },
            )),
        }
    }
    let mut chosen: Vec<SaveFolderChoice> = latest
        .into_iter()
        .map(|(_, mut choice)| {
            if let Some(profile) = profile {
                let wanted = profile.to_uppercase();
                if let Some(own) = list_profiles(Path::new(&choice.dir))
                    .into_iter()
                    .find(|info| info.id == wanted)
                {
                    choice.dir = lossy(&own.dir);
                    choice.last_saved_ms = own.last_saved_ms;
                }
            }
            choice
        })
        .collect();
    chosen.sort_by(|a, b| {
        b.last_saved_ms
            .partial_cmp(&a.last_saved_ms)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    chosen
}

fn is_title_folder(dir: &Path) -> bool {
    basename(dir).to_uppercase() == OOT_TITLE_ID
}

pub fn profile_id_of(user_dir: &Path) -> Option<String> {
    let own = if is_title_folder(user_dir) {
        user_dir.parent().map(basename)
    } else {
        Some(basename(user_dir))
    };
    own.filter(|name| is_hex32(name))
        .map(|name| name.to_uppercase())
}

pub fn list_profiles(user_dir: &Path) -> Vec<ProfileInfo> {
    if profile_id_of(user_dir).is_none() {
        return Vec::new();
    }
    let emulator = is_title_folder(user_dir);
    let root = if emulator {
        match user_dir.parent().and_then(Path::parent) {
            Some(root) => root.to_path_buf(),
            None => return Vec::new(),
        }
    } else {
        match user_dir.parent() {
            Some(root) => root.to_path_buf(),
            None => return Vec::new(),
        }
    };
    let names = if emulator {
        emulator_profile_names(&root)
    } else {
        HashMap::new()
    };
    let mut out = Vec::new();
    for name in readdir(&root) {
        if !is_hex32(&name) {
            continue;
        }
        let title = if emulator {
            readdir(&root.join(&name))
                .into_iter()
                .find(|title| title.to_uppercase() == OOT_TITLE_ID)
        } else {
            Some(String::new())
        };
        let Some(title) = title else { continue };
        let dir = root.join(&name).join(&title);
        let slots = list_slots(&dir);
        let Some(slot) = most_recent_slot(&slots) else {
            continue;
        };
        let id = name.to_uppercase();
        out.push(ProfileInfo {
            id: id.clone(),
            dir,
            last_saved_ms: slot.last_saved_ms(),
            name: names.get(&id).cloned(),
        });
    }
    out.sort_by(|a, b| {
        b.last_saved_ms
            .partial_cmp(&a.last_saved_ms)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.id.cmp(&b.id))
    });
    out
}

fn emulator_profile_names(accounts: &Path) -> HashMap<String, String> {
    let mut names = HashMap::new();
    let Some(save) = accounts.parent() else {
        return names;
    };
    let Some(user) = save.parent() else {
        return names;
    };
    if basename(accounts) != "0000000000000000"
        || !basename(save).eq_ignore_ascii_case("save")
        || !basename(user).eq_ignore_ascii_case("user")
    {
        return names;
    }
    let file = user
        .parent()
        .unwrap_or(user)
        .join("system")
        .join("save")
        .join("8000000000000010")
        .join("su")
        .join("avators")
        .join("profiles.dat");
    let Ok(bytes) = fs::read(&file) else {
        return names;
    };
    if bytes.len() != PROFILE_DAT_SIZE {
        return names;
    }
    let folders: HashSet<String> = readdir(accounts)
        .into_iter()
        .filter(|name| is_hex32(name))
        .map(|name| name.to_uppercase())
        .collect();
    for index in 0..MAX_USERS {
        let at = 0x10 + index * USER_RAW_SIZE;
        let hex = |offset: usize| {
            let mut word = [0u8; 8];
            word.copy_from_slice(&bytes[at + offset..at + offset + 8]);
            format!("{:016X}", u64::from_le_bytes(word))
        };
        let id = format!("{}{}", hex(8), hex(0));
        if !folders.contains(&id) || id.bytes().all(|byte| byte == b'0') {
            continue;
        }
        let raw = &bytes[at + 0x28..at + 0x48];
        let end = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
        let name = String::from_utf8_lossy(&raw[..end]).trim().to_string();
        if !name.is_empty() && !name.chars().any(|c| c.is_control() || c == '\u{fffd}') {
            names.insert(id, name);
        }
    }
    names
}

pub fn preferred_user_folder(folders: &[PathBuf], profile: Option<&str>) -> Option<PathBuf> {
    let latest = latest_user_folder(folders.to_vec())?;
    let Some(profile) = profile else {
        return Some(latest);
    };
    let wanted = profile.to_uppercase();
    Some(
        list_profiles(&latest)
            .into_iter()
            .find(|info| info.id == wanted)
            .map(|info| info.dir)
            .unwrap_or(latest),
    )
}

pub fn detect_in_folders(candidates: &[PathBuf], roots: &Roots) -> Option<PathBuf> {
    let mut all = candidates.to_vec();
    all.extend(known_game_folders(roots));
    latest_user_folder(
        dedupe(all)
            .into_iter()
            .flat_map(|folder| resolve_user_folders(&folder))
            .collect(),
    )
}

pub fn latest_user_folder(folders: Vec<PathBuf>) -> Option<PathBuf> {
    let mut timed: Vec<(PathBuf, f64)> = dedupe(folders)
        .into_iter()
        .map(|dir| {
            let time = most_recent_slot(&list_slots(&dir))
                .map(|slot| slot.saved_at_ms().unwrap_or(slot.mtime_ms))
                .unwrap_or(0.0);
            (dir, time)
        })
        .collect();
    timed.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    timed.into_iter().next().map(|(dir, _)| dir)
}

pub fn list_slots(user_dir: &Path) -> Vec<SlotInfo> {
    let mut names: Vec<String> = readdir(user_dir)
        .into_iter()
        .filter(|name| is_slot_name(name))
        .collect();
    names.sort();
    let mut out = Vec::new();
    for name in names {
        let dir = user_dir.join(&name);
        let progress = dir.join("progress.sav");
        let Ok(meta) = fs::metadata(&progress) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let caption = dir.join("caption.sav");
        let mtime_ms = mtime_ms(&progress).unwrap_or(0.0);
        out.push(SlotInfo {
            name,
            dir,
            progress,
            caption: caption.clone(),
            mtime_ms,
            save_time: read_save_time(&caption),
        });
    }
    out
}

pub fn most_recent_slot(slots: &[SlotInfo]) -> Option<&SlotInfo> {
    let mut sorted: Vec<&SlotInfo> = slots.iter().collect();
    sorted.sort_by(|a, b| {
        b.last_saved_ms()
            .partial_cmp(&a.last_saved_ms())
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                b.mtime_ms
                    .partial_cmp(&a.mtime_ms)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| a.name.cmp(&b.name))
    });
    sorted.into_iter().next()
}

pub fn read_save_time(caption: &Path) -> Option<SaveTime> {
    let bytes = fs::read(caption).ok()?;
    if bytes.len() < 0x2a0 {
        return None;
    }
    let table = &bytes[..0x2a0];
    if u32::from_le_bytes(table[0..4].try_into().ok()?) != MAGIC
        || u32::from_le_bytes(table[8..12].try_into().ok()?) != 0x2a0
    {
        return None;
    }
    let mut values: HashMap<u32, u32> = HashMap::new();
    for index in (0x28..0x2a0).step_by(8) {
        let key = u32::from_le_bytes(table[index..index + 4].try_into().ok()?);
        let value = u32::from_le_bytes(table[index + 4..index + 8].try_into().ok()?);
        values.insert(key, value);
    }
    let field = |key: u32| values.get(&key).copied();
    let year = field(TIME_FIELDS[0])? as i32;
    let month = field(TIME_FIELDS[1])?;
    let day = field(TIME_FIELDS[2])?;
    let hour = field(TIME_FIELDS[3])?;
    let minute = field(TIME_FIELDS[4])?;
    let second = field(TIME_FIELDS[5]).unwrap_or(0);
    if !(1980..=2107).contains(&year)
        || !(1..=12).contains(&month)
        || day < 1
        || day > days_in_month(year, month)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    Some(SaveTime {
        year,
        month,
        day,
        hour,
        minute,
        second,
    })
}

pub fn read_save_stable(
    file: &Path,
    attempts: usize,
    delay: Duration,
) -> Result<StableSave, SaveError> {
    let attempts = attempts.max(1);
    let mut last = SaveError::Missing;
    for index in 0..attempts {
        match read_once(file) {
            Ok(save) => return Ok(save),
            Err(SaveError::Missing) => return Err(SaveError::Missing),
            Err(error) => {
                last = error;
                if index + 1 < attempts {
                    std::thread::sleep(delay);
                }
            }
        }
    }
    Err(last)
}

fn read_once(file: &Path) -> Result<StableSave, SaveError> {
    let before = fs::metadata(file).map_err(|error| io_error(error, SaveError::Incomplete))?;
    let bytes = fs::read(file).map_err(|error| io_error(error, SaveError::Incomplete))?;
    let after = fs::metadata(file).map_err(|error| io_error(error, SaveError::Incomplete))?;
    if before.len() != after.len()
        || before.modified().ok() != after.modified().ok()
        || bytes.len() as u64 != after.len()
    {
        return Err(SaveError::Incomplete(
            "File changed while reading".to_string(),
        ));
    }
    if bytes.len() < 0x28 || u32::from_le_bytes(bytes[0..4].try_into().unwrap_or([0; 4])) != MAGIC {
        return Err(SaveError::Incomplete(
            "Bad magic (file may be mid-write)".to_string(),
        ));
    }
    let data = parse_game_data(&bytes).map_err(|error| SaveError::Parse(error.0))?;
    let mtime_ms = after
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map(|since| since.as_secs_f64() * 1000.0)
        .unwrap_or(0.0);
    Ok(StableSave { data, mtime_ms })
}

fn io_error(error: std::io::Error, otherwise: fn(String) -> SaveError) -> SaveError {
    match error.kind() {
        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory => SaveError::Missing,
        _ => otherwise(error.to_string()),
    }
}
