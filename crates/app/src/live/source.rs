use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use gamedata::parser::{GameDataFile, Value};
use gamedata::saves::REKARINA_EXE;
use model::state::{LiveInfo, LiveStatus};
use model::tracker::Placeholder;

use super::mem::{find_processes, memory_access, open_process, GameProcess, OpenError};
use super::nx2saria::{tracker_api_settings, ApiRead, ApiSettings, Session, NX2SARIA_PORT};
use super::player::{LivePlayer, PlayerReader, PlayerStage};
use super::rekarina::{
    read_rekarina_tables, RekarinaTables, REKARINA_MAIN_BASE, REKARINA_MIN_ADDRESS,
};
use super::tables::{
    build_live, fingerprint, locate, read_tables, sweep_ranges, Agreement, AgreementKind, LiveRead,
    LiveTables, GUEST_BASE,
};

pub const TICK_MS: u64 = 500;
pub const PLAYER_TICK_MS: u64 = 50;
const FIND_EVERY_MS: u64 = 3000;
const DEFAULT_HINTS: [u64; 3] = [0x1010_99f4_f418, 0x1010_7eea_f418, 0x1010_8bda_f418];
const HEAP_LO: u64 = 0x1010_0000_0000;
const HEAP_HI: u64 = 0x1011_c000_0000;
const HINT_WINDOW: u64 = 4 << 20;
const SWEEP_WINDOW: u64 = 64 << 20;
const SWEEP_STEP: u64 = SWEEP_WINDOW * 2 - (8 << 20);
const SWEEP_PAUSE_MS: u64 = 10_000;

pub const NATIVE_EXES: [&str; 9] = [
    "Triforce.exe",
    "hookshot.exe",
    "HeyListen.exe",
    "Longshot.exe",
    "nx2navi.exe",
    "relink-game.exe",
    "ocarina-reborn-game.exe",
    "ocarina-reborn.exe",
    "OcarinaReborn.exe",
];
pub const EMULATOR_EXES: [&str; 2] = ["fritchii.exe", "lichii.exe"];

const CONNECT_DETAIL: &str = "Couldn't connect to the game: {error}";
const UNAVAILABLE_DETAIL: &str = "Reading game memory is not available on this system.";
const WAITING_DETAIL: &str = "Waiting for a save to compare with.";
const NOT_FOUND_DETAIL: &str = "Couldn't find the progress tables yet. Load your file in the game.";
const MISMATCH_DETAIL: &str = "The game is running, but its progress doesn't match your latest save ({percent}% of flags, {missing} collected objects missing). On the title screen, or a different file?";

const NX2SARIA_GAME_EXE: &str = "ocarina.exe";
const API_OFF_DETAIL: &str = "NX2Saria is running with its tracker API off. Set tracker_api = 1 in nx2saria.ini and restart the game.";
const API_PORT_DETAIL: &str = "NX2Saria is running, but its tracker API doesn't answer on port {port}. If you just turned it on, restart the game.";
const API_VERSION_DETAIL: &str =
    "NX2Saria's tracker API doesn't read this game version's progress.";

#[derive(Clone, Debug, Default)]
pub struct LiveOptions {
    pub hints: Vec<String>,
    pub watch_ints: BTreeSet<u32>,
    pub permanent_flags: BTreeSet<u32>,
}

#[derive(Clone, Debug)]
pub struct LiveSnapshot {
    pub data: GameDataFile,
    pub at_ms: u64,
    pub resettable: BTreeSet<u64>,
    pub resettable_known: bool,
}

#[derive(Clone, Debug)]
pub enum LiveEvent {
    Game {
        exe: Option<String>,
        save_dir: Option<String>,
    },
    Status(LiveInfo),
    Snapshot(Option<LiveSnapshot>),
    Player(Option<LivePlayer>),
    Hint(String),
    Stage(String),
    Error(String),
}

pub enum LiveCommand {
    Reference(Option<GameDataFile>),
    Refresh,
    Stop,
}

pub struct LiveHandle {
    commands: Sender<LiveCommand>,
}

impl LiveHandle {
    pub fn set_reference(&self, reference: Option<GameDataFile>) {
        self.commands.send(LiveCommand::Reference(reference)).ok();
    }

    pub fn refresh(&self) {
        self.commands.send(LiveCommand::Refresh).ok();
    }

    pub fn stop(&self) {
        self.commands.send(LiveCommand::Stop).ok();
    }
}

pub fn spawn(options: LiveOptions) -> (LiveHandle, Receiver<LiveEvent>) {
    let (event_tx, event_rx) = mpsc::channel();
    let (command_tx, command_rx) = mpsc::channel();
    let reader = LiveReader::new(options, event_tx, command_rx);
    std::thread::Builder::new()
        .name("live".to_string())
        .spawn(move || reader.run())
        .expect("the live reader thread could not start");
    (
        LiveHandle {
            commands: command_tx,
        },
        event_rx,
    )
}

struct Sweep {
    ranges: Vec<(u64, u64)>,
    i: usize,
    at: u64,
}

struct LiveReader {
    options: LiveOptions,
    info: LiveInfo,
    memory: bool,
    mem: Option<Box<dyn GameProcess>>,
    api: Option<Session>,
    api_port: u16,
    api_misses: u32,
    tables: Option<LiveTables>,
    rekarina_tables: Option<RekarinaTables>,
    reference: Option<GameDataFile>,
    snapshot: Option<LiveSnapshot>,
    emulator: bool,
    rekarina: bool,
    last_find: u64,
    last_print: Option<String>,
    sweep: Option<Sweep>,
    sweep_paused_until: u64,
    keys_at_find: Option<BTreeSet<u64>>,
    flags_at_find: Option<BTreeSet<u32>>,
    stale: BTreeSet<u64>,
    player_reader: Option<PlayerReader>,
    player_now: Option<LivePlayer>,
    player_stage: Option<PlayerStage>,
    next_tick: u64,
    stopped: bool,
    events: Sender<LiveEvent>,
    commands: Receiver<LiveCommand>,
}

impl LiveReader {
    fn new(
        options: LiveOptions,
        events: Sender<LiveEvent>,
        commands: Receiver<LiveCommand>,
    ) -> Self {
        LiveReader {
            options,
            info: info_of(LiveStatus::Off),
            memory: false,
            mem: None,
            api: None,
            api_port: NX2SARIA_PORT,
            api_misses: 0,
            tables: None,
            rekarina_tables: None,
            reference: None,
            snapshot: None,
            emulator: false,
            rekarina: false,
            last_find: 0,
            last_print: None,
            sweep: None,
            sweep_paused_until: 0,
            keys_at_find: None,
            flags_at_find: None,
            stale: BTreeSet::new(),
            player_reader: None,
            player_now: None,
            player_stage: None,
            next_tick: 0,
            stopped: false,
            events,
            commands,
        }
    }

    fn run(mut self) {
        self.memory = memory_access();
        self.set(info_of(LiveStatus::NoGame));
        self.next_tick = now();
        loop {
            match self
                .commands
                .recv_timeout(Duration::from_millis(PLAYER_TICK_MS))
            {
                Ok(command) => {
                    self.command(command);
                    while let Ok(command) = self.commands.try_recv() {
                        self.command(command);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if self.stopped {
                break;
            }
            if now() >= self.next_tick {
                self.tick();
                self.next_tick = now() + TICK_MS;
            } else {
                self.player_tick();
            }
        }
        self.detach();
        self.set(info_of(LiveStatus::Off));
    }

    fn command(&mut self, command: LiveCommand) {
        match command {
            LiveCommand::Reference(reference) => self.set_reference(reference),
            LiveCommand::Refresh => {
                self.last_find = 0;
                self.sweep_paused_until = 0;
                self.tick();
            }
            LiveCommand::Stop => self.stopped = true,
        }
    }

    fn set_reference(&mut self, reference: Option<GameDataFile>) {
        self.last_print = None;
        let clearing = reference.is_none();
        self.reference = reference;
        if clearing {
            self.clear_snapshot();
        }
    }

    fn tick(&mut self) {
        if let Err(error) = self.step() {
            self.detach();
            let seen = self
                .info
                .detail_values
                .as_ref()
                .and_then(|v| v.get("error"))
                .cloned();
            if seen != Some(Placeholder::Text(error.clone())) {
                self.events.send(LiveEvent::Error(error.clone())).ok();
            }
            let mut values = HashMap::new();
            values.insert("error".to_string(), Placeholder::Text(error));
            let mut info = info_of(LiveStatus::NoGame);
            info.detail = Some(CONNECT_DETAIL.to_string());
            info.detail_values = Some(values);
            self.set(info);
        }
    }

    fn step(&mut self) -> Result<(), String> {
        if self.api.as_ref().is_some_and(|api| !api.alive()) {
            self.detach();
            self.set(info_of(LiveStatus::NoGame));
        }
        if self.api.is_some() {
            return self.api_step();
        }
        if self.mem.as_ref().is_some_and(|mem| !mem.alive()) {
            self.detach();
            self.set(info_of(LiveStatus::NoGame));
        }
        if self.mem.is_none() {
            if now().saturating_sub(self.last_find) < FIND_EVERY_MS {
                return Ok(());
            }
            self.last_find = now();
            if let Some(api) = Session::open(self.api_port) {
                self.api = Some(api);
                self.api_misses = 0;
                let save_dir = self.api.as_ref().and_then(|api| api.save_dir());
                self.events
                    .send(LiveEvent::Game {
                        exe: None,
                        save_dir: save_dir.map(str::to_string),
                    })
                    .ok();
                return self.api_step();
            }
            if let Some(info) = self.nx2saria_without_api() {
                self.set(info);
                return Ok(());
            }
            if !self.memory {
                let mut info = info_of(LiveStatus::Unavailable);
                info.detail = Some(UNAVAILABLE_DETAIL.to_string());
                self.set(info);
                return Ok(());
            }
            let Some((pid, emulator, rekarina)) = find_game() else {
                self.set(info_of(LiveStatus::NoGame));
                return Ok(());
            };
            match open_process(pid) {
                Ok(mem) => {
                    self.emulator = emulator;
                    self.rekarina = rekarina;
                    self.mem = Some(mem);
                    let exe = self.mem.as_ref().and_then(|mem| mem.image_path());
                    self.events
                        .send(LiveEvent::Game {
                            exe,
                            save_dir: None,
                        })
                        .ok();
                }
                Err(OpenError::Unavailable) => {
                    let mut info = info_of(LiveStatus::Unavailable);
                    info.detail = Some(UNAVAILABLE_DETAIL.to_string());
                    self.set(info);
                    return Ok(());
                }
                Err(OpenError::Failed(message)) => return Err(message),
            }
            if !self.emulator {
                self.player_reader = Some(if self.rekarina {
                    PlayerReader::new(0).with_layout(REKARINA_MAIN_BASE, REKARINA_MIN_ADDRESS)
                } else {
                    PlayerReader::new(GUEST_BASE)
                });
            }
        }
        if self.mem.is_none() {
            return Ok(());
        }
        if self
            .player_reader
            .as_ref()
            .is_none_or(|r| !r.module_found())
        {
            self.read_player();
        }
        if self.reference.is_none() {
            let mut info = info_of(LiveStatus::Searching);
            info.detail = Some(WAITING_DETAIL.to_string());
            self.set(info);
            return Ok(());
        }
        if self.rekarina {
            if !self.read_rekarina() {
                return Ok(());
            }
        } else if self.tables.is_none() && !self.find() {
            return Ok(());
        }
        self.read_tables();
        Ok(())
    }

    fn read_rekarina(&mut self) -> bool {
        let Some(mem) = self.mem.take() else {
            return false;
        };
        let Some(reference) = self.reference.take() else {
            self.mem = Some(mem);
            return false;
        };
        let previous = self.rekarina_tables.take();
        let found = read_rekarina_tables(&*mem, &reference, previous.as_ref());
        self.mem = Some(mem);
        self.reference = Some(reference);
        match found {
            Some(found) => {
                self.tables = Some(found.tables.clone());
                self.rekarina_tables = Some(found);
                true
            }
            None => {
                self.tables = None;
                self.rekarina_tables = None;
                self.last_print = None;
                let mut info = info_of(LiveStatus::Waiting);
                info.detail = Some(NOT_FOUND_DETAIL.to_string());
                self.set(info);
                false
            }
        }
    }

    fn api_step(&mut self) -> Result<(), String> {
        let Some(mut api) = self.api.take() else {
            return Ok(());
        };
        let read = match api.player() {
            Err(error) => Err(error.message),
            Ok(player) => {
                if let Some(player) = player {
                    self.set_player(player);
                }
                match self.reference.take() {
                    Some(reference) => {
                        let read = api.read(&reference, &self.options.watch_ints);
                        self.reference = Some(reference);
                        read.map(Some).map_err(|error| error.message)
                    }
                    None => Ok(None),
                }
            }
        };
        let read = match read {
            Ok(read) => read,
            Err(error) => {
                api.close();
                return Err(error);
            }
        };
        self.api = Some(api);
        let Some(read) = read else {
            let mut info = info_of(LiveStatus::Searching);
            info.detail = Some(WAITING_DETAIL.to_string());
            self.set(info);
            return Ok(());
        };
        match read {
            ApiRead::Unsupported => {
                let mut info = info_of(LiveStatus::Waiting);
                info.detail = Some(API_VERSION_DETAIL.to_string());
                self.set(info);
                Ok(())
            }
            ApiRead::Wait => {
                if self.info.status == LiveStatus::Live {
                    self.api_misses += 1;
                    if self.api_misses <= 6 {
                        return Ok(());
                    }
                }
                let mut info = info_of(LiveStatus::Waiting);
                info.detail = Some(NOT_FOUND_DETAIL.to_string());
                self.set(info);
                Ok(())
            }
            ApiRead::Live { print, read } => {
                self.api_misses = 0;
                if self.last_print.as_ref() == Some(&print) && self.info.status == LiveStatus::Live
                {
                    return Ok(());
                }
                self.publish(print, *read);
                Ok(())
            }
        }
    }

    fn nx2saria_without_api(&mut self) -> Option<LiveInfo> {
        let pid = *find_processes(NX2SARIA_GAME_EXE).first()?;
        let settings = if self.memory { api_settings(pid) } else { None };
        let mut info = info_of(LiveStatus::Unavailable);
        match settings {
            Some(settings) if settings.on => {
                if settings.port != self.api_port {
                    self.api_port = settings.port;
                    self.last_find = 0;
                }
                let mut values = HashMap::new();
                values.insert(
                    "port".to_string(),
                    Placeholder::Number(f64::from(settings.port)),
                );
                info.detail = Some(API_PORT_DETAIL.to_string());
                info.detail_values = Some(values);
            }
            _ => info.detail = Some(API_OFF_DETAIL.to_string()),
        }
        Some(info)
    }

    fn read_tables(&mut self) {
        let Some(mem) = self.mem.take() else {
            return;
        };
        let Some(reference) = self.reference.take() else {
            self.mem = Some(mem);
            return;
        };
        let Some(tables) = self.tables.take() else {
            self.mem = Some(mem);
            self.reference = Some(reference);
            return;
        };
        let Some(raw) = read_tables(&*mem, &tables) else {
            self.last_print = None;
            self.rekarina_tables = None;
            self.clear_snapshot();
            self.set(info_of(LiveStatus::Searching));
            self.mem = Some(mem);
            self.reference = Some(reference);
            return;
        };
        let print = fingerprint(&tables, &raw, &self.options.watch_ints);
        let live = build_live(
            &tables,
            &raw,
            &reference,
            Some(&self.options.permanent_flags),
        );
        self.mem = Some(mem);
        self.reference = Some(reference);
        self.tables = Some(tables);
        if self.last_print.as_ref() == Some(&print) && self.info.status == LiveStatus::Live {
            return;
        }
        self.publish(print, live);
    }

    fn publish(&mut self, print: String, live: LiveRead) {
        let LiveRead {
            data,
            agreement,
            resettable,
            resettable_known,
            missing,
            missing_flags,
            ..
        } = live;
        let behind: Vec<u64> = match (&self.tables, &self.keys_at_find) {
            (Some(_), Some(keys)) => missing
                .iter()
                .copied()
                .filter(|k| !keys.contains(k))
                .collect(),
            _ => Vec::new(),
        };
        let behind_flags: Vec<u32> = match (&self.tables, &self.flags_at_find) {
            (Some(_), Some(flags)) => missing_flags
                .iter()
                .copied()
                .filter(|h| !flags.contains(h))
                .collect(),
            _ => Vec::new(),
        };
        if !behind.is_empty() || !behind_flags.is_empty() {
            if let Some(tables) = self.tables.take() {
                self.events
                    .send(LiveEvent::Error(format!(
                        "Live tables at 0x{:x} lag behind the save ({} new keys, {} new flags missing); searching again.",
                        tables.b64.start,
                        behind.len(),
                        behind_flags.len()
                    )))
                    .ok();
                self.stale.insert(tables.b64.start);
            }
            self.last_print = None;
            self.clear_snapshot();
            self.set(info_of(LiveStatus::Searching));
            return;
        }
        if !super::tables::matches_reference(&agreement) {
            self.last_print = None;
            self.clear_snapshot();
            let (detail, values) = describe_mismatch(&agreement);
            let mut info = info_of(LiveStatus::Waiting);
            info.detail = Some(detail);
            info.detail_values = Some(values);
            self.set(info);
            return;
        }
        let was_live = self.info.status == LiveStatus::Live;
        self.set(info_of(LiveStatus::Live));
        if self.last_print.as_ref() == Some(&print) && was_live {
            return;
        }
        self.last_print = Some(print);
        let snapshot = LiveSnapshot {
            data,
            at_ms: now(),
            resettable,
            resettable_known,
        };
        self.snapshot = Some(snapshot.clone());
        self.events.send(LiveEvent::Snapshot(Some(snapshot))).ok();
    }

    fn find(&mut self) -> bool {
        if now() < self.sweep_paused_until {
            return false;
        }
        let Some(mem) = self.mem.take() else {
            return false;
        };
        let Some(reference) = self.reference.take() else {
            self.mem = Some(mem);
            return false;
        };
        let found = self.find_with(&*mem, &reference);
        self.mem = Some(mem);
        self.reference = Some(reference);
        match found {
            Some(tables) => {
                self.found(tables);
                true
            }
            None => false,
        }
    }

    fn find_with(&mut self, mem: &dyn GameProcess, reference: &GameDataFile) -> Option<LiveTables> {
        if self.sweep.is_none() {
            if self.info.status != LiveStatus::Waiting {
                self.set(info_of(LiveStatus::Searching));
            }
            let hints = hint_list(&self.options.hints);
            for hint in &hints {
                if let Some(tables) = locate(mem, reference, *hint, HINT_WINDOW, false) {
                    if !self.stale.contains(&tables.b64.start) {
                        return Some(tables);
                    }
                }
            }
            if !self.emulator {
                for hint in hints.iter().take(2) {
                    if let Some(tables) = locate(mem, reference, *hint, SWEEP_WINDOW, false) {
                        if !self.stale.contains(&tables.b64.start) {
                            return Some(tables);
                        }
                    }
                }
            }
            let ranges: Vec<(u64, u64)> = if self.emulator {
                sweep_ranges(&mem.regions())
            } else {
                let mut ranges = vec![(HEAP_LO, HEAP_HI)];
                ranges.extend(
                    sweep_ranges(&mem.regions())
                        .into_iter()
                        .filter(|(lo, hi)| *hi <= HEAP_LO || *lo >= HEAP_HI),
                );
                ranges
            };
            let at = ranges
                .first()
                .map_or(0, |r| r.0)
                .saturating_add(SWEEP_WINDOW);
            self.sweep = Some(Sweep { ranges, i: 0, at });
        }
        let at = self.sweep.as_ref().map_or(0, |s| s.at);
        let hi = self
            .sweep
            .as_ref()
            .and_then(|s| s.ranges.get(s.i))
            .map(|r| r.1);
        if let Some(hi) = hi {
            if let Some(tables) = locate(mem, reference, at, SWEEP_WINDOW, false) {
                if !self.stale.contains(&tables.b64.start) {
                    return Some(tables);
                }
            }
            if let Some(sweep) = self.sweep.as_mut() {
                sweep.at = sweep.at.saturating_add(SWEEP_STEP);
                if sweep.at.saturating_sub(SWEEP_WINDOW) >= hi {
                    sweep.i += 1;
                    if let Some(range) = sweep.ranges.get(sweep.i) {
                        sweep.at = range.0.saturating_add(SWEEP_WINDOW);
                    }
                }
            }
        }
        if self.sweep.as_ref().is_some_and(|s| s.i >= s.ranges.len()) {
            self.sweep = None;
            self.sweep_paused_until = now() + SWEEP_PAUSE_MS;
            let mut info = info_of(LiveStatus::Waiting);
            info.detail = Some(NOT_FOUND_DETAIL.to_string());
            self.set(info);
        }
        None
    }

    fn found(&mut self, tables: LiveTables) {
        let hint = format!("{:x}", tables.records[0].start);
        let base = tables.location.filter(|l| l.checked).map(|l| l.base);
        self.keys_at_find = self.reference.as_ref().map(|r| r.bool64.clone());
        self.flags_at_find = self.reference.as_ref().map(|r| {
            self.options
                .permanent_flags
                .iter()
                .copied()
                .filter(|h| r.entry(*h).map(|e| &e.value) == Some(&Value::Bool(true)))
                .collect()
        });
        self.sweep = None;
        self.tables = Some(tables);
        if let Some(reader) = self.player_reader.as_ref() {
            if let Some(base) = base {
                if base != reader.base() && reader.stage() != PlayerStage::Ok {
                    self.player_reader = Some(PlayerReader::new(base));
                    self.player_stage = None;
                }
            }
        }
        if self.options.hints.first() != Some(&hint) {
            let mut hints = vec![hint.clone()];
            hints.extend(self.options.hints.iter().filter(|h| **h != hint).cloned());
            hints.truncate(4);
            self.options.hints = hints;
            self.events.send(LiveEvent::Hint(hint)).ok();
        }
    }

    fn player_tick(&mut self) {
        if self.mem.as_ref().is_some_and(|mem| mem.alive())
            && self
                .player_reader
                .as_ref()
                .is_some_and(|r| r.module_found())
        {
            self.read_player();
        }
    }

    fn read_player(&mut self) {
        let now = now();
        let Some(mem) = self.mem.as_deref() else {
            return;
        };
        let Some(reader) = self.player_reader.as_mut() else {
            return;
        };
        let player = reader.read(mem, now);
        let stage = reader.stage();
        let line = if stage == PlayerStage::Scanning || Some(stage) == self.player_stage {
            None
        } else {
            let scan = if stage == PlayerStage::NoModule {
                format!("; {}", reader.scan_info())
            } else {
                String::new()
            };
            Some(format!(
                "Link's position: {} (guest base 0x{:x}{scan})",
                stage.as_str(),
                reader.base()
            ))
        };
        if line.is_some() {
            self.player_stage = Some(stage);
        }
        if let Some(line) = line {
            self.events.send(LiveEvent::Stage(line)).ok();
        }
        if let Some(player) = player {
            self.set_player(player);
        }
    }

    fn set_player(&mut self, player: LivePlayer) {
        let moved = self.player_now.as_ref().is_none_or(|prev| {
            prev.scene != player.scene
                || (prev.pos.x - player.pos.x).abs() > 0.05
                || (prev.pos.y - player.pos.y).abs() > 0.05
                || (prev.pos.z - player.pos.z).abs() > 0.05
                || (prev.pos.yaw - player.pos.yaw).abs() > 2.0
        });
        if !moved {
            return;
        }
        self.player_now = Some(player);
        self.events
            .send(LiveEvent::Player(self.player_now.clone()))
            .ok();
    }

    fn set(&mut self, info: LiveInfo) {
        let changed = info.status != self.info.status
            || info.detail != self.info.detail
            || info.detail_values != self.info.detail_values;
        self.info = info;
        if changed {
            self.events.send(LiveEvent::Status(self.info.clone())).ok();
        }
    }

    fn clear_snapshot(&mut self) {
        if self.snapshot.take().is_some() {
            self.events.send(LiveEvent::Snapshot(None)).ok();
        }
    }

    fn detach(&mut self) {
        self.mem = None;
        if let Some(mut api) = self.api.take() {
            api.close();
        }
        self.tables = None;
        self.rekarina = false;
        self.rekarina_tables = None;
        self.clear_snapshot();
        self.last_print = None;
        self.sweep = None;
        self.keys_at_find = None;
        self.flags_at_find = None;
        self.stale.clear();
        self.sweep_paused_until = 0;
        self.player_reader = None;
        self.player_stage = None;
        if self.player_now.take().is_some() {
            self.events.send(LiveEvent::Player(None)).ok();
        }
    }
}

fn hint_list(saved: &[String]) -> Vec<u64> {
    let mut out: Vec<u64> = Vec::new();
    for hint in saved
        .iter()
        .filter_map(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok())
        .chain(DEFAULT_HINTS)
    {
        if !out.contains(&hint) {
            out.push(hint);
        }
    }
    out
}

fn find_game() -> Option<(u32, bool, bool)> {
    let rekarina = std::iter::once((REKARINA_EXE, false, true));
    let native = NATIVE_EXES.iter().map(|image| (*image, false, false));
    let emulators = EMULATOR_EXES.iter().map(|image| (*image, true, false));
    for (image, emulator, rekarina) in rekarina.chain(native).chain(emulators) {
        let pids = find_processes(image);
        if pids.is_empty() {
            continue;
        }
        let pid = if pids.len() > 1 {
            largest(&pids)
        } else {
            pids[0]
        };
        return Some((pid, emulator, rekarina));
    }
    None
}

fn api_settings(pid: u32) -> Option<ApiSettings> {
    let process = open_process(pid).ok()?;
    let exe = process.image_path()?;
    drop(process);
    let mut dir = Path::new(&exe).parent()?;
    for _ in 0..2 {
        if let Ok(text) = std::fs::read_to_string(dir.join("nx2saria.ini")) {
            return Some(tracker_api_settings(&text));
        }
        dir = dir.parent()?;
    }
    None
}

fn largest(pids: &[u32]) -> u32 {
    let mut best = pids[0];
    let mut most: Option<u64> = None;
    for &pid in pids {
        let Ok(process) = open_process(pid) else {
            continue;
        };
        let size = process
            .regions()
            .iter()
            .fold(0u64, |sum, r| sum.saturating_add(r.size));
        if most.is_none_or(|m| size > m) {
            most = Some(size);
            best = pid;
        }
    }
    best
}

fn describe_mismatch(agreement: &[Agreement]) -> (String, HashMap<String, Placeholder>) {
    let flags = agreement
        .iter()
        .find(|a| a.kind == Some(AgreementKind::Bool));
    let keys = agreement
        .iter()
        .find(|a| a.kind == Some(AgreementKind::Bool64bitKey));
    let kept = flags.filter(|a| a.ref_true > 0).map_or(100.0, |a| {
        (100.0 * a.live_true_of_ref_true as f64 / a.ref_true as f64).round()
    });
    let missing = keys.map_or(0, |a| a.checked.saturating_sub(a.agree));
    let mut values = HashMap::new();
    values.insert("percent".to_string(), Placeholder::Number(kept));
    values.insert("missing".to_string(), Placeholder::Number(missing as f64));
    (MISMATCH_DETAIL.to_string(), values)
}

fn info_of(status: LiveStatus) -> LiveInfo {
    LiveInfo {
        status,
        detail: None,
        detail_values: None,
    }
}

fn now() -> u64 {
    crate::clock::now_ms()
}
