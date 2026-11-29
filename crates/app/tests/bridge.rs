mod common;

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use app::bridge::{serve, Backend};
use app::settings::SettingsStore;
use app::Controller;
use common::TempDir;
use gamedata::murmur3::murmur3_str;
use gamedata::parser::MAGIC;
use gamedata::saves::Roots;
use htcore::{ChecklistFile, MappingFile, Tracker};
use serde_json::{json, Value};

const BASE: u64 = 1_700_000_000_000;
const SLOT: &str = "slot_00";

fn tracker() -> Tracker {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let checklist: ChecklistFile =
        serde_json::from_str(&fs::read_to_string(root.join("data/checklist.json")).expect("data"))
            .expect("checklist");
    let mapping: MappingFile = serde_json::from_str(
        &fs::read_to_string(root.join("data/save-mapping.json")).expect("mapping data"),
    )
    .expect("mapping");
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

fn backend(dir: &TempDir, version: &str) -> Backend {
    let mut controller = Controller::with_roots(
        store(dir.path(), Some(dir.path())),
        roots_at(dir.path()),
        tracker(),
    );
    controller
        .use_folder(Some(dir.path()), true)
        .expect("open folder");
    Backend::new(controller, None, version, &logs(dir))
}

fn logs(dir: &TempDir) -> String {
    dir.path().join("logs").to_string_lossy().into_owned()
}

fn slot_dir(dir: &TempDir) {
    write_save(dir.path(), SLOT, BASE);
}

struct Failing(ErrorKind);

impl io::Write for Failing {
    fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
        Err(io::Error::new(self.0, "write failed"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn the_bridge_reports_loading_before_the_first_refresh() {
    let dir = TempDir::new("bridge-loading");
    let mut backend = backend(&dir, "2.0.7");
    let state = backend.call("state:get", &[]).expect("state");
    assert_eq!(state["status"], json!("loading"));
    assert_eq!(state["version"], json!("2.0.7"));
    assert_eq!(state["changeLog"]["dir"], json!(logs(&dir)));
    assert_eq!(state["categories"], json!([]));
}

#[test]
fn unknown_channels_are_reported_as_unavailable() {
    let dir = TempDir::new("bridge-unknown");
    let mut backend = backend(&dir, "2.0.7");
    let error = backend.call("lan:start", &[]).expect_err("unavailable");
    assert_eq!(error.code(), "unavailable");
    assert!(error.message().contains("lan:start"));
    let error = backend.call("identify:export", &[]).expect_err("dev only");
    assert_eq!(error.code(), "unavailable");
}

#[test]
fn bad_arguments_are_rejected_without_touching_settings() {
    let dir = TempDir::new("bridge-args");
    let mut backend = backend(&dir, "2.0.7");
    assert_eq!(
        backend.call("prefs:set", &[]).expect_err("no args").code(),
        "bad-request"
    );
    assert_eq!(
        backend
            .call("locale:set", &[json!("klingon")])
            .expect_err("unknown locale")
            .code(),
        "bad-request"
    );
    assert_eq!(
        backend
            .call("folder:select", &[json!("")])
            .expect_err("empty folder")
            .code(),
        "bad-request"
    );
}

#[test]
fn picking_a_folder_answers_with_state_and_ignores_a_bad_argument() {
    let dir = TempDir::new("bridge-pick");
    let mut backend = backend(&dir, "2.0.7");
    for args in [vec![], vec![json!("relative/dir")], vec![json!(5)]] {
        let state = backend.call("folder:pick", &args).expect("state");
        assert!(state.is_object(), "{args:?} should answer with state");
    }
    let empty = dir.path().join("no-saves");
    fs::create_dir_all(&empty).expect("mkdir");
    let state = backend
        .call("folder:pick", &[json!(empty.to_string_lossy())])
        .expect("picked");
    assert!(state.is_object());
}

#[test]
fn the_locale_is_written_to_settings() {
    let dir = TempDir::new("bridge-locale");
    let mut backend = backend(&dir, "2.0.7");
    backend
        .call("locale:set", &[json!("pt-BR")])
        .expect("locale");
    let text = fs::read_to_string(dir.path().join("settings.json")).expect("settings");
    assert!(text.contains("pt-BR"));
    let prefs = backend.call("prefs:get", &[]).expect("prefs");
    assert!(prefs.is_object());
}

#[test]
fn serve_answers_every_request_in_order_with_its_id() {
    let dir = TempDir::new("bridge-serve");
    let mut backend = backend(&dir, "2.0.7");
    let requests =
        "{\"id\":1,\"channel\":\"prefs:get\"}\n\n{\"id\":2,\"channel\":\"snapshot:list\"}\n";
    let mut out = Vec::new();
    serve(&mut backend, requests.as_bytes(), &mut out).expect("serve");
    let text = String::from_utf8(out).expect("utf8");
    let lines: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).expect("reply json"))
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["id"], json!(1));
    assert!(lines[0]["ok"].is_object());
    assert_eq!(lines[1]["id"], json!(2));
    assert_eq!(lines[1]["error"]["code"], json!("unavailable"));
}

#[test]
fn a_closed_output_pipe_ends_the_bridge_cleanly() {
    let dir = TempDir::new("bridge-pipe");
    let mut backend = backend(&dir, "2.0.7");
    let requests = "{\"id\":1,\"channel\":\"prefs:get\"}\n";
    let closed = serve(
        &mut backend,
        requests.as_bytes(),
        &mut Failing(ErrorKind::BrokenPipe),
    );
    assert!(closed.is_ok());
    let broken = serve(
        &mut backend,
        requests.as_bytes(),
        &mut Failing(ErrorKind::WriteZero),
    );
    assert_eq!(
        broken.expect_err("write error").kind(),
        ErrorKind::WriteZero
    );
}

#[test]
fn progress_refresh_loads_the_save_into_categories() {
    let dir = TempDir::new("bridge-refresh");
    slot_dir(&dir);
    let mut backend = backend(&dir, "2.0.7");
    let value = backend.call("progress:refresh", &[]).expect("refresh");
    assert_eq!(value["status"], json!("ok"));
    assert_eq!(value["activeSlot"], json!(SLOT));
    assert_eq!(value["slots"][0]["name"], json!(SLOT));
    assert!(!value["categories"]
        .as_array()
        .expect("categories")
        .is_empty());
}

#[test]
fn a_mutating_call_pushes_the_state_event_after_its_reply() {
    let dir = TempDir::new("bridge-push");
    let mut backend = backend(&dir, "2.0.7");
    let request = app::bridge::Request {
        id: json!("push"),
        channel: "dev:set".to_string(),
        args: vec![json!(true)],
    };
    let lines = backend.lines(&request);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["id"], json!("push"));
    assert_eq!(lines[1]["event"], json!("state"));
    assert_eq!(lines[1]["payload"]["devPanel"], json!(true));
}
