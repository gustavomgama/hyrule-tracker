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
use htcore::pools::LearnedGroup;
use htcore::{ChecklistFile, MappingFile, Tracker};
use model::state::{AppStatus, SlotMode};

const BASE: u64 = 1_700_000_000_000;
const ITEM: &str = "minigames.shooting_child_expert";
const DAD: &str = "A1B2C3D4E5F60718293A4B5C6D7E8F90";
const SON: &str = "0F1E2D3C4B5A69788796A5B4C3D2E1F0";

const MAPPING: &str = r#"{
  "entries": {
    "gold_skulltulas.001": {"label": "Skulltula one", "detect": {"count": [{"b64": "0xA1"}, {"b64": "0xA2"}, {"b64": "0xA3"}], "gte": 1}, "confidence": "likely"},
    "gold_skulltulas.002": {"label": "Skulltula two", "detect": {"count": [{"b64": "0xA1"}, {"b64": "0xA2"}, {"b64": "0xA3"}], "gte": 1}, "confidence": "likely"},
    "gold_skulltulas.003": {"label": "Skulltula three", "detect": {"count": [{"b64": "0xA1"}, {"b64": "0xA2"}, {"b64": "0xA3"}], "gte": 1}, "confidence": "likely"}
  },
  "derived": {
    "maxHearts": {"name": "PlayerStatus.MaxLife", "scale": 4},
    "heartPiecesHeld": {"name": "PlayerStatus.HeartPieces"},
    "goldSkulltulaTokens": {"name": "PlayerStatus.Skulltulas"},
    "skulltulaRewards": {"list": []}
  }
}"#;

fn tracker() -> Tracker {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let checklist: ChecklistFile =
        serde_json::from_str(&fs::read_to_string(root.join("data/checklist.json")).expect("data"))
            .expect("checklist");
    let mapping: MappingFile = serde_json::from_str(MAPPING).expect("mapping");
    Tracker::new(checklist, mapping, &[])
}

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

fn flags_save(flags: &[u64]) -> Vec<u8> {
    let start = 0x38usize;
    let mut bytes = vec![0u8; start + flags.len() * 8];
    bytes[0..4].copy_from_slice(&MAGIC.to_le_bytes());
    bytes[4..8].copy_from_slice(&0x002d_80ebu32.to_le_bytes());
    bytes[8..12].copy_from_slice(&(start as u32).to_le_bytes());
    bytes[0x2c..0x30].copy_from_slice(&32u32.to_le_bytes());
    bytes[0x30..0x34].copy_from_slice(&murmur3_str("PlayerStatus.Flags").to_le_bytes());
    bytes[0x34..0x38].copy_from_slice(&(start as u32).to_le_bytes());
    for (index, flag) in flags.iter().enumerate() {
        bytes[start + index * 8..start + index * 8 + 8].copy_from_slice(&flag.to_le_bytes());
    }
    bytes
}

fn write_save(user_dir: &Path, slot: &str, millis: u64) {
    write_save_with(user_dir, slot, &save_bytes(), millis);
}

fn write_save_with(user_dir: &Path, slot: &str, bytes: &[u8], millis: u64) {
    let slot_dir = user_dir.join(slot);
    fs::create_dir_all(&slot_dir).expect("slot dir");
    let progress = slot_dir.join("progress.sav");
    fs::write(&progress, bytes).expect("write progress");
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
    let mut controller =
        Controller::with_roots(store(dir.path(), None), roots_at(dir.path()), tracker());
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
    let mut controller = Controller::with_roots(
        store(dir.path(), Some(dir.path())),
        roots_at(dir.path()),
        tracker(),
    );
    assert_eq!(
        controller.start().expect("start"),
        FolderOutcome::Used(dir.path().to_path_buf())
    );
    controller.stop();

    let shown = controller.refresh(false, false);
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
        !controller.refresh(false, false).reread,
        "unchanged saves are reused"
    );
    assert!(controller.refresh(false, true).reread, "force re-reads");

    controller.pin_slot(Some("slot_00")).expect("pin");
    let pinned = controller.refresh(false, false);
    assert_eq!(pinned.active_slot.as_deref(), Some("slot_00"));
    assert_eq!(pinned.slot_mode, SlotMode::Manual);

    fs::remove_file(dir.path().join("slot_00").join("progress.sav")).expect("drop pinned save");
    let fallback = controller.refresh(false, false);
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
    let mut controller = Controller::with_roots(
        store(dir.path(), Some(dir.path())),
        roots_at(dir.path()),
        tracker(),
    );
    controller.start().expect("start");
    controller.stop();
    controller.refresh(false, false);

    assert!(controller.toggle_manual(ITEM).expect("tick"));
    assert_eq!(controller.manual_ticks().get(ITEM), Some(&true));

    controller.pin_slot(Some("slot_00")).expect("pin");
    let pinned = controller.refresh(false, false);
    assert_eq!(pinned.active_slot.as_deref(), Some("slot_00"));
    assert!(!pinned.manual.get(ITEM).copied().unwrap_or(false));

    let progress = dir.path().join("slot_00").join("progress.sav");
    let aside = progress.with_extension("sav.pending");
    fs::rename(&progress, &aside).expect("hide pinned save");
    let fallback = controller.refresh(false, false);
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
    let resumed = controller.refresh(false, false);
    assert_eq!(resumed.active_slot.as_deref(), Some("slot_00"));
    assert_eq!(resumed.slot_mode, SlotMode::Manual);
    assert!(!resumed.manual.get(ITEM).copied().unwrap_or(false));
}

#[test]
fn unticking_a_gossip_stone_dismisses_it_and_ticking_again_forgets_it() {
    let dir = TempDir::new("controller-gossip");
    write_save(dir.path(), "slot_00", BASE);
    let mut controller = Controller::with_roots(
        store(dir.path(), Some(dir.path())),
        roots_at(dir.path()),
        tracker(),
    );
    controller.start().expect("start");
    controller.stop();
    controller.refresh(false, false);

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
    let mut controller = Controller::with_roots(
        store(dir.path(), Some(dir.path())),
        roots_at(dir.path()),
        tracker(),
    );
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
    assert_eq!(controller.refresh(false, false).status, AppStatus::NoFolder);

    let missing = dir.path().join("does-not-exist");
    assert_eq!(
        controller
            .use_folder(Some(&missing), false)
            .expect("use missing"),
        FolderOutcome::NoSlots
    );
}

#[test]
fn following_the_game_switches_to_the_folder_it_reports() {
    let dir = TempDir::new("controller-follow");
    let running = dir.path().join("running");
    write_save(dir.path(), "slot_00", BASE);
    write_save(&running, "slot_00", BASE + 1_000);
    let mut controller = Controller::with_roots(
        store(dir.path(), Some(dir.path())),
        roots_at(dir.path()),
        tracker(),
    );
    controller.start().expect("start");
    controller.stop();
    assert_eq!(controller.user_dir(), Some(dir.path()));

    assert_eq!(
        controller
            .follow_game(None, Some(&running))
            .expect("follow"),
        Some(FolderOutcome::Used(running.clone()))
    );
    assert_eq!(controller.user_dir(), Some(running.as_path()));
    assert_eq!(
        controller.settings().data.save_dir.as_deref(),
        running.to_str()
    );
    assert_eq!(
        controller.settings().data.manual_save_dir,
        None,
        "following the game is not a hand picked folder"
    );
    let shown = controller.refresh(false, false);
    assert_eq!(shown.status, AppStatus::Ok);
    assert_eq!(shown.save_dir.as_deref(), Some(running.as_path()));
    controller.stop();

    assert_eq!(
        controller.follow_game(None, Some(&running)).expect("again"),
        None,
        "an already open folder is left alone"
    );
}

#[test]
fn a_pinned_slot_or_a_hand_picked_folder_stops_the_follow() {
    let dir = TempDir::new("controller-follow-guard");
    let other = dir.path().join("other");
    write_save(dir.path(), "slot_00", BASE);
    write_save(&other, "slot_00", BASE + 1_000);
    let mut controller = Controller::with_roots(
        store(dir.path(), Some(dir.path())),
        roots_at(dir.path()),
        tracker(),
    );
    controller.start().expect("start");
    controller.stop();

    controller.pin_slot(Some("slot_00")).expect("pin");
    assert_eq!(
        controller.follow_game(None, Some(&other)).expect("pinned"),
        None
    );
    assert_eq!(controller.user_dir(), Some(dir.path()));

    controller.pin_slot(None).expect("unpin");
    controller
        .settings_mut()
        .update(|settings| settings.manual_save_dir = Some(true))
        .expect("hand picked");
    assert_eq!(
        controller.follow_game(None, Some(&other)).expect("picked"),
        None
    );
    assert_eq!(controller.user_dir(), Some(dir.path()));

    controller
        .settings_mut()
        .update(|settings| settings.manual_save_dir = None)
        .expect("back to following");
    assert_eq!(
        controller.follow_game(None, Some(&other)).expect("follow"),
        Some(FolderOutcome::Used(other.clone()))
    );

    let empty = dir.path().join("no-saves");
    fs::create_dir_all(&empty).expect("empty folder");
    assert_eq!(
        controller.follow_game(None, Some(&empty)).expect("empty"),
        None,
        "a folder without saves is not followed"
    );
    assert_eq!(controller.user_dir(), Some(other.as_path()));
    assert_eq!(controller.follow_game(None, None).expect("nothing"), None);
}

#[test]
fn a_rescan_keeps_the_open_folder_and_its_pin() {
    let dir = TempDir::new("controller-scan");
    write_save(dir.path(), "slot_00", BASE + 1_000);
    write_save(dir.path(), "slot_01", BASE + 2_000);
    let mut controller = Controller::with_roots(
        store(dir.path(), Some(dir.path())),
        roots_at(dir.path()),
        tracker(),
    );
    controller.start().expect("start");
    controller.stop();
    controller.pin_slot(Some("slot_00")).expect("pin");

    assert_eq!(
        controller.scan_folders().expect("scan"),
        FolderOutcome::Used(dir.path().to_path_buf())
    );
    let shown = controller.refresh(false, false);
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

    let mut first = Controller::with_roots(
        store(dir.path(), Some(dir.path())),
        roots_at(dir.path()),
        tracker(),
    );
    first.start().expect("start");
    first.stop();
    let shown = first.refresh(false, false);
    assert_eq!(shown.save_dir.as_deref(), Some(son.as_path()));
    assert_eq!(shown.active_profile.as_deref(), Some(SON));
    assert_eq!(shown.chosen_profile, None);
    let ids: Vec<&str> = shown.profiles.iter().map(|info| info.id.as_str()).collect();
    assert_eq!(ids, vec![SON, DAD]);

    first.select_profile(Some(DAD)).expect("choose dad");
    let switched = first.refresh(false, false);
    assert_eq!(switched.save_dir.as_deref(), Some(dad.as_path()));
    assert_eq!(switched.chosen_profile.as_deref(), Some(DAD));

    let file = dir.path().join("settings.json");
    let mut reopened =
        Controller::with_roots(SettingsStore::load(&file), roots_at(dir.path()), tracker());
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
    let mut lost = Controller::with_roots(gone, roots_at(dir.path()), tracker());
    lost.start().expect("start lost");
    lost.stop();
    let shown = lost.refresh(false, false);
    assert_eq!(shown.save_dir.as_deref(), Some(son.as_path()));
    assert_eq!(shown.chosen_profile, None);
    assert_eq!(shown.active_profile.as_deref(), Some(SON));
}

fn play_program(root: &Path, program: &str, id: &str, slot: &str, millis: u64) -> PathBuf {
    let user = root.join(program).join("save").join(id);
    write_save(&user, slot, millis);
    user
}

fn seed_question(settings: &mut SettingsStore, id: &str, candidates: &[&str]) {
    let candidates = candidates
        .iter()
        .enumerate()
        .map(|(index, item)| model::state::IdentifyCandidate {
            id: (*item).to_string(),
            number: index as f64 + 1.0,
            name: (*item).to_string(),
        })
        .collect();
    let id = id.to_string();
    let flags = vec![id.clone()];
    settings
        .update(move |data| {
            data.pending_identify.push(model::state::IdentifyRequest {
                id,
                category_label: String::new(),
                area: String::new(),
                flags,
                pick: 1.0,
                candidates,
                others: None,
                at: None,
            });
        })
        .expect("seed question");
}

#[test]
fn a_new_flag_asks_which_spot_of_the_group_was_collected() {
    let dir = TempDir::new("controller-identify-ask");
    write_save_with(dir.path(), "slot_00", &flags_save(&[]), BASE);
    let mut controller = Controller::with_roots(
        store(dir.path(), Some(dir.path())),
        roots_at(dir.path()),
        tracker(),
    );
    controller.start().expect("start");
    controller.stop();
    assert!(
        controller.refresh(false, false).identify.is_empty(),
        "the first sighting of a playthrough learns nothing"
    );

    write_save_with(dir.path(), "slot_00", &flags_save(&[0xa1]), BASE + 1_000);
    let shown = controller.refresh(true, false);
    assert_eq!(shown.identify.len(), 1, "{:?}", shown.identify);
    assert_eq!(shown.learned_count, 0);
    let question = shown.identify[0].clone();
    assert_eq!(question.id, "0x00000000000000A1");
    assert_eq!(question.pick, 1.0);
    assert_eq!(question.flags, vec!["0x00000000000000A1".to_string()]);
    let ids: Vec<&str> = question
        .candidates
        .iter()
        .map(|candidate| candidate.id.as_str())
        .collect();
    assert_eq!(
        ids,
        vec![
            "gold_skulltulas.001",
            "gold_skulltulas.002",
            "gold_skulltulas.003"
        ]
    );
    assert!(question.at.is_some(), "the question is stamped");

    assert!(
        !controller
            .answer_identify(&question.id, &[])
            .expect("wrong count"),
        "an answer must name as many spots as there are flags"
    );
    assert!(controller
        .answer_identify(&question.id, &["gold_skulltulas.002".to_string()])
        .expect("answer"));
    let learned = &controller.settings().data.learned;
    assert_eq!(learned.len(), 1);
    assert_eq!(learned[0].items, vec!["gold_skulltulas.002".to_string()]);
    assert_eq!(learned[0].flags, vec!["0x00000000000000A1".to_string()]);
    assert!(learned[0].at.as_deref().is_some_and(|at| at.len() == 24));
    assert!(learned[0].area.is_none());

    let answered = controller.refresh(false, false);
    assert!(answered.identify.is_empty());
    assert_eq!(answered.learned_count, 1);
    assert!(
        !controller
            .answer_identify(&question.id, &["gold_skulltulas.001".to_string()])
            .expect("answered twice"),
        "a closed question cannot be answered again"
    );
}

#[test]
fn an_open_question_is_not_asked_twice_and_answering_narrows_the_others() {
    let dir = TempDir::new("controller-identify-open");
    write_save_with(dir.path(), "slot_00", &flags_save(&[]), BASE);
    let mut settings = store(dir.path(), Some(dir.path()));
    seed_question(
        &mut settings,
        "0x00000000000000A1",
        &["gold_skulltulas.001"],
    );
    seed_question(
        &mut settings,
        "open",
        &["gold_skulltulas.001", "gold_skulltulas.002"],
    );
    let mut controller = Controller::with_roots(settings, roots_at(dir.path()), tracker());
    controller.start().expect("start");
    controller.stop();
    controller.refresh(false, false);

    write_save_with(dir.path(), "slot_00", &flags_save(&[0xa1]), BASE + 1_000);
    let shown = controller.refresh(true, false);
    let ids: Vec<&str> = shown
        .identify
        .iter()
        .map(|question| question.id.as_str())
        .collect();
    assert_eq!(ids, vec!["0x00000000000000A1", "open"], "{ids:?}");

    assert!(controller
        .answer_identify("open", &["gold_skulltulas.002".to_string()])
        .expect("answer open"));
    let remaining = &controller.settings().data.pending_identify;
    assert_eq!(remaining.len(), 1);
    let candidates: Vec<&str> = remaining[0]
        .candidates
        .iter()
        .map(|candidate| candidate.id.as_str())
        .collect();
    assert_eq!(candidates, vec!["gold_skulltulas.001"]);

    controller
        .skip_identify("0x00000000000000A1")
        .expect("skip");
    assert!(controller.settings().data.pending_identify.is_empty());
    assert!(controller.refresh(false, false).identify.is_empty());
    assert_eq!(controller.settings().data.learned.len(), 1);
}

#[test]
fn collecting_a_whole_group_learns_it_without_asking_and_forgetting_undoes_it() {
    let dir = TempDir::new("controller-identify-auto");
    write_save_with(dir.path(), "slot_00", &flags_save(&[]), BASE);
    let mut controller = Controller::with_roots(
        store(dir.path(), Some(dir.path())),
        roots_at(dir.path()),
        tracker(),
    );
    controller.start().expect("start");
    controller.stop();
    controller.refresh(false, false);

    write_save_with(
        dir.path(),
        "slot_00",
        &flags_save(&[0xa1, 0xa2, 0xa3]),
        BASE + 1_000,
    );
    let shown = controller.refresh(true, false);
    assert!(
        shown.identify.is_empty(),
        "no question once the group is whole"
    );
    assert_eq!(shown.learned_count, 1);
    let learned = &controller.settings().data.learned;
    assert_eq!(learned[0].flags.len(), 3);
    assert_eq!(learned[0].items.len(), 3);
    assert!(learned[0].at.is_some());
    assert!(learned[0].area.is_none());

    controller
        .forget_identification("gold_skulltulas.002")
        .expect("forget");
    assert!(controller.settings().data.learned.is_empty());
    assert_eq!(controller.refresh(false, false).learned_count, 0);
}

#[test]
fn only_the_watcher_guesses_and_a_save_that_lost_flags_is_not_compared() {
    let dir = TempDir::new("controller-identify-gate");
    write_save_with(dir.path(), "slot_00", &flags_save(&[]), BASE);
    let mut manual = Controller::with_roots(
        store(dir.path(), Some(dir.path())),
        roots_at(dir.path()),
        tracker(),
    );
    manual.start().expect("start");
    manual.stop();
    manual.refresh(false, false);
    write_save_with(dir.path(), "slot_00", &flags_save(&[0xa1]), BASE + 1_000);
    let forced = manual.refresh(false, true);
    assert!(forced.reread);
    assert!(
        forced.identify.is_empty(),
        "only the watcher compares two playthroughs"
    );
    assert_eq!(forced.learned_count, 0);

    let other = TempDir::new("controller-identify-lost");
    write_save_with(
        other.path(),
        "slot_00",
        &flags_save(&[0xa1, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6]),
        BASE,
    );
    let mut lost = Controller::with_roots(
        store(other.path(), Some(other.path())),
        roots_at(other.path()),
        tracker(),
    );
    lost.start().expect("start");
    lost.stop();
    lost.refresh(false, false);
    write_save_with(other.path(), "slot_00", &flags_save(&[0xa6]), BASE + 1_000);
    let reloaded = lost.refresh(true, false);
    assert!(
        reloaded.identify.is_empty(),
        "a save that lost more than three flags is another playthrough"
    );
    assert_eq!(reloaded.learned_count, 0);
}

#[test]
fn export_writes_answered_spots_into_the_mapping_file() {
    let dir = TempDir::new("controller-identify-export");
    let mut settings = store(dir.path(), None);
    settings
        .update(|data| {
            data.learned = vec![
                LearnedGroup {
                    flags: vec!["0x00000000000000A1".to_string()],
                    items: vec!["gold_skulltulas.001".to_string()],
                    at: Some("2026-11-29T10:11:12.000Z".to_string()),
                    area: None,
                },
                LearnedGroup {
                    flags: vec!["0x00000000000000A2".to_string()],
                    items: vec!["gold_skulltulas.002".to_string()],
                    at: None,
                    area: Some("Death Mountain".to_string()),
                },
                LearnedGroup {
                    flags: vec!["0x00000000000000A3".to_string()],
                    items: vec![
                        "gold_skulltulas.001".to_string(),
                        "gold_skulltulas.003".to_string(),
                    ],
                    at: None,
                    area: None,
                },
            ];
        })
        .expect("seed learned");
    let mut controller = Controller::with_roots(settings, roots_at(dir.path()), tracker());
    let app = dir.path().join("app");
    fs::create_dir_all(app.join("data")).expect("app data");
    let file = app.join("data").join("save-mapping.json");
    fs::write(
        &file,
        r#"{"entries":{"gold_skulltulas.001":{"label":"Skulltula one","confidence":"likely"}},"derived":{}}"#,
    )
    .expect("seed mapping");

    assert_eq!(
        controller.export_learned(&app).expect("export"),
        "Wrote 2 identified spots into data/save-mapping.json"
    );
    let text = fs::read_to_string(&file).expect("read mapping");
    assert!(text.ends_with("\n"));
    let mapping: serde_json::Value = serde_json::from_str(&text).expect("mapping json");
    let entries = mapping["entries"].as_object().expect("entries");
    assert_eq!(entries.len(), 2, "only exact answers are exported");
    assert_eq!(entries["gold_skulltulas.001"]["label"], "Skulltula one");
    assert_eq!(entries["gold_skulltulas.001"]["confidence"], "confirmed");
    assert_eq!(
        entries["gold_skulltulas.001"]["detect"]["b64"],
        "0x00000000000000A1"
    );
    assert_eq!(
        entries["gold_skulltulas.001"]["evidence"],
        "Identified in the tracker on 2026-11-29: collecting it set 64-bit flag 0x00000000000000A1"
    );
    assert_eq!(
        entries["gold_skulltulas.002"]["label"],
        "gold_skulltulas.002"
    );
    assert_eq!(entries["gold_skulltulas.002"]["confidence"], "likely");
    assert_eq!(
        entries["gold_skulltulas.002"]["evidence"],
        "Recognised in the tracker from the area (Death Mountain): collecting it set 64-bit flag 0x00000000000000A2"
    );

    controller
        .forget_identification("gold_skulltulas.002")
        .expect("forget");
    assert_eq!(
        controller.export_learned(&app).expect("export again"),
        "Wrote 1 identified spot into data/save-mapping.json"
    );
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&file).expect("read mapping")).expect("json");
    assert_eq!(mapping["entries"].as_object().expect("entries").len(), 2);
}

#[test]
fn save_folders_are_listed_once_per_program_and_only_detected_ones_open() {
    let dir = TempDir::new("controller-detected");
    let triforce = play_program(dir.path(), "Triforce", DAD, "slot_02", BASE + 2_000);
    let hookshot = play_program(dir.path(), "Hookshot", SON, "slot_00", BASE + 1_000);
    let mut controller = Controller::with_roots(
        store(dir.path(), Some(&triforce)),
        roots_at(dir.path()),
        tracker(),
    );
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
