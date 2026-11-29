mod common;

use std::fs;
use std::path::{Path, PathBuf};

use app::controller::{Controller, FolderOutcome};
use app::settings::SettingsStore;
use app::state;
use app::Dataset;
use common::TempDir;
use gamedata::saves::Roots;
use htcore::Tracker;
use model::state::{AppState, AppStatus};
use model::tracker::{Age, AvailableEntry, SlotSummary};

const CASES: [&str; 2] = ["market", "lakehylia"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn roots_at(path: &Path) -> Roots {
    Roots {
        home: path.to_path_buf(),
        roaming: path.to_path_buf(),
        local: path.to_path_buf(),
        volumes: Vec::new(),
    }
}

fn bytes(text: Option<&str>) -> String {
    match text {
        None => "-".to_string(),
        Some(text) => text
            .bytes()
            .map(|byte| byte.to_string())
            .collect::<Vec<_>>()
            .join(","),
    }
}

fn flag(value: Option<bool>) -> &'static str {
    match value {
        None => "-",
        Some(true) => "1",
        Some(false) => "0",
    }
}

fn age_name(value: Age) -> &'static str {
    match value {
        Age::Child => "child",
        Age::Adult => "adult",
    }
}

fn lines_of(state: &AppState, name: &str) -> Vec<String> {
    assert_eq!(state.status, AppStatus::Ok, "{name} loaded");
    let mut out = vec![format!("case {name}"), "status ok".to_string()];
    let mut slots: Vec<&SlotSummary> = state.slots.iter().collect();
    slots.sort_by(|a, b| a.name.cmp(&b.name));
    for slot in slots {
        out.push(format!(
            "slot {} {}",
            slot.name,
            bytes(slot.area.as_deref())
        ));
    }
    out.push(format!(
        "area {}",
        bytes(
            state
                .summary
                .as_ref()
                .and_then(|summary| summary.area.as_deref())
        )
    ));
    for region in &state.area_regions {
        out.push(format!("region {}", bytes(Some(region))));
    }
    out.push(format!("adult {}", u8::from(state.can_be_adult)));
    for category in &state.categories {
        out.push(format!(
            "cat {} {} {}",
            category.id, category.done, category.total
        ));
    }
    let mut entries: Vec<&AvailableEntry> = state.available.iter().collect();
    entries.sort_by(|a, b| a.id.cmp(&b.id));
    let mut seen_absent = false;
    for entry in entries {
        seen_absent |= !entry.here;
        assert!(
            !(entry.here && seen_absent),
            "{} sorts behind an item outside the area",
            entry.id
        );
        let uses = entry.uses.clone().unwrap_or_default();
        let mut fields = vec![
            "avail".to_string(),
            entry.id.clone(),
            entry.category_id.clone(),
            bytes(Some(&entry.category_label)),
            entry.number.to_string(),
            bytes(Some(&entry.name)),
            bytes(Some(&entry.region)),
            entry
                .ages
                .iter()
                .map(|age| age_name(*age))
                .collect::<Vec<_>>()
                .join(","),
            flag(entry.night).to_string(),
            flag(entry.unsure).to_string(),
            u8::from(entry.here).to_string(),
            bytes(entry.note.as_deref()),
            uses.len().to_string(),
        ];
        fields.extend(uses.iter().map(|label| bytes(Some(label))));
        out.push(fields.join(" "));
    }
    out
}

#[test]
fn the_state_matches_the_typescript_bridge_for_fixture_saves() {
    let golden =
        fs::read_to_string(root().join("test-fixtures/state/answers.txt")).expect("golden");
    let mut lines = Vec::new();
    for case in CASES {
        let temp = TempDir::new(&format!("state-{case}"));
        let dataset = Dataset::load(&root()).expect("dataset");
        let mut controller = Controller::with_roots(
            SettingsStore::load(temp.path().join("settings.json")),
            roots_at(temp.path()),
            Tracker::new(dataset.checklist, dataset.mapping, &[]),
        );
        let fixture = root().join("test-fixtures/state").join(case);
        let outcome = controller.use_folder(Some(&fixture), true).expect("folder");
        assert!(
            matches!(outcome, FolderOutcome::Used(_)),
            "{case} opens as a folder"
        );
        let refresh = controller.refresh(true, false);
        let state = state::build(
            &controller,
            Some(&dataset.logic),
            Some(&refresh),
            "test",
            "",
        );
        lines.extend(lines_of(&state, case));
        controller.stop();
    }
    assert_eq!(lines.join("\n") + "\n", golden.replace("\r\n", "\n"));
}
