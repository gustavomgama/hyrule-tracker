use std::collections::HashMap;
use std::path::Path;

use gamedata::saves::{most_recent_slot, SaveError};
use model::state::{
    AppState, AppStatus, ChangeLogConfig, Hotkeys, LiveInfo, LiveState, LiveStatus, OverlayState,
};
use model::tracker::{Placeholder, ProfileSummary, SlotSummary};

use crate::controller::{Controller, Refresh};

pub const SAVE_FORMAT_MESSAGE: &str =
    "This save doesn't look like an Ocarina of Time save: {error}";
pub const SAVE_READ_MESSAGE: &str = "Couldn't read {slot}/progress.sav: {error}";

pub fn build(
    controller: &Controller,
    refresh: Option<&Refresh>,
    version: &str,
    change_log_dir: &str,
) -> AppState {
    let settings = &controller.settings().data;
    let manual: HashMap<String, bool> = refresh.map_or_else(HashMap::new, |state| {
        state
            .manual
            .iter()
            .map(|(key, done)| (key.clone(), *done))
            .collect()
    });
    let evaluation = controller
        .save()
        .map(|save| controller.tracker().evaluate(save, &manual, None));
    let (categories, summary) = match evaluation {
        Some(evaluation) => (evaluation.categories, Some(evaluation.summary)),
        None => (Vec::new(), None),
    };
    let slots = refresh.map_or_else(Vec::new, |state| state.slots.clone());
    let newest_ms =
        most_recent_slot(&slots).map(|slot| slot.saved_at_ms().unwrap_or(slot.mtime_ms));
    let save_dir = refresh
        .and_then(|state| state.save_dir.clone())
        .or_else(|| controller.user_dir().map(Path::to_path_buf))
        .map(|dir| dir.to_string_lossy().into_owned());
    let profiles = refresh
        .map_or_else(Vec::new, |state| state.profiles.clone())
        .iter()
        .map(|info| {
            let live = save_dir.as_deref() == Some(info.dir.to_string_lossy().as_ref());
            ProfileSummary {
                id: info.id.clone(),
                name: info.name.clone(),
                last_saved_ms: match (live, newest_ms) {
                    (true, Some(ms)) => ms,
                    _ => info.last_saved_ms,
                },
            }
        })
        .collect();
    let active_slot = refresh
        .and_then(|state| state.active_slot.clone())
        .or_else(|| controller.active_slot().map(str::to_string));
    let failure = refresh.and_then(|state| state.error.as_ref());
    let (message, message_values) = match failure {
        Some(SaveError::Parse(text)) | Some(SaveError::Incomplete(text)) => (
            Some(SAVE_FORMAT_MESSAGE.to_string()),
            Some(HashMap::from([(
                "error".to_string(),
                Placeholder::Text(text.clone()),
            )])),
        ),
        Some(SaveError::Missing) => (
            Some(SAVE_READ_MESSAGE.to_string()),
            Some(HashMap::from([
                (
                    "slot".to_string(),
                    Placeholder::Text(active_slot.clone().unwrap_or_default()),
                ),
                (
                    "error".to_string(),
                    Placeholder::Text(SaveError::Missing.to_string()),
                ),
            ])),
        ),
        None => (None, None),
    };
    AppState {
        status: refresh.map_or(AppStatus::Loading, |state| state.status),
        totk: None,
        botw: None,
        easter_eggs: settings.easter_eggs.clone(),
        player: None,
        save_read_error: failure.map(|_| true),
        message,
        message_values,
        save_dir,
        source_label: refresh
            .and_then(|state| state.source_label.clone())
            .or_else(|| controller.source_label().map(str::to_string)),
        companion: None,
        placements: None,
        world_markers: None,
        atlas_status: None,
        atlas_manual: None,
        atlas_links: None,
        activity: None,
        play_log: None,
        save_image: None,
        slots: slots
            .iter()
            .map(|slot| SlotSummary {
                name: slot.name.clone(),
                mtime_ms: slot.saved_at_ms().unwrap_or(slot.mtime_ms),
                area: None,
            })
            .collect(),
        profiles,
        active_profile: refresh.and_then(|state| state.active_profile.clone()),
        chosen_profile: refresh.and_then(|state| state.chosen_profile.clone()),
        slot_mode: refresh.map_or_else(|| controller.slot_mode(), |state| state.slot_mode),
        active_slot,
        summary,
        categories,
        last_changes: None,
        snapshots: Vec::new(),
        snapshot_diff: None,
        toasts: Vec::new(),
        dev_panel: settings.dev_panel,
        version: version.to_string(),
        area_regions: Vec::new(),
        available: Vec::new(),
        can_be_adult: false,
        identify: refresh.map_or_else(
            || settings.pending_identify.clone(),
            |state| state.identify.clone(),
        ),
        learned_count: refresh.map_or(settings.learned.len(), |state| state.learned_count) as f64,
        overlay: OverlayState {
            visible: false,
            locked: settings.overlay.locked,
            opacity: settings.overlay.opacity,
            mode: settings.overlay.mode,
        },
        hotkeys: Hotkeys {
            toggle_overlay: settings.hotkeys.toggle_overlay.clone(),
            lock_overlay: settings.hotkeys.lock_overlay.clone(),
            errors: Vec::new(),
        },
        live: LiveState {
            info: LiveInfo {
                status: LiveStatus::Off,
                detail: None,
                detail_values: None,
            },
            using: false,
        },
        change_log: ChangeLogConfig {
            enabled: settings.change_log,
            dir: change_log_dir.to_string(),
        },
        lan: None,
    }
}
