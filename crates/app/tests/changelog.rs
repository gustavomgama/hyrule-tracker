mod common;

use std::fs;

use app::changelog::{ChangeLog, LogEntry};
use app::clock;
use common::TempDir;
use model::tracker::ChangeRow;
use serde_json::Value;

fn row(key: &str) -> ChangeRow {
    ChangeRow {
        key: key.to_string(),
        name: None,
        type_: "Bool".to_string(),
        old: "false".to_string(),
        new: "true".to_string(),
        entries: None,
    }
}

fn lines(path: &std::path::Path) -> Vec<Value> {
    fs::read_to_string(path)
        .expect("read log")
        .lines()
        .map(|line| serde_json::from_str(line).expect("json line"))
        .collect()
}

#[test]
fn appends_a_json_line_per_entry_and_caps_unknown_keys() {
    let dir = TempDir::new("changelog-lines");
    let log = ChangeLog::new(dir.path());
    let at = 1_700_000_000_123;
    log.write(
        &LogEntry::Change {
            source: "live".to_string(),
            slot: None,
            area: Some("LostWood_Child".to_string()),
            known: vec![row("0x1")],
            unknown: (0..400).map(|index| row(&format!("0x{index}"))).collect(),
            unknown_total: 400,
        },
        at,
    )
    .expect("write change");
    log.write(
        &LogEntry::Manual {
            item: "songs.001".to_string(),
            ticked: true,
            slot: None,
        },
        at,
    )
    .expect("write manual");

    let file = log.file(at);
    assert_eq!(
        file.file_name().and_then(|name| name.to_str()),
        Some("changes-2023-11.jsonl")
    );
    let entries = lines(&file);
    assert_eq!(entries.len(), 2);

    let change = &entries[0];
    assert_eq!(change["kind"], "change");
    assert_eq!(change["source"], "live");
    assert_eq!(change["area"], "LostWood_Child");
    assert_eq!(change["unknownTotal"], 400);
    assert_eq!(change["unknown"].as_array().expect("array").len(), 150);
    assert!(change.get("slot").is_none());
    let at_text = change["at"].as_str().expect("timestamp");
    assert_eq!(at_text, "2023-11-14T22:13:20.123Z");

    let manual = &entries[1];
    assert_eq!(manual["kind"], "manual");
    assert_eq!(manual["item"], "songs.001");
    assert_eq!(manual["ticked"], true);
    assert!(manual.get("slot").is_none());
}

#[test]
fn keeps_identifications_and_source_status() {
    let dir = TempDir::new("changelog-kinds");
    let log = ChangeLog::new(dir.path());
    let at = clock::now_ms();
    log.write(
        &LogEntry::Identify {
            how: "auto-group".to_string(),
            items: vec!["songs.001".to_string()],
            flags: vec!["0x1".to_string()],
            area: None,
        },
        at,
    )
    .expect("write identify");
    log.write(
        &LogEntry::Source {
            status: "ok".to_string(),
            detail: Some("memory".to_string()),
        },
        at,
    )
    .expect("write source");
    let entries = lines(&log.file(at));
    assert_eq!(entries[0]["kind"], "identify");
    assert_eq!(entries[0]["how"], "auto-group");
    assert_eq!(entries[0]["items"], serde_json::json!(["songs.001"]));
    assert_eq!(entries[1]["kind"], "source");
    assert_eq!(entries[1]["detail"], "memory");
}

#[test]
fn a_disabled_log_writes_nothing() {
    let dir = TempDir::new("changelog-disabled");
    let mut log = ChangeLog::new(dir.path());
    log.enabled = false;
    log.write(
        &LogEntry::Manual {
            item: "songs.001".to_string(),
            ticked: true,
            slot: None,
        },
        1_700_000_000_123,
    )
    .expect("write");
    assert_eq!(fs::read_dir(dir.path()).expect("list").count(), 0);
}

#[test]
fn writes_into_a_missing_directory() {
    let dir = TempDir::new("changelog-nested");
    let log = ChangeLog::new(dir.path().join("logs"));
    let at = 1_700_000_000_123;
    log.write(
        &LogEntry::Source {
            status: "ok".to_string(),
            detail: None,
        },
        at,
    )
    .expect("write");
    assert_eq!(lines(&log.file(at)).len(), 1);
}
