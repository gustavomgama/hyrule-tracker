use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use gamedata::parser::GameDataFile;
use gamedata::saves::{
    candidate_game_folders, detect_in_folders, installation_label, is_user_folder,
    latest_save_folders_by_program, latest_user_folder, list_profiles, list_slots,
    most_recent_slot, preferred_user_folder, profile_id_of, read_save_stable,
    resolve_picked_folder, resolve_user_folders, user_folder_for_exe, ProfileInfo, Roots,
    SaveError, SlotInfo,
};
use htcore::pools::{Identifications, LearnedGroup};
use htcore::Tracker;
use model::state::{AppStatus, IdentifyRequest, SlotMode};
use model::tracker::SaveFolderChoice;
use serde_json::{json, Value};

use crate::clock;
use crate::settings::SettingsStore;
use crate::watcher::{spawn, WatchHandle, DEBOUNCE_MS, POLL_MS};

pub const POLL_FIRST_MS: u64 = 8_000;
pub const POLL_STEPS_MS: [u64; 3] = [8_000, 30_000, 60_000];

pub fn next_poll_delay(current_ms: u64) -> u64 {
    POLL_STEPS_MS
        .iter()
        .copied()
        .find(|delay| *delay > current_ms)
        .unwrap_or(POLL_STEPS_MS[POLL_STEPS_MS.len() - 1])
}

pub fn pinned_or_recent<'a>(slots: &'a [SlotInfo], pinned: Option<&str>) -> Option<&'a SlotInfo> {
    pinned
        .and_then(|name| slots.iter().find(|slot| slot.name == name))
        .or_else(|| most_recent_slot(slots))
}

pub fn manual_key(user_dir: &Path, slot: Option<&str>) -> String {
    format!(
        "{}|{}",
        user_dir.to_string_lossy(),
        slot.unwrap_or("@recent")
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FolderOutcome {
    Used(PathBuf),
    NoFolder,
    Incompatible,
    NoSlots,
}

#[derive(Clone, Debug)]
pub struct Refresh {
    pub status: AppStatus,
    pub save_dir: Option<PathBuf>,
    pub source_label: Option<String>,
    pub slots: Vec<SlotInfo>,
    pub profiles: Vec<ProfileInfo>,
    pub active_profile: Option<String>,
    pub chosen_profile: Option<String>,
    pub active_slot: Option<String>,
    pub slot_mode: SlotMode,
    pub manual: BTreeMap<String, bool>,
    pub reread: bool,
    pub error: Option<SaveError>,
    pub identify: Vec<IdentifyRequest>,
    pub learned_count: usize,
}

pub struct Controller {
    settings: SettingsStore,
    roots: Roots,
    tracker: Tracker,
    user_dir: Option<PathBuf>,
    source_label: Option<String>,
    profiles: Vec<ProfileInfo>,
    active_slot: Option<String>,
    slot_mode: SlotMode,
    poll_delay_ms: u64,
    watch: Option<(WatchHandle, Receiver<()>)>,
    cache: BTreeMap<String, (f64, GameDataFile)>,
    shown: Option<(String, f64, GameDataFile)>,
    shown_by_slot: BTreeMap<String, (f64, GameDataFile)>,
    detected: BTreeSet<String>,
}

impl Controller {
    pub fn new(settings: SettingsStore, tracker: Tracker) -> Self {
        Self::with_roots(settings, Roots::from_env(), tracker)
    }

    pub fn with_roots(settings: SettingsStore, roots: Roots, mut tracker: Tracker) -> Self {
        tracker.set_learned(&settings.data.learned);
        Self {
            settings,
            roots,
            tracker,
            user_dir: None,
            source_label: None,
            profiles: Vec::new(),
            active_slot: None,
            slot_mode: SlotMode::Recent,
            poll_delay_ms: POLL_FIRST_MS,
            watch: None,
            cache: BTreeMap::new(),
            shown: None,
            shown_by_slot: BTreeMap::new(),
            detected: BTreeSet::new(),
        }
    }

    pub fn settings(&self) -> &SettingsStore {
        &self.settings
    }

    pub fn settings_mut(&mut self) -> &mut SettingsStore {
        &mut self.settings
    }

    pub fn user_dir(&self) -> Option<&Path> {
        self.user_dir.as_deref()
    }

    pub fn source_label(&self) -> Option<&str> {
        self.source_label.as_deref()
    }

    pub fn active_slot(&self) -> Option<&str> {
        self.active_slot.as_deref()
    }

    pub fn slot_mode(&self) -> SlotMode {
        self.slot_mode
    }

    pub fn poll_delay_ms(&self) -> u64 {
        self.poll_delay_ms
    }

    pub fn save(&self) -> Option<&GameDataFile> {
        let slot = self.active_slot.as_ref()?;
        self.cache.get(slot).map(|(_, data)| data)
    }

    pub fn tracker(&self) -> &Tracker {
        &self.tracker
    }

    pub fn start(&mut self) -> io::Result<FolderOutcome> {
        let saved = self
            .settings
            .data
            .save_dir
            .clone()
            .filter(|dir| !resolve_user_folders(Path::new(dir)).is_empty());
        match saved {
            Some(dir) => {
                let manual = self.settings.data.manual_save_dir.unwrap_or(false);
                self.use_folder(Some(Path::new(&dir)), manual)
            }
            None => {
                let found = detect_in_folders(&[], &self.roots);
                self.use_folder(found.as_deref(), false)
            }
        }
    }

    pub fn scan_folders(&mut self) -> io::Result<FolderOutcome> {
        if self.settings.data.manual_save_dir.unwrap_or(false) {
            if let Some(dir) = self.user_dir.clone() {
                return Ok(FolderOutcome::Used(dir));
            }
        }
        let candidates = candidate_game_folders(&self.roots);
        let found = detect_in_folders(&candidates, &self.roots);
        match found.or_else(|| self.user_dir.clone()) {
            Some(dir) => self.use_folder(Some(&dir), false),
            None => self.use_folder(None, false),
        }
    }

    pub fn use_folder(&mut self, dir: Option<&Path>, manual: bool) -> io::Result<FolderOutcome> {
        let folders = dir.map(resolve_user_folders).unwrap_or_default();
        if dir.is_some() && folders.is_empty() && self.user_dir.is_some() {
            return Ok(FolderOutcome::Incompatible);
        }
        self.clear();
        if dir.is_none() {
            return Ok(FolderOutcome::NoFolder);
        }
        if folders.is_empty() {
            return Ok(FolderOutcome::NoSlots);
        }
        let profile = self.settings.data.profile.clone();
        let Some(user) = preferred_user_folder(&folders, profile.as_deref()) else {
            return Ok(FolderOutcome::NoSlots);
        };
        self.profiles = list_profiles(&user);
        self.source_label = installation_label(&user);
        self.user_dir = Some(user.clone());
        self.poll_delay_ms = POLL_FIRST_MS;
        let key = user.to_string_lossy().into_owned();
        let moved = self.settings.data.save_dir.as_deref() != Some(key.as_str());
        let remembering = self.settings.data.manual_save_dir.unwrap_or(false);
        if moved || remembering != manual {
            self.settings.update(|settings| {
                if settings.save_dir.as_deref() != Some(key.as_str()) {
                    settings.pinned_slot = None;
                }
                settings.save_dir = Some(key);
                settings.manual_save_dir = manual.then_some(true);
            })?;
        }
        self.watch();
        Ok(FolderOutcome::Used(user))
    }

    pub fn select_save_folder(&mut self, dir: &Path) -> io::Result<bool> {
        let key = dir.to_string_lossy().into_owned();
        if !self.detected.contains(&key) || list_slots(dir).is_empty() {
            return Ok(false);
        }
        let outcome = self.use_folder(Some(dir), true)?;
        Ok(matches!(outcome, FolderOutcome::Used(used) if used == dir))
    }

    pub fn find_save_folders(&mut self) -> Vec<SaveFolderChoice> {
        let mut candidates = candidate_game_folders(&self.roots);
        if let Some(user) = &self.user_dir {
            candidates.insert(0, user.clone());
        }
        let profile = self.settings.data.profile.clone();
        let choices = latest_save_folders_by_program(&candidates, profile.as_deref());
        self.detected = choices.iter().map(|choice| choice.dir.clone()).collect();
        choices
    }

    pub fn pick_folder(&mut self, dir: &Path) -> io::Result<FolderOutcome> {
        let users = resolve_picked_folder(dir, 3);
        let Some(latest) = latest_user_folder(users) else {
            return Ok(FolderOutcome::NoSlots);
        };
        self.use_folder(Some(&latest), true)
    }

    pub fn pin_slot(&mut self, name: Option<&str>) -> io::Result<()> {
        let pinned = name.map(str::to_string);
        self.settings
            .update(|settings| settings.pinned_slot = pinned)
    }

    pub fn follow_game(
        &mut self,
        exe: Option<&Path>,
        save_dir: Option<&Path>,
    ) -> io::Result<Option<FolderOutcome>> {
        let pinned = self.settings.data.pinned_slot.is_some();
        let manual = self.settings.data.manual_save_dir.unwrap_or(false) && self.user_dir.is_some();
        if (exe.is_none() && save_dir.is_none()) || pinned || manual {
            return Ok(None);
        }
        let found = match save_dir.filter(|dir| is_user_folder(dir)) {
            Some(dir) => Some(dir.to_path_buf()),
            None => exe.and_then(|exe| user_folder_for_exe(exe, None)),
        };
        let profile = self.settings.data.profile.clone();
        let Some(dir) = found.and_then(|found| preferred_user_folder(&[found], profile.as_deref()))
        else {
            return Ok(None);
        };
        let same = self.user_dir.as_ref().is_some_and(|current| {
            current.to_string_lossy().to_lowercase() == dir.to_string_lossy().to_lowercase()
        });
        if same {
            return Ok(None);
        }
        self.use_folder(Some(&dir), false).map(Some)
    }

    pub fn select_profile(&mut self, id: Option<&str>) -> io::Result<FolderOutcome> {
        let Some(user) = self.user_dir.clone() else {
            return Ok(FolderOutcome::NoFolder);
        };
        let profiles = list_profiles(&user);
        let dir = match id {
            None => latest_user_folder(profiles.into_iter().map(|info| info.dir).collect()),
            Some(id) => profiles
                .into_iter()
                .find(|info| info.id == id.to_uppercase())
                .map(|info| info.dir),
        };
        let Some(dir) = dir else {
            return Ok(FolderOutcome::NoSlots);
        };
        let chosen = id.map(str::to_uppercase);
        self.settings.update(|settings| settings.profile = chosen)?;
        let manual = self.settings.data.manual_save_dir.unwrap_or(false);
        self.use_folder(Some(&dir), manual)
    }

    pub fn refresh(&mut self, from_watcher: bool, force: bool) -> Refresh {
        let Some(user) = self.user_dir.clone() else {
            return self.idle(AppStatus::NoFolder);
        };
        let slots = list_slots(&user);
        if slots.is_empty() {
            self.active_slot = None;
            return self.idle(AppStatus::NoSlots);
        }
        let pinned = self
            .settings
            .data
            .pinned_slot
            .clone()
            .filter(|name| slots.iter().any(|slot| &slot.name == name));
        let Some(slot) = pinned_or_recent(&slots, pinned.as_deref()).cloned() else {
            return self.idle(AppStatus::NoSlots);
        };

        let previous = if pinned.is_some() {
            self.shown_by_slot.get(&slot.name).cloned()
        } else {
            self.shown
                .as_ref()
                .map(|(_, mtime, data)| (*mtime, data.clone()))
        };
        let mut reread = false;
        let mut error = None;
        let known = self.cache.get(&slot.name).map(|(mtime, _)| *mtime);
        if force || known != Some(slot.mtime_ms) {
            match read_save_stable(&slot.progress, 3, Duration::from_millis(120)) {
                Ok(stable) => {
                    self.cache
                        .insert(slot.name.clone(), (slot.mtime_ms, stable.data));
                    reread = true;
                }
                Err(failure) => error = Some(failure),
            }
        }
        if let Some(data) = self.cache.get(&slot.name).map(|(_, data)| data.clone()) {
            if let Some((shown_ms, shown_data)) = &previous {
                let lost = shown_data
                    .bool64
                    .iter()
                    .filter(|flag| !data.bool64.contains(*flag))
                    .count();
                if from_watcher && slot.mtime_ms > *shown_ms && lost <= 3 {
                    self.collect_identifications(shown_data, &data);
                }
            }
            self.shown_by_slot
                .insert(slot.name.clone(), (slot.mtime_ms, data.clone()));
            self.shown = Some((slot.name.clone(), slot.mtime_ms, data));
        }

        self.active_slot = Some(slot.name.clone());
        self.slot_mode = if pinned.is_some() {
            SlotMode::Manual
        } else {
            SlotMode::Recent
        };
        if self.source_label.is_none() {
            self.source_label = installation_label(&user);
        }
        self.profiles = list_profiles(&user);
        let chosen = self
            .settings
            .data
            .profile
            .as_deref()
            .map(str::to_uppercase)
            .filter(|id| self.profiles.iter().any(|info| &info.id == id));
        let key = self.manual_key_of(&user, &slot.name);
        let manual = self
            .settings
            .data
            .manual
            .get(&key)
            .cloned()
            .unwrap_or_default();
        let status = match error {
            Some(_) if !self.cache.contains_key(&slot.name) => AppStatus::Error,
            _ => AppStatus::Ok,
        };
        Refresh {
            status,
            save_dir: Some(user.clone()),
            source_label: self.source_label.clone(),
            slots,
            profiles: self.profiles.clone(),
            active_profile: profile_id_of(&user),
            chosen_profile: chosen,
            active_slot: Some(slot.name),
            slot_mode: self.slot_mode,
            manual,
            reread,
            error,
            identify: self.settings.data.pending_identify.clone(),
            learned_count: self.settings.data.learned.len(),
        }
    }

    pub fn manual_ticks(&self) -> BTreeMap<String, bool> {
        let Some(user) = self.user_dir.as_deref() else {
            return BTreeMap::new();
        };
        let Some(slot) = self.active_slot.as_deref() else {
            return BTreeMap::new();
        };
        let key = self.manual_key_of(user, slot);
        self.settings
            .data
            .manual
            .get(&key)
            .cloned()
            .unwrap_or_default()
    }

    pub fn toggle_manual(&mut self, item_id: &str) -> io::Result<bool> {
        let Some(user) = self.user_dir.clone() else {
            return Ok(false);
        };
        let Some(slot) = self.active_slot.clone() else {
            return Ok(false);
        };
        let key = self.manual_key_of(&user, &slot);
        let known = self
            .settings
            .data
            .manual
            .get(&key)
            .and_then(|ticks| ticks.get(item_id))
            .copied()
            .unwrap_or(false);
        let ticked = !known;
        let item = item_id.to_string();
        let gossip = item.starts_with("gossip_stones.");
        self.settings.update(|settings| {
            if ticked {
                settings
                    .manual
                    .entry(key.clone())
                    .or_default()
                    .insert(item.clone(), true);
            } else if let Some(ticks) = settings.manual.get_mut(&key) {
                ticks.remove(&item);
            }
            if !gossip {
                return;
            }
            if ticked {
                let lists = settings.gossip_dismissed.get_or_insert_with(BTreeMap::new);
                if let Some(list) = lists.get_mut(&key) {
                    list.retain(|id| id != &item);
                }
                if lists.get(&key).is_some_and(|list| list.is_empty()) {
                    lists.remove(&key);
                }
            } else {
                let list = settings
                    .gossip_dismissed
                    .get_or_insert_with(BTreeMap::new)
                    .entry(key.clone())
                    .or_default();
                if !list.iter().any(|id| id == &item) {
                    list.push(item.clone());
                }
            }
        })?;
        Ok(ticked)
    }

    pub fn answer_identify(&mut self, request_id: &str, item_ids: &[String]) -> io::Result<bool> {
        let Some(question) = self
            .settings
            .data
            .pending_identify
            .iter()
            .find(|request| request.id == request_id)
            .cloned()
        else {
            return Ok(false);
        };
        if item_ids.len() as f64 != question.pick {
            return Ok(false);
        }
        let at = clock::iso8601(clock::now_ms());
        self.settings.update(|settings| {
            settings.learned.push(LearnedGroup {
                flags: question.flags.clone(),
                items: item_ids.to_vec(),
                at: Some(at),
                area: None,
            });
            settings
                .pending_identify
                .retain(|request| request.id != request_id);
            for request in &mut settings.pending_identify {
                request
                    .candidates
                    .retain(|candidate| !item_ids.contains(&candidate.id));
                if let Some(others) = request.others.as_mut() {
                    others.retain(|candidate| !item_ids.contains(&candidate.id));
                }
            }
        })?;
        self.tracker.set_learned(&self.settings.data.learned);
        Ok(true)
    }

    pub fn skip_identify(&mut self, request_id: &str) -> io::Result<()> {
        self.settings.update(|settings| {
            settings
                .pending_identify
                .retain(|request| request.id != request_id);
        })
    }

    pub fn forget_identification(&mut self, item_id: &str) -> io::Result<()> {
        self.settings.update(|settings| {
            settings
                .learned
                .retain(|group| !group.items.iter().any(|id| id == item_id));
        })?;
        self.tracker.set_learned(&self.settings.data.learned);
        Ok(())
    }

    pub fn export_learned(&self, app_dir: &Path) -> io::Result<String> {
        let file = app_dir.join("data").join("save-mapping.json");
        let mut mapping: Value =
            serde_json::from_str(&fs::read_to_string(&file)?).map_err(io::Error::other)?;
        let entries = mapping
            .get_mut("entries")
            .and_then(Value::as_object_mut)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "no mapping entries"))?;
        let mut written = 0usize;
        for group in &self.settings.data.learned {
            let [item_id] = group.items.as_slice() else {
                continue;
            };
            let Some(flag) = group.flags.first() else {
                continue;
            };
            let label = entries
                .get(item_id)
                .and_then(|entry| entry.get("label"))
                .and_then(Value::as_str)
                .unwrap_or(item_id)
                .to_string();
            let since = group
                .at
                .as_deref()
                .map(|at| format!(" on {}", at.chars().take(10).collect::<String>()))
                .unwrap_or_default();
            let area = group.area.as_deref().filter(|area| !area.is_empty());
            let (confidence, evidence) = match area {
                Some(area) => (
                    "likely",
                    format!(
                        "Recognised in the tracker from the area ({area}){since}: collecting it set 64-bit flag {flag}"
                    ),
                ),
                None => (
                    "confirmed",
                    format!(
                        "Identified in the tracker{since}: collecting it set 64-bit flag {flag}"
                    ),
                ),
            };
            entries.insert(
                item_id.clone(),
                json!({
                    "label": label,
                    "detect": { "b64": flag },
                    "confidence": confidence,
                    "evidence": evidence,
                }),
            );
            written += 1;
        }
        let text = format!(
            "{}\n",
            serde_json::to_string_pretty(&mapping).map_err(io::Error::other)?
        );
        fs::write(&file, text)?;
        Ok(format!(
            "Wrote {written} identified spot{} into data/save-mapping.json",
            if written == 1 { "" } else { "s" }
        ))
    }

    pub fn next_folder_check(&mut self) -> Option<u64> {
        if self.user_dir.is_some() {
            self.poll_delay_ms = POLL_FIRST_MS;
            return None;
        }
        let delay = self.poll_delay_ms;
        self.poll_delay_ms = next_poll_delay(delay);
        Some(delay)
    }

    pub fn take_change(&mut self) -> bool {
        let Some((_, receiver)) = self.watch.as_ref() else {
            return false;
        };
        let mut changed = false;
        while receiver.try_recv().is_ok() {
            changed = true;
        }
        changed
    }

    pub fn stop(&mut self) {
        if let Some((handle, _)) = self.watch.take() {
            handle.stop();
        }
    }

    fn manual_key_of(&self, user_dir: &Path, slot: &str) -> String {
        match self.slot_mode {
            SlotMode::Manual => manual_key(user_dir, Some(slot)),
            SlotMode::Recent => manual_key(user_dir, None),
        }
    }

    fn collect_identifications(&mut self, before: &GameDataFile, after: &GameDataFile) {
        let Identifications { ask, auto } = self.tracker.identifications(before, after, None);
        if ask.is_empty() && auto.is_empty() {
            return;
        }
        let at = clock::iso8601(clock::now_ms());
        let _ = self.settings.update(|settings| {
            for group in &auto {
                settings.learned.push(LearnedGroup {
                    at: Some(at.clone()),
                    ..group.clone()
                });
            }
            for question in &ask {
                if !settings
                    .pending_identify
                    .iter()
                    .any(|pending| pending.id == question.id)
                {
                    settings.pending_identify.push(IdentifyRequest {
                        at: Some(at.clone()),
                        ..question.clone()
                    });
                }
            }
        });
        if !auto.is_empty() {
            self.tracker.set_learned(&self.settings.data.learned);
        }
    }

    fn idle(&self, status: AppStatus) -> Refresh {
        Refresh {
            status,
            save_dir: self.user_dir.clone(),
            source_label: self.source_label.clone(),
            slots: Vec::new(),
            profiles: self.profiles.clone(),
            active_profile: self.user_dir.as_deref().and_then(profile_id_of),
            chosen_profile: self
                .settings
                .data
                .profile
                .as_deref()
                .map(str::to_uppercase)
                .filter(|id| self.profiles.iter().any(|info| &info.id == id)),
            active_slot: self.active_slot.clone(),
            slot_mode: self.slot_mode,
            manual: BTreeMap::new(),
            reread: false,
            error: None,
            identify: self.settings.data.pending_identify.clone(),
            learned_count: self.settings.data.learned.len(),
        }
    }

    fn watch(&mut self) {
        self.stop();
        let Some(dir) = self.user_dir.clone() else {
            return;
        };
        let (sender, receiver) = mpsc::channel();
        let handle = spawn(
            dir,
            Duration::from_millis(DEBOUNCE_MS),
            Duration::from_millis(POLL_MS),
            move || {
                let _ = sender.send(());
            },
        );
        self.watch = Some((handle, receiver));
    }

    fn clear(&mut self) {
        self.stop();
        self.cache.clear();
        self.shown = None;
        self.shown_by_slot.clear();
        self.user_dir = None;
        self.source_label = None;
        self.profiles.clear();
        self.active_slot = None;
        self.slot_mode = SlotMode::Recent;
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        self.stop();
    }
}
