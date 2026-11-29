mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use app::controller::{manual_key, next_poll_delay, Controller, FolderOutcome};
use app::settings::SettingsStore;
use common::TempDir;
use gamedata::murmur3::murmur3_str;
use gamedata::parser::{parse_game_data, MAGIC};
use gamedata::saves::Roots;
use model::state::{AppStatus, SlotMode};

const BASE: u64 = 1_700_000_000_000;
const ITEM: &str = "minigames.shooting_child_expert";
const DAD: &str = "A1B2C3D4E5F60718293A4B5C6D7E8F90";
const SON: &str = "0F1E2D3C4B5A69788796A5B4C3D2E1F0";

fn save_bytes() -> Vec<u8> {
    let mut bytes = vec![0u8; 0x38];
    bytes[0..4].copy_from_slice(&MAGIC.to_le_bytes());
    bytes[4..8].copy_from_slice(&0x002d_80ebu32.to_le_bytes());
    bytes[8..12].copy_from_slice(&0x38u32.to_le_bytes());
    bytes[0x2c..0x30].copy_from_slice(&2u32.to_le_bytes());
    bytes[0x30..0x34].copy_from_slice(&murmur3_str("PlayerStatus.MaxLife").to_le_bytes());
    bytes[0x34..0x38].copy_from_slice(&28u32.to_le_bytes());
    bytes
}

fn write_save(user_dir: &Path, slot: &str, millis: u64) {
    let slot_dir = user_dir.join(slot);
    fs::create_dir_all(&slot_dir).expect("slot dir");
    let progress = slot_dir.join("progress.sav");
    fs::write(&progress, save_bytes()).expect("write progress");
    let file = fs::OpenOptions::new()
        .write(true)
        .open(&progress)
        .expect("open progress");
    file.set_modified(UNIX_EPOCH + Duration::from_millis(millis))
        .expect("set mtime");
}

fn roots_at(path: &Path) -> Roots {
    Roots {
        home: path.to_path_buf(),
        roaming: path.to_path_buf(),
        local: path.to_path_buf(),
        volumes: Vec::new(),
    }
}

fn store(dir: &Path, save_dir: Option<&Path>) -> SettingsStore {
    let mut settings = SettingsStore::load(dir.join("settings.json"));
    let save_dir = save_dir.map(|path| path.to_string_lossy().into_owned());
    settings
        .update(|data| data.save_dir = save_dir)
        .expect("seed settings");
    settings
}

fn tick(dir: &TempDir) -> String {
    manual_key(dir.path(), None)
}

#[test]
fn the_folder_search_backs_off_and_stops_once_a_folder_is_open() {
    assert_eq!(next_poll_delay(0), 8_000);
    assert_eq!(next_poll_delay(8_000), 30_000);
    assert_eq!(next_poll_delay(30_000), 60_000);
    assert_eq!(next_poll_delay(60_000), 60_000);

    let dir = TempDir::new("controller-poll");
    let mut controller = Controller::with_roots(store(dir.path(), None), roots_at(dir.path()));
    assert_eq!(controller.start().expect("start"), FolderOutcome::NoFolder);
    assert_eq!(controller.poll_delay_ms(), 8_000);
    assert_eq!(controller.next_folder_check(), Some(8_000));
    assert_eq!(controller.next_folder_check(), Some(30_000));

    let found = play_program(dir.path(), "Hookshot", DAD, "slot_00", BASE);
    assert_eq!(
        controller.scan_folders().expect("scan"),
        FolderOutcome::Used(found)
    );
    assert_eq!(controller.poll_delay_ms(), 8_000);
    assert_eq!(controller.next_folder_check(), None);
}

#[test]
fn the_pinned_slot_wins_and_a_missing_one_falls_back_to_the_newest() {
    let dir = TempDir::new("controller-pin");
    write_save(dir.path(), "slot_00", BASE + 1_000);
    write_save(dir.path(), "slot_01", BASE + 2_000);
    let mut controller =
        Controller::with_roots(store(dir.path(), Some(dir.path())), roots_at(dir.path()));
    assert_eq!(
        controller.start().expect("start"),
        FolderOutcome::Used(dir.path().to_path_buf())
    );
    controller.stop();

    let shown = controller.refresh(false);
    assert_eq!(shown.status, AppStatus::Ok);
    assert_eq!(shown.active_slot.as_deref(), Some("slot_01"));
    assert_eq!(shown.slot_mode, SlotMode::Recent);
    assert!(shown.reread);
    let parsed = parse_game_data(&save_bytes()).expect("fixture parses");
    let save = controller.save().expect("parsed save");
    assert_eq!(
        parsed.entries().count(),
        save.entries().count(),
        "the cached save is the parsed fixture"
    );
    assert!(parsed.entries().count() > 0);

    assert!(
        !controller.refresh(false).reread,
        "unchanged saves are reused"
    );
    assert!(controller.refresh(true).reread, "force re-reads");

    controller.pin_slot(Some("slot_00")).expect("pin");
    let pinned = controller.refresh(false);
    assert_eq!(pinned.active_slot.as_deref(), Some("slot_00"));
    assert_eq!(pinned.slot_mode, SlotMode::Manual);

    fs::remove_file(dir.path().join("slot_00").join("progress.sav")).expect("drop pinned save");
    let fallback = controller.refresh(false);
    assert_eq!(fallback.active_slot.as_deref(), Some("slot_01"));
    assert_eq!(fallback.slot_mode, SlotMode::Recent);
    assert_eq!(
        controller.settings().data.pinned_slot.as_deref(),
        Some("slot_00")
    );
}

#[test]
fn marks_written_during_the_fallback_come_back_with_the_pin() {
    let dir = TempDir::new("controller-fallback");
    write_save(dir.path(), "slot_00", BASE + 1_000);
    write_save(dir.path(), "slot_01", BASE + 2_000);
    let mut controller =
        Controller::with_roots(store(dir.path(), Some(dir.path())), roots_at(dir.path()));
    controller.start().expect("start");
    controller.stop();
    controller.refresh(false);

    assert!(controller.toggle_manual(ITEM).expect("tick"));
    assert_eq!(controller.manual_ticks().get(ITEM), Some(&true));

    controller.pin_slot(Some("slot_00")).expect("pin");
    let pinned = controller.refresh(false);
    assert_eq!(pinned.active_slot.as_deref(), Some("slot_00"));
    assert!(!pinned.manual.get(ITEM).copied().unwrap_or(false));

    let progress = dir.path().join("slot_00").join("progress.sav");
    let aside = progress.with_extension("sav.pending");
    fs::rename(&progress, &aside).expect("hide pinned save");
    let fallback = controller.refresh(false);
    assert_eq!(fallback.active_slot.as_deref(), Some("slot_01"));
    assert_eq!(fallback.manual.get(ITEM), Some(&true));

    assert!(!controller.toggle_manual(ITEM).expect("untick"));
    let manual = &controller.settings().data.manual;
    assert!(!manual
        .get(&tick(&dir))
        .is_some_and(|ticks| ticks.contains_key(ITEM)));
    assert!(manual
        .get(&manual_key(dir.path(), Some("slot_01")))
        .is_none());
    assert_eq!(
        controller.settings().data.pinned_slot.as_deref(),
        Some("slot_00")
    );

    fs::rename(&aside, &progress).expect("restore pinned save");
    let resumed = controller.refresh(false);
    assert_eq!(resumed.active_slot.as_deref(), Some("slot_00"));
    assert_eq!(resumed.slot_mode, SlotMode::Manual);
    assert!(!resumed.manual.get(ITEM).copied().unwrap_or(false));
}

#[test]
fn unticking_a_gossip_stone_dismisses_it_and_ticking_again_forgets_it() {
    let dir = TempDir::new("controller-gossip");
    write_save(dir.path(), "slot_00", BASE);
    let mut controller =
        Controller::with_roots(store(dir.path(), Some(dir.path())), roots_at(dir.path()));
    controller.start().expect("start");
    controller.stop();
    controller.refresh(false);

    let key = tick(&dir);
    assert!(controller
        .toggle_manual("gossip_stones.meadow")
        .expect("tick"));
    assert!(controller
        .settings()
        .data
        .gossip_dismissed
        .as_ref()
        .is_none_or(|lists| !lists.contains_key(&key)));

    assert!(!controller
        .toggle_manual("gossip_stones.meadow")
        .expect("untick"));
    assert!(controller
        .toggle_manual("gossip_stones.woods")
        .expect("tick"));
    assert!(!controller
        .toggle_manual("gossip_stones.woods")
        .expect("untick"));
    let lists = controller
        .settings()
        .data
        .gossip_dismissed
        .clone()
        .expect("dismissed lists");
    assert_eq!(
        lists.get(&key),
        Some(&vec![
            "gossip_stones.meadow".to_string(),
            "gossip_stones.woods".to_string()
        ])
    );

    assert!(controller
        .toggle_manual("gossip_stones.meadow")
        .expect("tick"));
    let lists = controller
        .settings()
        .data
        .gossip_dismissed
        .clone()
        .expect("dismissed lists");
    assert_eq!(
        lists.get(&key),
        Some(&vec!["gossip_stones.woods".to_string()])
    );

    assert!(controller
        .toggle_manual("gossip_stones.woods")
        .expect("tick"));
    assert!(controller
        .settings()
        .data
        .gossip_dismissed
        .as_ref()
        .is_some_and(|lists| !lists.contains_key(&key)));
}

#[test]
fn a_folder_without_saves_keeps_the_open_one() {
    let dir = TempDir::new("controller-folders");
    write_save(dir.path(), "slot_00", BASE);
    let mut controller =
        Controller::with_roots(store(dir.path(), Some(dir.path())), roots_at(dir.path()));
    controller.start().expect("start");
    controller.stop();
    assert_eq!(controller.user_dir(), Some(dir.path()));

    let empty = dir.path().join("empty");
    fs::create_dir_all(&empty).expect("empty folder");
    assert_eq!(
        controller
            .use_folder(Some(&empty), false)
            .expect("use empty"),
        FolderOutcome::Incompatible
    );
    assert_eq!(controller.user_dir(), Some(dir.path()));

    assert_eq!(
        controller.use_folder(None, false).expect("drop folder"),
        FolderOutcome::NoFolder
    );
    assert_eq!(controller.user_dir(), None);
    assert_eq!(controller.refresh(false).status, AppStatus::NoFolder);

    let missing = dir.path().join("does-not-exist");
    assert_eq!(
        controller
            .use_folder(Some(&missing), false)
            .expect("use missing"),
        FolderOutcome::NoSlots
    );
}

#[test]
fn a_rescan_keeps_the_open_folder_and_its_pin() {
    let dir = TempDir::new("controller-scan");
    write_save(dir.path(), "slot_00", BASE + 1_000);
    write_save(dir.path(), "slot_01", BASE + 2_000);
    let mut controller =
        Controller::with_roots(store(dir.path(), Some(dir.path())), roots_at(dir.path()));
    controller.start().expect("start");
    controller.stop();
    controller.pin_slot(Some("slot_00")).expect("pin");

    assert_eq!(
        controller.scan_folders().expect("scan"),
        FolderOutcome::Used(dir.path().to_path_buf())
    );
    let shown = controller.refresh(false);
    assert_eq!(shown.active_slot.as_deref(), Some("slot_00"));
    assert_eq!(shown.slot_mode, SlotMode::Manual);
    assert_eq!(
        controller.settings().data.pinned_slot.as_deref(),
        Some("slot_00")
    );
}

#[test]
fn profiles_switch_remember_and_follow_the_newest_when_the_chosen_one_goes() {
    let dir = TempDir::new("controller-profiles");
    let dad = dir.path().join("save").join(DAD);
    let son = dir.path().join("save").join(SON);
    write_save(&dad, "slot_00", BASE + 1_000);
    write_save(&son, "slot_00", BASE + 2_000);

    let mut first =
        Controller::with_roots(store(dir.path(), Some(dir.path())), roots_at(dir.path()));
    first.start().expect("start");
    first.stop();
    let shown = first.refresh(false);
    assert_eq!(shown.save_dir.as_deref(), Some(son.as_path()));
    assert_eq!(shown.active_profile.as_deref(), Some(SON));
    assert_eq!(shown.chosen_profile, None);
    let ids: Vec<&str> = shown.profiles.iter().map(|info| info.id.as_str()).collect();
    assert_eq!(ids, vec![SON, DAD]);

    first.select_profile(Some(DAD)).expect("choose dad");
    let switched = first.refresh(false);
    assert_eq!(switched.save_dir.as_deref(), Some(dad.as_path()));
    assert_eq!(switched.chosen_profile.as_deref(), Some(DAD));

    let file = dir.path().join("settings.json");
    let mut reopened = Controller::with_roots(SettingsStore::load(&file), roots_at(dir.path()));
    reopened.start().expect("reopen");
    reopened.stop();
    assert_eq!(reopened.user_dir(), Some(dad.as_path()));
    reopened
        .use_folder(Some(dir.path()), false)
        .expect("reopen folder");
    assert_eq!(reopened.user_dir(), Some(dad.as_path()));
    reopened.select_profile(None).expect("follow newest");
    assert_eq!(reopened.user_dir(), Some(son.as_path()));
    assert_eq!(reopened.settings().data.profile, None);

    fs::remove_dir_all(&dad).expect("drop dad");
    let mut gone = SettingsStore::load(&file);
    gone.update(|data| {
        data.profile = Some(DAD.to_string());
        data.save_dir = Some(dir.path().to_string_lossy().into_owned());
    })
    .expect("seed gone profile");
    let mut lost = Controller::with_roots(gone, roots_at(dir.path()));
    lost.start().expect("start lost");
    lost.stop();
    let shown = lost.refresh(false);
    assert_eq!(shown.save_dir.as_deref(), Some(son.as_path()));
    assert_eq!(shown.chosen_profile, None);
    assert_eq!(shown.active_profile.as_deref(), Some(SON));
}

fn play_program(root: &Path, program: &str, id: &str, slot: &str, millis: u64) -> PathBuf {
    let user = root.join(program).join("save").join(id);
    write_save(&user, slot, millis);
    user
}

#[test]
fn save_folders_are_listed_once_per_program_and_only_detected_ones_open() {
    let dir = TempDir::new("controller-detected");
    let triforce = play_program(dir.path(), "Triforce", DAD, "slot_02", BASE + 2_000);
    let hookshot = play_program(dir.path(), "Hookshot", SON, "slot_00", BASE + 1_000);
    let mut controller =
        Controller::with_roots(store(dir.path(), Some(&triforce)), roots_at(dir.path()));
    controller.start().expect("start");
    controller.stop();
    assert_eq!(controller.user_dir(), Some(triforce.as_path()));

    let choices = controller.find_save_folders();
    let programs: Vec<Option<&str>> = choices
        .iter()
        .map(|choice| choice.program.as_deref())
        .collect();
    assert!(programs.contains(&Some("Triforce")), "{programs:?}");
    assert!(programs.contains(&Some("Hookshot")), "{programs:?}");
    assert_eq!(
        choices.first().map(|choice| choice.dir.as_str()),
        triforce.to_str()
    );
    assert_eq!(choices.len(), 2, "{programs:?}");

    let unknown = dir.path().join("Triforce").join("save").join(SON);
    fs::create_dir_all(&unknown).expect("unknown folder");
    assert!(!controller
        .select_save_folder(&unknown)
        .expect("select unknown"));

    assert!(controller
        .select_save_folder(&hookshot)
        .expect("select hookshot"));
    assert_eq!(controller.user_dir(), Some(hookshot.as_path()));
    assert_eq!(controller.settings().data.manual_save_dir, Some(true));
}
