use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use gamedata::saves::{list_slots, SlotInfo};

pub const DEBOUNCE_MS: u64 = 750;
pub const POLL_MS: u64 = 3000;

pub fn signature(slots: &[SlotInfo]) -> String {
    slots
        .iter()
        .map(|slot| {
            let saved = slot
                .saved_at_ms()
                .map(|millis| millis.to_string())
                .unwrap_or_default();
            format!("{}:{}:{}", slot.name, slot.mtime_ms, saved)
        })
        .collect::<Vec<_>>()
        .join("|")
}

pub struct SaveWatcher {
    dir: PathBuf,
    debounce: Duration,
    poll: Duration,
    last: String,
    read_at: Instant,
    pending: Option<Instant>,
}

impl SaveWatcher {
    pub fn new(dir: impl Into<PathBuf>, debounce: Duration, poll: Duration) -> Self {
        Self {
            dir: dir.into(),
            debounce,
            poll,
            last: String::new(),
            read_at: Instant::now(),
            pending: None,
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn signature(&self) -> String {
        signature(&list_slots(&self.dir))
    }

    pub fn start(&mut self) {
        self.last = self.signature();
        self.read_at = Instant::now();
        self.pending = None;
    }

    pub fn poll_once(&mut self, now: Instant) -> bool {
        if let Some(since) = self.pending {
            if now.saturating_duration_since(since) < self.debounce {
                return false;
            }
            self.pending = None;
            self.last = self.signature();
            return true;
        }
        if now.saturating_duration_since(self.read_at) < self.poll {
            return false;
        }
        self.read_at = now;
        if self.signature() == self.last {
            return false;
        }
        self.pending = Some(now);
        false
    }
}

pub struct WatchHandle {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl WatchHandle {
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub fn spawn(
    dir: impl Into<PathBuf>,
    debounce: Duration,
    poll: Duration,
    on_change: impl Fn() + Send + 'static,
) -> WatchHandle {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    let dir = dir.into();
    let slice = poll.min(debounce).max(Duration::from_millis(10));
    let (armed, ready) = mpsc::channel::<()>();
    let thread = thread::spawn(move || {
        let mut watcher = SaveWatcher::new(dir, debounce, poll);
        watcher.start();
        let _ = armed.send(());
        while !flag.load(Ordering::Relaxed) {
            if watcher.poll_once(Instant::now()) && !flag.load(Ordering::Relaxed) {
                on_change();
            }
            thread::sleep(slice);
        }
    });
    let _ = ready.recv();
    WatchHandle {
        stop,
        thread: Some(thread),
    }
}
