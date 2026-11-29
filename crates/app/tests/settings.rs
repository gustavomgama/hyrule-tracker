mod common;

use std::collections::BTreeMap;
use std::fs;

use app::settings::{IslandSettings, SettingsStore};
use app::validate::Rect;
use common::TempDir;
use htcore::LearnedGroup;
use model::state::{IdentifyCandidate, IdentifyRequest, OverlayMode};

fn write(dir: &TempDir, text: &str) -> std::path::PathBuf {
    let file = dir.path().join("settings.json");
    fs::write(&file, text).expect("write settings");
    file
}

#[test]
fn defaults_when_the_file_is_missing() {
    let dir = TempDir::new("settings-defaults");
    let store = SettingsStore::load(dir.path().join("settings.json"));
    let data = &store.data;
    assert_eq!(data.pinned_slot, None);
    assert_eq!(data.locale, None);
    assert!(data.manual.is_empty());
    assert!(data.easter_eggs.is_empty());
    assert!(!data.ui.hide_collected);
    assert!(data.ui.show_parts.b);
    assert!(!data.ui.show_parts.c);
    assert_eq!(data.overlay.opacity, 0.85);
    assert!(data.overlay.locked);
    assert_eq!(data.overlay.mode, OverlayMode::Counters);
    assert_eq!(data.hotkeys.toggle_overlay, "Control+Shift+O");
    assert_eq!(data.hotkeys.lock_overlay, "Control+Shift+L");
    assert!(data.change_log);
    assert!(data.lan.enabled);
    assert_eq!(data.lan.port, 5184.0);
    assert!(!data.dev_panel);
}

#[test]
fn a_partial_file_keeps_the_other_defaults() {
    let dir = TempDir::new("settings-partial");
    let file = write(
        &dir,
        r#"{"ui":{"hideCollected":true},"overlay":{"opacity":0.5},"lan":{"enabled":false},"changeLog":false}"#,
    );
    let store = SettingsStore::load(file);
    assert!(store.data.ui.hide_collected);
    assert!(store.data.ui.hidden_categories.is_empty());
    assert!(store.data.ui.show_parts.b);
    assert_eq!(store.data.overlay.opacity, 0.5);
    assert!(store.data.overlay.locked);
    assert_eq!(store.data.overlay.mode, OverlayMode::Counters);
    assert_eq!(store.data.lan.port, 5184.0);
    assert!(!store.data.lan.enabled);
    assert!(!store.data.change_log);
}

#[test]
fn saves_and_reloads_the_same_values() {
    let dir = TempDir::new("settings-roundtrip");
    let file = dir.path().join("nested").join("settings.json");
    let mut store = SettingsStore::load(&file);
    store
        .update(|data| {
            data.save_dir = Some("C:\\saves".to_string());
            data.pinned_slot = Some("slot_02".to_string());
            data.locale = Some("pt-BR".to_string());
            data.overlay.bounds = Some(Rect {
                x: 10.0,
                y: 20.0,
                width: 360.0,
                height: 420.0,
            });
            data.overlay.mode = OverlayMode::Map;
            data.manual
                .entry("user|@recent".to_string())
                .or_default()
                .insert("songs.001".to_string(), true);
            data.totk = Some(IslandSettings {
                folder: Some("islands".to_string()),
                ..IslandSettings::default()
            });
        })
        .expect("save");

    let reloaded = SettingsStore::load(&file).data;
    assert_eq!(reloaded, store.data);
    assert!(!fs::read_to_string(&file).expect("read").is_empty());
}

#[test]
fn writes_camel_case_keys() {
    let dir = TempDir::new("settings-keys");
    let file = dir.path().join("settings.json");
    let mut store = SettingsStore::load(&file);
    store
        .update(|data| {
            data.save_dir = Some("C:\\saves".to_string());
            data.pinned_slot = Some("slot_00".to_string());
        })
        .expect("save");
    let text = fs::read_to_string(&file).expect("read");
    for key in [
        "saveDir",
        "pinnedSlot",
        "easterEggs",
        "hotkeys",
        "toggleOverlay",
        "changeLog",
        "devPanel",
        "pendingIdentify",
    ] {
        assert!(text.contains(key), "missing {key} in {text}");
    }
    assert!(!text.contains("save_dir"));
}

#[test]
fn drops_an_unknown_overlay_mode_and_bad_bounds() {
    let dir = TempDir::new("settings-bad-values");
    let file = write(
        &dir,
        r#"{"overlay":{"mode":"evil","bounds":{"x":0,"y":0,"width":10,"height":10},"opacity":7},"mainBounds":{"x":"a"}}"#,
    );
    let store = SettingsStore::load(file);
    assert_eq!(store.data.overlay.mode, OverlayMode::Counters);
    assert_eq!(store.data.overlay.bounds, None);
    assert_eq!(store.data.overlay.opacity, 7.0);
    assert_eq!(store.data.main_bounds, None);
}

#[test]
fn collapses_legacy_easter_egg_marks_to_a_deduped_list() {
    let dir = TempDir::new("settings-eggs-object");
    let file = write(
        &dir,
        r#"{"easterEggs":{"standalone":{"alpha":true,"beta":false},"user|@recent":{"alpha":true,"gamma":true}}}"#,
    );
    let store = SettingsStore::load(file);
    assert_eq!(store.data.easter_eggs, vec!["alpha", "gamma"]);

    let dir = TempDir::new("settings-eggs-list");
    let file = write(&dir, r#"{"easterEggs":["alpha","alpha","beta",3]}"#);
    let store = SettingsStore::load(file);
    assert_eq!(store.data.easter_eggs, vec!["alpha", "beta"]);
}

#[test]
fn migrates_old_item_ids_and_rewrites_the_file() {
    let dir = TempDir::new("settings-migrate");
    let file = write(
        &dir,
        r#"{"manual":{"user|@recent":{"gold_skulltulas.055_Token":true,"songs.001":true}},
            "learned":[{"flags":[],"items":["heart_pieces.012_Quarter","songs.002"]}],
            "pendingIdentify":[{"id":"req","categoryLabel":"Songs","area":"Hyrule Field","flags":[],"pick":0,
              "candidates":[{"id":"gold_skulltulas.003_Adult","number":3,"name":"Token"}]}]}"#,
    );
    let store = SettingsStore::load(file.clone());
    let ticks = store.data.manual.get("user|@recent").expect("slot");
    assert!(ticks.contains_key("gold_skulltulas.055"));
    assert!(ticks.contains_key("songs.001"));
    assert_eq!(ticks.len(), 2);
    assert_eq!(
        store.data.learned[0].items,
        vec!["heart_pieces.012", "songs.002"]
    );
    assert_eq!(
        store.data.pending_identify[0].candidates[0].id,
        "gold_skulltulas.003"
    );

    let text = fs::read_to_string(&file).expect("read");
    assert!(text.contains("gold_skulltulas.055"));
    assert!(!text.contains("gold_skulltulas.055_Token"));
    assert!(text.contains("heart_pieces.012"));

    let again = SettingsStore::load(&file);
    assert_eq!(again.data, store.data);
}

#[test]
fn leaves_ids_that_do_not_match_alone() {
    let _dir = TempDir::new("settings-migrate-noop");
    let request = IdentifyRequest {
        id: "req".to_string(),
        category_label: "Songs".to_string(),
        area: "Hyrule Field".to_string(),
        flags: Vec::new(),
        pick: 0.0,
        candidates: vec![IdentifyCandidate {
            id: "gold_skulltulas.05".to_string(),
            number: 5.0,
            name: "Token".to_string(),
        }],
        others: None,
        at: None,
    };
    let mut data = app::settings::Settings::default();
    data.learned.push(LearnedGroup {
        flags: Vec::new(),
        items: vec![
            "gold_skulltulas.05".to_string(),
            "gold_skulltulas.x55_Token".to_string(),
        ],
        at: None,
        area: None,
    });
    data.pending_identify.push(request);
    assert!(!app::settings::migrate_ids(&mut data));
    assert_eq!(data.learned[0].items[0], "gold_skulltulas.05");
    assert_eq!(data.learned[0].items[1], "gold_skulltulas.x55_Token");
    assert_eq!(
        data.pending_identify[0].candidates[0].id,
        "gold_skulltulas.05"
    );
}

#[test]
fn keeps_an_unreadable_file_as_corrupt() {
    let dir = TempDir::new("settings-corrupt");
    let file = write(&dir, "{not json");
    let store = SettingsStore::load(file.clone());
    assert_eq!(store.data, app::settings::Settings::default());
    let backup = dir.path().join("settings.json.corrupt");
    assert_eq!(fs::read_to_string(backup).expect("backup"), "{not json");
}

#[test]
fn writes_ticks_per_slot() {
    let dir = TempDir::new("settings-ticks");
    let file = dir.path().join("settings.json");
    let mut store = SettingsStore::load(&file);
    let mut manual: BTreeMap<String, BTreeMap<String, bool>> = BTreeMap::new();
    manual
        .entry("a|@recent".to_string())
        .or_default()
        .insert("songs.001".to_string(), true);
    let manual_clone = manual.clone();
    store
        .update(|data| data.manual = manual_clone)
        .expect("save");
    let reloaded = SettingsStore::load(&file);
    assert_eq!(reloaded.data.manual, manual);
}
