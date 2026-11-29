use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use htcore::LearnedGroup;
use model::state::{IdentifyRequest, OverlayMode, ShowParts, UiPrefs};
use model::totk::TotkHistoryEntry;
use serde::{Deserialize, Serialize};
use serde_json::{json, to_value, Value};

use crate::validate::{clean_bounds, parse_overlay_patch, sanitize_ui_prefs, Rect};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HotkeySettings {
    pub toggle_overlay: String,
    pub lock_overlay: String,
}

impl Default for HotkeySettings {
    fn default() -> Self {
        Self {
            toggle_overlay: "Control+Shift+O".to_string(),
            lock_overlay: "Control+Shift+L".to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OverlaySettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounds: Option<Rect>,
    pub opacity: f64,
    pub locked: bool,
    pub mode: OverlayMode,
}

impl Default for OverlaySettings {
    fn default() -> Self {
        Self {
            bounds: None,
            opacity: 0.85,
            locked: true,
            mode: OverlayMode::Counters,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LiveSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hints: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LanSettings {
    pub enabled: bool,
    pub port: f64,
}

impl Default for LanSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            port: 5184.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct IslandSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pinned_slot: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manual: Option<BTreeMap<String, Vec<String>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub history: Option<BTreeMap<String, Vec<TotkHistoryEntry>>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save_dir: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manual_save_dir: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pinned_slot: Option<String>,
    pub manual: BTreeMap<String, BTreeMap<String, bool>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gossip_noted: Option<BTreeMap<String, bool>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gossip_dismissed: Option<BTreeMap<String, Vec<String>>>,
    pub easter_eggs: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub totk: Option<IslandSettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub botw: Option<IslandSettings>,
    pub ui: UiPrefs,
    pub dev_panel: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_bounds: Option<Rect>,
    pub overlay: OverlaySettings,
    pub hotkeys: HotkeySettings,
    pub learned: Vec<LearnedGroup>,
    pub pending_identify: Vec<IdentifyRequest>,
    pub live: LiveSettings,
    pub change_log: bool,
    pub visited: BTreeMap<String, Vec<String>>,
    pub lan: LanSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            save_dir: None,
            manual_save_dir: None,
            profile: None,
            locale: None,
            pinned_slot: None,
            manual: BTreeMap::new(),
            gossip_noted: None,
            gossip_dismissed: None,
            easter_eggs: Vec::new(),
            totk: None,
            botw: None,
            ui: UiPrefs {
                hide_collected: false,
                hidden_categories: Vec::new(),
                collapsed: Vec::new(),
                show_parts: ShowParts { b: true, c: false },
            },
            dev_panel: false,
            main_bounds: None,
            overlay: OverlaySettings::default(),
            hotkeys: HotkeySettings::default(),
            learned: Vec::new(),
            pending_identify: Vec::new(),
            live: LiveSettings::default(),
            change_log: true,
            visited: BTreeMap::new(),
            lan: LanSettings::default(),
        }
    }
}

pub struct SettingsStore {
    pub file: PathBuf,
    pub data: Settings,
}

impl SettingsStore {
    pub fn load(file: impl Into<PathBuf>) -> Self {
        let file = file.into();
        let mut data = fs::read_to_string(&file)
            .ok()
            .and_then(|text| parse(&text, &file))
            .unwrap_or_default();
        let migrated = migrate_ids(&mut data);
        let store = Self { file, data };
        if migrated {
            let _ = store.save();
        }
        store
    }

    pub fn save(&self) -> io::Result<()> {
        let text = to_value(&self.data)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        write_atomic(&self.file, serde_json::to_string_pretty(&text)?.as_bytes())
    }

    pub fn update(&mut self, change: impl FnOnce(&mut Settings)) -> io::Result<()> {
        change(&mut self.data);
        self.save()
    }
}

fn parse(text: &str, file: &Path) -> Option<Settings> {
    let raw: Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(_) => {
            set_aside(file);
            return Some(Settings::default());
        }
    };
    let patched = patch_legacy(raw);
    Some(serde_json::from_value(patched).unwrap_or_default())
}

fn set_aside(file: &Path) {
    let backup = PathBuf::from(format!("{}.corrupt", file.display()));
    if !backup.exists() {
        let _ = fs::copy(file, backup);
    }
}

fn patch_legacy(raw: Value) -> Value {
    let mut raw = raw;
    let Some(fields) = raw.as_object_mut() else {
        return to_value(Settings::default()).unwrap_or(Value::Null);
    };
    let eggs = read_easter_egg_marks(fields.get("easterEggs"));
    fields.insert("easterEggs".to_string(), json!(eggs));
    let defaults = Settings::default();
    let ui = sanitize_ui_prefs(fields.get("ui").unwrap_or(&Value::Null), &defaults.ui)
        .unwrap_or(defaults.ui);
    fields.insert("ui".to_string(), to_value(ui).unwrap_or(Value::Null));
    if let Some(overlay) = fields.get_mut("overlay").and_then(Value::as_object_mut) {
        let patch = parse_overlay_patch(&Value::Object(overlay.clone()));
        match patch.mode {
            Some(mode) => {
                overlay.insert("mode".to_string(), to_value(mode).unwrap_or(Value::Null));
            }
            None => {
                overlay.remove("mode");
            }
        }
        if clean_bounds(overlay.get("bounds").unwrap_or(&Value::Null)).is_none() {
            overlay.remove("bounds");
        }
    }
    if clean_bounds(fields.get("mainBounds").unwrap_or(&Value::Null)).is_none() {
        fields.remove("mainBounds");
    }
    raw
}

fn read_easter_egg_marks(saved: Option<&Value>) -> Vec<String> {
    let mut marks: Vec<String> = Vec::new();
    let mut note = |id: &str| {
        if !marks.iter().any(|seen| seen == id) {
            marks.push(id.to_string());
        }
    };
    match saved {
        Some(Value::Array(items)) => {
            for item in items {
                if let Some(id) = item.as_str() {
                    note(id);
                }
            }
        }
        Some(Value::Object(per_save)) => {
            for entry in per_save.values() {
                let Some(found) = entry.as_object() else {
                    continue;
                };
                for (id, marked) in found {
                    if marked.as_bool() == Some(true) {
                        note(id);
                    }
                }
            }
        }
        _ => {}
    }
    marks
}

const MIGRATED_PREFIXES: [&str; 2] = ["gold_skulltulas.", "heart_pieces."];

fn migrated_id(id: &str) -> Option<String> {
    let prefix = MIGRATED_PREFIXES
        .iter()
        .find(|prefix| id.starts_with(**prefix))?;
    let rest = &id[prefix.len()..];
    let number = rest.get(..3)?;
    if !number.bytes().all(|byte| byte.is_ascii_digit()) || rest.get(3..4)? != "_" {
        return None;
    }
    if rest.len() <= 4 {
        return None;
    }
    Some(format!("{prefix}{number}"))
}

pub fn migrate_ids(settings: &mut Settings) -> bool {
    let mut changed = false;
    for ticks in settings.manual.values_mut() {
        let old = std::mem::take(ticks);
        for (id, value) in old {
            match migrated_id(&id) {
                Some(next) => {
                    ticks.insert(next, value);
                    changed = true;
                }
                None => {
                    ticks.insert(id, value);
                }
            }
        }
    }
    for group in &mut settings.learned {
        for id in &mut group.items {
            if let Some(next) = migrated_id(id) {
                *id = next;
                changed = true;
            }
        }
    }
    for request in &mut settings.pending_identify {
        for candidate in &mut request.candidates {
            if let Some(next) = migrated_id(&candidate.id) {
                candidate.id = next;
                changed = true;
            }
        }
    }
    changed
}

fn write_atomic(file: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = file.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let temporary = PathBuf::from(format!("{}.tmp", file.display()));
    fs::write(&temporary, bytes)?;
    fs::rename(temporary, file)
}
