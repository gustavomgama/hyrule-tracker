mod common;

use std::path::{Path, PathBuf};

use app::controller::{Controller, FolderOutcome};
use app::settings::SettingsStore;
use app::view;
use app::Dataset;
use common::TempDir;
use gamedata::saves::Roots;
use htcore::Tracker;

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

fn controller(temp: &TempDir) -> Controller {
    let dataset = Dataset::load(&root()).expect("dataset");
    Controller::with_roots(
        SettingsStore::load(temp.path().join("settings.json")),
        roots_at(temp.path()),
        Tracker::new(dataset.checklist, dataset.mapping, &[]),
    )
}

#[test]
fn a_loaded_save_fills_the_overview() {
    let temp = TempDir::new("overview");
    let mut controller = controller(&temp);
    let fixture = root().join("test-fixtures/state/market");
    let outcome = controller.use_folder(Some(&fixture), true).expect("folder");
    assert!(matches!(outcome, FolderOutcome::Used(_)));
    let refresh = controller.refresh(true, false);

    let overview = view::overview(&controller, &refresh);

    assert!(overview.progress.is_some());
    assert_eq!(overview.metrics.len(), 2);
    assert_eq!(overview.metrics[0].label, "Hearts");
    assert_eq!(overview.metrics[1].label, "Gold Skulltulas");
    assert!(overview.status.is_none());
    controller.stop();
}

#[test]
fn an_unloaded_controller_keeps_the_prompt() {
    let temp = TempDir::new("overview-empty");
    let mut controller = controller(&temp);
    let refresh = controller.refresh(true, false);

    let overview = view::overview(&controller, &refresh);

    assert!(overview.progress.is_none());
    assert!(overview.metrics.is_empty());
    assert!(overview.place.is_none());
    let _view = overview.view(true);
    controller.stop();
}
