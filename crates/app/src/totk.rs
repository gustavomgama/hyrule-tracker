use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gamedata::saves::read_save_stable;
use htcore::totk::{
    is_world_location, read_botw_progress, read_totk_island, read_totk_world, world_totals,
};
use model::totk::{
    BotwProgress, IslandData, IslandMark, IslandStatus, TotkHistoryEntry, TotkIslandState,
    WorldItem, WorldPlayer, WorldProgress,
};
use serde::Serialize;

use crate::clock::now_ms;
use crate::live::{find_processes, memory_access, open_process, GameProcess};
use crate::savagewind::{
    read_live_player, savagewind_data_roots, savagewind_save_folder, SAVAGEWIND_EXE,
};
use crate::settings::{IslandSettings, SettingsStore};

pub const REFRESH_MS: u64 = 2_000;
pub const LIVE_MS: u64 = 500;
pub const LOOKUP_MS: u64 = 5_000;
pub const HISTORY_LIMIT: usize = 120;
const MAX_SAVE_BYTES: u64 = 16 * 1024 * 1024;
const EMULATORS: [&str; 5] = ["eden", "yuzu", "suyu", "sudachi", "citron"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Game {
    Totk,
    Botw,
}

impl Game {
    fn title_id(self) -> &'static str {
        match self {
            Game::Totk => "0100F2C0115B6000",
            Game::Botw => "01007EF00011E000",
        }
    }

    fn filename(self) -> &'static str {
        match self {
            Game::Totk => "progress.sav",
            Game::Botw => "game_data.sav",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Slot {
    pub name: String,
    pub file: PathBuf,
    pub mtime_ms: f64,
    pub size: u64,
    pub changed_at: f64,
}

#[derive(Clone, Debug)]
pub struct Catalogs {
    pub island: IslandData,
    pub world: Vec<WorldItem>,
    pub botw: Vec<WorldItem>,
    pub totk_manual: Vec<String>,
    pub botw_manual: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Loaded {
    pub marks: HashMap<String, IslandMark>,
    pub position: Option<[f64; 2]>,
    pub unverified_format: bool,
    pub world: WorldProgress,
    pub updated_at: f64,
}

pub fn read_slots(folder: &Path, game: Game) -> Vec<Slot> {
    let filename = game.filename();
    let mut names: Vec<String> = match fs::read_dir(folder) {
        Ok(entries) => entries
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.path().is_dir())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| slot_name(name, game))
            .collect(),
        Err(_) => return Vec::new(),
    };
    if names.is_empty() {
        names.push(filename.to_string());
    }
    names.sort();
    names
        .into_iter()
        .filter_map(|name| {
            let file = if name == filename {
                folder.join(&name)
            } else {
                folder.join(&name).join(filename)
            };
            let meta = fs::metadata(&file).ok()?;
            if !meta.is_file() {
                return None;
            }
            Some(Slot {
                name,
                file,
                mtime_ms: millis(meta.modified())?,
                size: meta.len(),
                changed_at: millis(meta.created()).or_else(|| millis(meta.modified()))?,
            })
        })
        .collect()
}

fn slot_name(name: &str, game: Game) -> bool {
    match game {
        Game::Botw => !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_digit()),
        Game::Totk => {
            let rest = match name.get(..4) {
                Some(head) if head.eq_ignore_ascii_case("slot") => name.get(4..).unwrap_or(""),
                _ => return false,
            };
            let digits = rest.strip_prefix('_').unwrap_or(rest);
            !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
        }
    }
}

pub fn recent_slot(slots: &[Slot]) -> Option<&Slot> {
    slots.iter().fold(None, |latest, slot| match latest {
        Some(latest) if latest.mtime_ms >= slot.mtime_ms => Some(latest),
        _ => Some(slot),
    })
}

pub fn emulator_data_roots() -> Vec<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .into_iter()
            .collect()
    } else {
        let mut roots = Vec::new();
        if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
            roots.push(PathBuf::from(dir));
        }
        if let Some(home) = std::env::var_os("HOME") {
            roots.push(PathBuf::from(home).join(".local").join("share"));
        }
        roots
    }
}

pub fn emulator_save_folders(game: Game, roots: &[PathBuf]) -> Vec<PathBuf> {
    let title = game.title_id().to_ascii_lowercase();
    let mut found: Vec<(PathBuf, f64)> = Vec::new();
    for root in roots {
        for emulator in EMULATORS {
            let saves = root
                .join(emulator)
                .join("nand")
                .join("user")
                .join("save")
                .join("0000000000000000");
            for user in dirs(&saves) {
                for name in dirs(&saves.join(&user)) {
                    if !name.eq_ignore_ascii_case(&title) {
                        continue;
                    }
                    let folder = saves.join(&user).join(&name);
                    if let Some(slot) = recent_slot(&read_slots(&folder, game)) {
                        found.push((folder, slot.mtime_ms));
                    }
                }
            }
        }
    }
    found.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    found.into_iter().map(|(folder, _)| folder).collect()
}

fn dirs(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .filter(|entry| entry.path().is_dir())
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

pub fn load_slot(slot: &Slot, game: Game, catalogs: &Catalogs) -> Result<Loaded, String> {
    if slot.size > MAX_SAVE_BYTES {
        return Err("Save is too large".to_string());
    }
    if game == Game::Botw {
        let buffer = fs::read(&slot.file).map_err(|_| "Save is changing".to_string())?;
        let after = fs::metadata(&slot.file).map_err(|_| "Save is changing".to_string())?;
        let unchanged = buffer.len() as u64 == slot.size
            && after.len() == slot.size
            && millis(after.modified()) == Some(slot.mtime_ms)
            && millis(after.created()).or_else(|| millis(after.modified()))
                == Some(slot.changed_at);
        if !unchanged {
            return Err("Save is changing".to_string());
        }
        let BotwProgress {
            world,
            unverified_format,
        } = read_botw_progress(&buffer, &catalogs.botw)?;
        return Ok(Loaded {
            marks: HashMap::new(),
            position: None,
            unverified_format,
            world,
            updated_at: millis(after.modified()).unwrap_or(slot.mtime_ms),
        });
    }
    let stable = read_save_stable(&slot.file, 2, Duration::from_millis(250))
        .map_err(|error| error.to_string())?;
    let island = read_totk_island(&stable.data, &catalogs.island)?;
    Ok(Loaded {
        position: island.position,
        marks: island.marks,
        unverified_format: island.unverified_format,
        world: read_totk_world(&stable.data, &catalogs.world),
        updated_at: stable.mtime_ms,
    })
}

fn millis(time: io::Result<std::time::SystemTime>) -> Option<f64> {
    let elapsed = time.ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(elapsed.as_secs_f64() * 1000.0)
}

impl Catalogs {
    pub fn load(root: &Path) -> io::Result<Catalogs> {
        let data =
            |name: &str| -> io::Result<String> { fs::read_to_string(root.join("data").join(name)) };
        let island: IslandData = serde_json::from_str(&data("totk-island.json")?)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        let world: Vec<WorldItem> = serde_json::from_str(&data("totk-world.json")?)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        let botw: Vec<WorldItem> = serde_json::from_str(&data("botw-world.json")?)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        let totk_manual = manual_ids(
            island.objectives.iter().map(|item| item.id.as_str()),
            &world,
        );
        let botw_manual = manual_ids(std::iter::empty(), &botw);
        Ok(Catalogs {
            island,
            world,
            botw,
            totk_manual,
            botw_manual,
        })
    }
}

fn manual_ids<'a>(objectives: impl Iterator<Item = &'a str>, items: &[WorldItem]) -> Vec<String> {
    let mut ids: Vec<String> = objectives.map(str::to_string).collect();
    ids.extend(
        items
            .iter()
            .filter(|item| !is_world_location(item))
            .map(|item| item.id.clone()),
    );
    ids
}

pub struct TotkTracker {
    game: Game,
    settings: SettingsStore,
    catalogs: Catalogs,
    publish: Box<dyn FnMut(&TotkIslandState)>,
    state: TotkIslandState,
    published: Option<String>,
    signature: Option<String>,
    looked_for_emulators: bool,
    live_game: Option<Box<dyn GameProcess>>,
    live_player: Option<WorldPlayer>,
    following: bool,
    next_lookup: Instant,
}

impl TotkTracker {
    pub fn new(
        game: Game,
        settings: SettingsStore,
        catalogs: Catalogs,
        publish: Box<dyn FnMut(&TotkIslandState)>,
    ) -> Self {
        Self {
            game,
            settings,
            catalogs,
            publish,
            state: TotkIslandState {
                status: IslandStatus::Unlinked,
                slots: Vec::new(),
                active_slot: None,
                pinned_slot: None,
                updated_at: None,
                marks: HashMap::new(),
                manual: Vec::new(),
                position: None,
                unverified_format: None,
                world: None,
                history: None,
            },
            published: None,
            signature: None,
            looked_for_emulators: false,
            live_game: None,
            live_player: None,
            following: false,
            next_lookup: Instant::now(),
        }
    }

    pub fn game(&self) -> Game {
        self.game
    }

    pub fn state(&self) -> &TotkIslandState {
        &self.state
    }

    pub fn settings(&self) -> &SettingsStore {
        &self.settings
    }

    pub fn preferences(&self) -> IslandSettings {
        match self.game {
            Game::Totk => self.settings.data.totk.clone(),
            Game::Botw => self.settings.data.botw.clone(),
        }
        .unwrap_or_default()
    }

    fn update_preferences(&mut self, apply: impl FnOnce(&mut IslandSettings)) {
        let game = self.game;
        let _ = self.settings.update(|settings| {
            let target = match game {
                Game::Totk => &mut settings.totk,
                Game::Botw => &mut settings.botw,
            };
            apply(target.get_or_insert_with(IslandSettings::default));
        });
    }

    pub fn allowed_marks(&self) -> &[String] {
        match self.game {
            Game::Totk => &self.catalogs.totk_manual,
            Game::Botw => &self.catalogs.botw_manual,
        }
    }

    pub fn items(&self) -> &[WorldItem] {
        match self.game {
            Game::Totk => &self.catalogs.world,
            Game::Botw => &self.catalogs.botw,
        }
    }

    fn manual(&self, folder: Option<&str>, pinned: Option<&str>) -> Vec<String> {
        let preferences = self.preferences();
        let key = manual_key(folder, pinned);
        let stored = preferences
            .manual
            .and_then(|manual| manual.get(&key).cloned())
            .unwrap_or_default();
        stored
            .into_iter()
            .filter(|id| self.allowed_marks().contains(id))
            .collect()
    }

    fn record_progress(
        &mut self,
        folder: &str,
        slot: &str,
        world: &WorldProgress,
    ) -> Vec<TotkHistoryEntry> {
        let key = serde_json::to_string(&(folder, slot)).unwrap_or_default();
        let preferences = self.preferences();
        let history = preferences
            .history
            .and_then(|history| history.get(&key).cloned())
            .unwrap_or_default();
        let counts: BTreeMap<String, f64> = world_totals(&world.marks, self.items());
        if history.last().map(|entry| &entry.counts) == Some(&counts) {
            return history;
        }
        let keep = HISTORY_LIMIT.saturating_sub(1);
        let start = history.len().saturating_sub(keep);
        let mut next: Vec<TotkHistoryEntry> = history[start..].to_vec();
        next.push(TotkHistoryEntry {
            at: now_ms() as f64,
            counts,
        });
        let stored = next.clone();
        let _ = self.settings.update(|settings| {
            let game = match self.game {
                Game::Totk => &mut settings.totk,
                Game::Botw => &mut settings.botw,
            };
            if let Some(game) = game.as_mut() {
                game.history
                    .get_or_insert_with(BTreeMap::new)
                    .insert(key, stored);
            }
        });
        next
    }

    fn update(&mut self, state: TotkIslandState) {
        self.state = state;
        self.emit();
    }

    fn emit(&mut self) {
        let mut out = self.state.clone();
        if let (Some(player), Some(world)) = (self.live_player.clone(), self.state.world.clone()) {
            out.world = Some(WorldProgress {
                player: Some(player),
                ..world
            });
        }
        let signature = serde_json::to_string(&out).unwrap_or_default();
        if self.published.as_deref() == Some(signature.as_str()) {
            return;
        }
        self.published = Some(signature);
        (self.publish)(&out);
    }

    fn set_live(&mut self, player: Option<WorldPlayer>) {
        if self.live_player == player {
            return;
        }
        self.live_player = player;
        self.emit();
    }

    pub fn follow_link(&mut self) {
        if self.following {
            return;
        }
        self.following = true;
        if self.live_game.as_ref().is_some_and(|game| !game.alive()) {
            self.live_game = None;
        }
        if self.live_game.is_none() {
            if Instant::now() < self.next_lookup {
                self.following = false;
                return self.set_live(None);
            }
            self.next_lookup = Instant::now() + Duration::from_millis(LOOKUP_MS);
            if !memory_access() {
                self.following = false;
                return self.set_live(None);
            }
            let Some(pid) = find_processes(SAVAGEWIND_EXE).first().copied() else {
                self.following = false;
                return self.set_live(None);
            };
            let Ok(process) = open_process(pid) else {
                self.following = false;
                return self.set_live(None);
            };
            let exe = process.image_path();
            self.live_game = Some(process);
            if let Some(exe) = exe {
                if self.preferences().folder.is_none() {
                    if let Some(dir) = Path::new(&exe).parent().map(Path::to_path_buf) {
                        self.attach(&savagewind_save_folder(&dir));
                    }
                }
            }
        }
        let player = self.live_game.as_deref().and_then(read_live_player);
        self.set_live(player);
        self.following = false;
    }

    pub fn attach(&mut self, selected: &Path) -> bool {
        let parent = match selected.file_name() {
            Some(name) if slot_name(&name.to_string_lossy(), self.game) => selected
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| selected.to_path_buf()),
            _ => selected.to_path_buf(),
        };
        let folder = if read_slots(&parent, self.game).is_empty() {
            selected.to_path_buf()
        } else {
            parent
        };
        let slots = read_slots(&folder, self.game);
        let Some(slot) = recent_slot(&slots) else {
            return false;
        };
        if load_slot(slot, self.game, &self.catalogs).is_err() {
            return false;
        }
        let folder = folder.to_string_lossy().into_owned();
        self.update_preferences(|preferences| {
            preferences.folder = Some(folder);
            preferences.pinned_slot = None;
        });
        self.signature = None;
        self.refresh(true);
        true
    }

    pub fn pin(&mut self, name: Option<&str>) {
        let preferences = self.preferences();
        if preferences.folder.as_deref().unwrap_or("").is_empty() {
            return;
        }
        if let Some(name) = name {
            if !self.state.slots.iter().any(|slot| slot == name) {
                return;
            }
        }
        let name = name.map(str::to_string);
        self.update_preferences(|preferences| preferences.pinned_slot = name);
        self.refresh(true);
    }

    pub fn mark(&mut self, id: &str, checked: bool) -> bool {
        if !self.allowed_marks().iter().any(|mark| mark == id) {
            return false;
        }
        if self.state.marks.get(id) == Some(&IslandMark::Done)
            || self
                .state
                .world
                .as_ref()
                .and_then(|world| world.marks.get(id))
                == Some(&IslandMark::Done)
        {
            return false;
        }
        let pinned = self.state.pinned_slot.clone();
        let folder = self.preferences().folder;
        let mut manual = self.manual(folder.as_deref(), pinned.as_deref());
        if manual.iter().any(|mark| mark == id) == checked {
            return true;
        }
        if checked {
            manual.push(id.to_string());
        } else {
            manual.retain(|mark| mark != id);
        }
        let key = manual_key(folder.as_deref(), pinned.as_deref());
        let stored = manual.clone();
        let _ = self.settings.update(|settings| {
            let game = match self.game {
                Game::Totk => &mut settings.totk,
                Game::Botw => &mut settings.botw,
            };
            game.get_or_insert_with(IslandSettings::default)
                .manual
                .get_or_insert_with(BTreeMap::new)
                .insert(key, stored);
        });
        let mut state = self.state.clone();
        state.manual = manual;
        self.update(state);
        true
    }

    pub fn refresh(&mut self, force: bool) {
        let folder = self
            .preferences()
            .folder
            .filter(|folder| !folder.is_empty());
        let Some(folder) = folder else {
            if !self.looked_for_emulators {
                self.looked_for_emulators = true;
                let mut found: Vec<PathBuf> = Vec::new();
                if self.game == Game::Botw {
                    found.extend(
                        savagewind_data_roots()
                            .iter()
                            .map(|root| savagewind_save_folder(root)),
                    );
                }
                let savagewind = found.len();
                found.extend(emulator_save_folders(self.game, &emulator_data_roots()));
                for candidate in found.iter().take(1 + savagewind) {
                    if self.attach(candidate) {
                        return;
                    }
                }
            }
            let mut state = self.state.clone();
            state.manual = self.manual(None, None);
            self.update(state);
            return;
        };
        let slots = read_slots(Path::new(&folder), self.game);
        let pin = self.preferences().pinned_slot;
        let pinned_slot = pin
            .clone()
            .filter(|pin| slots.iter().any(|slot| &slot.name == pin));
        let slot = pinned_slot
            .as_ref()
            .and_then(|pin| slots.iter().find(|slot| &slot.name == pin))
            .or_else(|| recent_slot(&slots));
        let names: Vec<String> = slots.iter().map(|slot| slot.name.clone()).collect();
        let signature = serde_json::to_string(&(pin.clone(), &names, slot)).unwrap_or_default();
        if !force && self.signature.as_deref() == Some(signature.as_str()) {
            return;
        }
        let manual = self.manual(Some(&folder), pinned_slot.as_deref());
        let base = TotkIslandState {
            status: IslandStatus::Waiting,
            slots: names,
            active_slot: slot.map(|slot| slot.name.clone()),
            pinned_slot,
            updated_at: None,
            marks: HashMap::new(),
            manual,
            position: None,
            unverified_format: None,
            world: None,
            history: None,
        };
        let Some(slot) = slot else {
            self.signature = Some(signature);
            self.update(base);
            return;
        };
        match load_slot(slot, self.game, &self.catalogs) {
            Ok(loaded) => {
                self.signature = Some(signature);
                let history = self.record_progress(&folder, &slot.name, &loaded.world);
                self.update(TotkIslandState {
                    status: IslandStatus::Ok,
                    updated_at: Some(loaded.updated_at),
                    marks: loaded.marks,
                    position: loaded.position,
                    unverified_format: Some(loaded.unverified_format),
                    world: Some(loaded.world),
                    history: Some(history),
                    ..base
                });
            }
            Err(_) => {
                let previous = match (&self.signature, self.state.active_slot.as_deref()) {
                    (Some(_), Some(active)) if active == slot.name => Some(self.state.clone()),
                    _ => None,
                };
                let mut next = previous.unwrap_or_else(|| base.clone());
                next.slots = base.slots;
                next.active_slot = base.active_slot;
                next.pinned_slot = base.pinned_slot;
                next.manual = base.manual;
                next.status = IslandStatus::Error;
                self.update(next);
            }
        }
    }
}

fn manual_key(folder: Option<&str>, pinned: Option<&str>) -> String {
    serde_json::to_string(&(folder, pinned)).unwrap_or_default()
}
