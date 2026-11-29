mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

use app::watcher::{signature, spawn, SaveWatcher};
use common::TempDir;
use gamedata::saves::list_slots;

fn write_slot(dir: &TempDir, slot: &str, millis: u64) -> PathBuf {
    let slot_dir = dir.path().join(slot);
    fs::create_dir_all(&slot_dir).expect("slot dir");
    let progress = slot_dir.join("progress.sav");
    fs::write(&progress, b"0").expect("write progress");
    set_mtime(&progress, millis);
    progress
}

fn set_mtime(path: &Path, millis: u64) {
    let file = fs::OpenOptions::new()
        .write(true)
        .open(path)
        .expect("open slot");
    file.set_modified(UNIX_EPOCH + Duration::from_millis(millis))
        .expect("set mtime");
}

fn mtime_of(dir: &TempDir) -> Option<f64> {
    list_slots(dir.path()).first().map(|slot| slot.mtime_ms)
}

#[test]
fn the_signature_follows_the_slot_mtime() {
    let dir = TempDir::new("watcher-signature");
    write_slot(&dir, "slot_00", 1_700_000_000_000);
    let first = signature(&list_slots(dir.path()));
    assert!(first.starts_with("slot_00:"), "{first}");
    assert!(first.ends_with(':'), "{first}");

    write_slot(&dir, "slot_00", 1_700_000_060_000);
    let second = signature(&list_slots(dir.path()));
    assert_ne!(second, first);
    assert!(second.starts_with("slot_00:"), "{second}");
}

#[test]
fn a_change_fires_once_after_the_quiet_period() {
    let dir = TempDir::new("watcher-quiet");
    let progress = write_slot(&dir, "slot_00", 1_700_000_000_000);
    let debounce = Duration::from_millis(750);
    let poll = Duration::from_millis(3000);

    let mut watcher = SaveWatcher::new(dir.path(), debounce, poll);
    watcher.start();
    let base = Instant::now();
    assert!(!watcher.poll_once(base), "nothing changed yet");

    set_mtime(&progress, 1_700_000_060_000);
    assert!(
        !watcher.poll_once(base + poll),
        "detection only arms the timer"
    );
    assert!(!watcher.poll_once(base + poll + debounce - Duration::from_millis(1)));
    assert!(
        watcher.poll_once(base + poll + debounce),
        "quiet period elapsed"
    );
    assert!(
        !watcher.poll_once(base + poll + debounce + poll),
        "one fire per change"
    );
}

#[test]
fn a_write_on_disk_reaches_the_callback() {
    let dir = TempDir::new("watcher-spawn");
    let progress = write_slot(&dir, "slot_00", 1_700_000_000_000);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let hole = Arc::clone(&seen);
    let path = dir.path().to_path_buf();

    let handle = spawn(
        path.clone(),
        Duration::from_millis(20),
        Duration::from_millis(40),
        move || {
            let mtime = list_slots(&path).first().map(|slot| slot.mtime_ms);
            hole.lock().expect("lock").push(mtime);
        },
    );

    set_mtime(&progress, 1_700_000_120_000);
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline && seen.lock().expect("lock").is_empty() {
        thread::sleep(Duration::from_millis(10));
    }
    handle.stop();

    let seen = seen.lock().expect("lock");
    let fired = seen.first().copied().flatten().expect("callback fired");
    assert!(
        (fired - 1_700_000_120_000.0).abs() < 1.0,
        "callback saw {fired}"
    );
}

#[test]
fn stopping_ends_the_loop() {
    let dir = TempDir::new("watcher-stop");
    let progress = write_slot(&dir, "slot_00", 1_700_000_000_000);
    let count = Arc::new(AtomicUsize::new(0));
    let hole = Arc::clone(&count);
    let path = dir.path().to_path_buf();

    let handle = spawn(
        path,
        Duration::from_millis(10),
        Duration::from_millis(20),
        move || {
            hole.fetch_add(1, Ordering::Relaxed);
        },
    );
    let started = Instant::now();
    handle.stop();
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "stop took {:?}",
        started.elapsed()
    );

    set_mtime(&progress, 1_700_000_120_000);
    thread::sleep(Duration::from_millis(120));
    assert_eq!(count.load(Ordering::Relaxed), 0, "no fire after stop");
    assert!(mtime_of(&dir).is_some());
}
