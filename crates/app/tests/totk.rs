use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::thread::sleep;
use std::time::Duration;

use app::live::Mem;
use app::savagewind::{
    read_live_player, savagewind_save_folder, PLAYER_INFO_SITE, POSITION_OFFSET,
};
use app::settings::SettingsStore;
use app::totk::{emulator_save_folders, read_slots, recent_slot, Catalogs, Game, TotkTracker};
use model::totk::{HashKey, IslandMark, IslandStatus, TotkIslandState, WorldItem};

#[path = "common/mod.rs"]
mod common;

use common::TempDir;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(name: &str) -> PathBuf {
    root().join("fixtures/totk").join(name)
}

fn catalogs() -> Catalogs {
    Catalogs::load(&root()).expect("catalogs load")
}

fn touch_save(dir: &Path, slot: &str, save: &str, source: &str) {
    let folder = dir.join(slot);
    fs::create_dir_all(&folder).expect("slot dir");
    fs::write(
        folder.join(save),
        fs::read(fixture(source)).expect("read fixture"),
    )
    .expect("write save");
}

struct Fake {
    bytes: HashMap<u64, Vec<u8>>,
}

impl Mem for Fake {
    fn read(&self, addr: u64, len: usize) -> Option<Vec<u8>> {
        let data = self.bytes.get(&addr)?;
        if data.len() < len {
            return None;
        }
        Some(data[..len].to_vec())
    }
}

fn player_bytes(x: f32, y: f32, z: f32) -> Vec<u8> {
    let mut out = Vec::with_capacity(12);
    out.extend_from_slice(&x.to_le_bytes());
    out.extend_from_slice(&y.to_le_bytes());
    out.extend_from_slice(&z.to_le_bytes());
    out
}

#[test]
fn live_player_reads_the_savagewind_pointer() {
    let info = 0x2000_u64;
    let mut bytes = HashMap::new();
    bytes.insert(PLAYER_INFO_SITE, info.to_le_bytes().to_vec());
    bytes.insert(info + POSITION_OFFSET, player_bytes(100.0, 30.0, -200.0));
    let player = read_live_player(&Fake { bytes }).expect("player");
    assert_eq!(player.at, [100.0, -200.0]);

    let mut null = HashMap::new();
    null.insert(PLAYER_INFO_SITE, 0_u64.to_le_bytes().to_vec());
    assert!(read_live_player(&Fake { bytes: null }).is_none());

    let mut at_origin = HashMap::new();
    at_origin.insert(PLAYER_INFO_SITE, info.to_le_bytes().to_vec());
    at_origin.insert(info + POSITION_OFFSET, player_bytes(0.0, 0.0, 0.0));
    assert!(read_live_player(&Fake { bytes: at_origin }).is_none());

    let mut off_map = HashMap::new();
    off_map.insert(PLAYER_INFO_SITE, info.to_le_bytes().to_vec());
    off_map.insert(info + POSITION_OFFSET, player_bytes(9000.0, 0.0, 0.0));
    assert!(read_live_player(&Fake { bytes: off_map }).is_none());

    assert!(read_live_player(&Fake {
        bytes: HashMap::new()
    })
    .is_none());
}

#[test]
fn savagewind_folder_honours_the_profile_file() {
    let temp = TempDir::new("savagewind-folder");
    let root = temp.path();

    assert_eq!(
        savagewind_save_folder(root),
        root.join("save").join("save_0")
    );

    fs::write(root.join("save_profile.txt"), "  Alice \n").expect("profile");
    assert_eq!(
        savagewind_save_folder(root),
        root.join("save-profiles")
            .join("Alice")
            .join("save")
            .join("save_0")
    );

    for blocked in ["Default", ".", "..", "../escape", "sub/dir", "back\\slash"] {
        fs::write(root.join("save_profile.txt"), blocked).expect("profile");
        assert_eq!(
            savagewind_save_folder(root),
            root.join("save").join("save_0"),
            "{blocked}"
        );
    }

    fs::write(root.join("save_profile.txt"), "").expect("profile");
    assert_eq!(
        savagewind_save_folder(root),
        root.join("save").join("save_0")
    );
}

#[test]
fn read_slots_matches_each_game_slot_naming() {
    let totk = TempDir::new("totk-slots");
    touch_save(totk.path(), "slot_1", "progress.sav", "island-full.bin");
    touch_save(totk.path(), "SLOT2", "progress.sav", "island-full.bin");
    fs::create_dir_all(totk.path().join("slot_x")).expect("bad slot");
    fs::create_dir_all(totk.path().join("notes")).expect("notes");
    let slots = read_slots(totk.path(), Game::Totk);
    let names: Vec<&str> = slots.iter().map(|slot| slot.name.as_str()).collect();
    assert_eq!(names, ["SLOT2", "slot_1"]);

    let botw = TempDir::new("botw-slots");
    touch_save(botw.path(), "1", "game_data.sav", "botw-little.bin");
    touch_save(botw.path(), "02", "game_data.sav", "botw-little.bin");
    touch_save(botw.path(), "slot_1", "game_data.sav", "botw-little.bin");
    let names: Vec<String> = read_slots(botw.path(), Game::Botw)
        .into_iter()
        .map(|slot| slot.name)
        .collect();
    assert_eq!(names, ["02", "1"]);

    let flat = TempDir::new("botw-flat");
    fs::copy(
        fixture("botw-little.bin"),
        flat.path().join("game_data.sav"),
    )
    .expect("flat save");
    let slots = read_slots(flat.path(), Game::Botw);
    assert_eq!(slots.len(), 1);
    assert_eq!(slots[0].name, "game_data.sav");
    assert_eq!(
        recent_slot(&slots).map(|slot| slot.name.as_str()),
        Some("game_data.sav")
    );

    assert!(read_slots(&flat.path().join("missing"), Game::Totk).is_empty());
}

#[test]
fn emulator_folders_come_newest_first_and_ignore_title_case() {
    let temp = TempDir::new("emulator-folders");
    let saves = temp
        .path()
        .join("eden")
        .join("nand")
        .join("user")
        .join("save")
        .join("0000000000000000");
    let older = saves.join("0000000000000001").join("0100f2c0115b6000");
    let newer = saves.join("0000000000000002").join("0100F2C0115B6000");
    for dir in [&older, &newer] {
        touch_save(dir, "slot_1", "progress.sav", "island-full.bin");
        sleep(Duration::from_millis(50));
    }
    let found = emulator_save_folders(Game::Totk, &[temp.path().to_path_buf()]);
    assert_eq!(found, [newer, older]);

    let botw = emulator_save_folders(Game::Botw, &[temp.path().to_path_buf()]);
    assert!(botw.is_empty());
}

fn world_item(id: &str, category: &str, key: Option<HashKey>, tracking: Option<&str>) -> WorldItem {
    WorldItem {
        id: id.to_string(),
        category: category.to_string(),
        tracking: tracking.map(str::to_string),
        key,
        found: None,
        values: None,
    }
}

#[test]
fn world_totals_counts_only_keyed_done_items() {
    let items = [
        world_item("shrine:a", "shrine", Some(HashKey::Hash(7)), None),
        world_item("shrine:b", "shrine", None, None),
        world_item(
            "location:c",
            "location",
            Some(HashKey::Hash(9)),
            Some("location"),
        ),
        world_item("lynel:d", "lynel", Some(HashKey::Hash(11)), None),
    ];
    let mut marks = HashMap::new();
    marks.insert("shrine:a".to_string(), IslandMark::Done);
    marks.insert("shrine:b".to_string(), IslandMark::Done);
    marks.insert("location:c".to_string(), IslandMark::Done);
    marks.insert("lynel:d".to_string(), IslandMark::Done);
    let totals = htcore::totk::world_totals(&marks, &items);
    assert_eq!(totals.get("shrine"), Some(&1.0));
    assert_eq!(totals.get("location"), Some(&1.0));
    assert_eq!(totals.get("lynel"), Some(&1.0));
    assert_eq!(totals.len(), 3);
    assert!(htcore::totk::is_world_manual(&items[1]));
    assert!(!htcore::totk::is_world_manual(&items[0]));
    assert!(!htcore::totk::is_world_manual(&items[2]));
    assert!(!htcore::totk::is_world_manual(&items[3]));
}

fn tracker_totk(folder: &Path) -> (TotkTracker, Rc<RefCell<Vec<TotkIslandState>>>) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&seen);
    let mut tracker = TotkTracker::new(
        Game::Totk,
        SettingsStore::load(folder.join("settings.json")),
        catalogs(),
        Box::new(move |state| sink.borrow_mut().push(state.clone())),
    );
    tracker.refresh(true);
    (tracker, seen)
}

#[test]
fn totk_tracker_attaches_and_records_history() {
    let temp = TempDir::new("totk-tracker");
    touch_save(temp.path(), "slot_1", "progress.sav", "island-full.bin");
    let (mut tracker, seen) = tracker_totk(temp.path());

    assert!(tracker.attach(temp.path()));
    let state = tracker.state();
    assert_eq!(state.status, IslandStatus::Ok);
    assert_eq!(state.slots, ["slot_1"]);
    assert_eq!(state.active_slot.as_deref(), Some("slot_1"));
    assert!(!state.marks.is_empty());
    assert_eq!(state.history.as_ref().map(Vec::len), Some(1));
    assert!(!seen.borrow().is_empty());

    tracker.pin(Some("slot_2"));
    assert_eq!(tracker.state().pinned_slot, None);
    tracker.pin(Some("slot_1"));
    assert_eq!(tracker.state().pinned_slot.as_deref(), Some("slot_1"));
    tracker.pin(None);
    assert_eq!(tracker.state().pinned_slot, None);

    let id = tracker
        .allowed_marks()
        .first()
        .expect("manual id")
        .to_string();
    assert!(tracker.mark(&id, true));
    assert!(tracker.state().manual.contains(&id));
    assert!(!tracker.mark("not:a:mark", true));

    let pinned = tracker.state().pinned_slot.clone();
    let folder = tracker.preferences().folder.clone().expect("folder");
    let key = serde_json::to_string(&(Some(folder.as_str()), pinned.as_deref())).expect("key");
    let reloaded = SettingsStore::load(temp.path().join("settings.json"));
    let manual = reloaded
        .data
        .totk
        .and_then(|totk| totk.manual)
        .expect("manual map");
    assert_eq!(manual.get(&key), Some(&vec![id.clone()]));

    assert!(tracker.mark(&id, false));
    assert!(!tracker.state().manual.contains(&id));
}

#[test]
fn totk_tracker_keeps_the_last_good_state_on_a_bad_save() {
    let temp = TempDir::new("totk-broken");
    touch_save(temp.path(), "slot_1", "progress.sav", "island-full.bin");
    let (mut tracker, _) = tracker_totk(temp.path());
    assert!(tracker.attach(temp.path()));
    assert_eq!(tracker.state().status, IslandStatus::Ok);

    fs::write(
        temp.path().join("slot_1").join("progress.sav"),
        b"not a save",
    )
    .expect("break save");
    tracker.refresh(true);
    let state = tracker.state();
    assert_eq!(state.status, IslandStatus::Error);
    assert!(!state.marks.is_empty());
    assert_eq!(state.active_slot.as_deref(), Some("slot_1"));
}

#[test]
fn botw_tracker_attaches_a_flat_save() {
    let temp = TempDir::new("botw-tracker");
    let folder = temp.path().join("botw");
    fs::create_dir_all(&folder).expect("botw dir");
    fs::copy(fixture("botw-little.bin"), folder.join("game_data.sav")).expect("copy");
    let mut tracker = TotkTracker::new(
        Game::Botw,
        SettingsStore::load(temp.path().join("settings.json")),
        catalogs(),
        Box::new(|_| {}),
    );
    assert!(tracker.attach(&folder));
    let state = tracker.state();
    assert_eq!(state.status, IslandStatus::Ok);
    assert_eq!(state.active_slot.as_deref(), Some("game_data.sav"));
    assert!(state.marks.is_empty());
    assert_eq!(state.history.as_ref().map(Vec::len), Some(1));
    assert!(state.world.is_some());
}
