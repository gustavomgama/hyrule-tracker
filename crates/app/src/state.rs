use std::collections::HashMap;
use std::path::Path;

use gamedata::parser::{GameDataFile, Value};
use gamedata::saves::{most_recent_slot, SaveError};
use htcore::areas::{area_from, pretty_area, regions_for_area};
use htcore::logic::{evaluate_logic, requirement_labels, rows_of, Logic, LogicFile};
use htcore::ChecklistFile;
use model::state::{
    AppState, AppStatus, ChangeLogConfig, Hotkeys, LiveInfo, LiveState, LiveStatus, OverlayState,
};
use model::tracker::{
    AvailableEntry, Part, Placeholder, ProfileSummary, SlotSummary, TrackedCategory,
};

use crate::caption;
use crate::controller::{Controller, Refresh};

pub const SAVE_FORMAT_MESSAGE: &str =
    "This save doesn't look like an Ocarina of Time save: {error}";
pub const SAVE_READ_MESSAGE: &str = "Couldn't read {slot}/progress.sav: {error}";

const LOCATION_KEY: u32 = 0xc458_f1eb;

pub fn build(
    controller: &Controller,
    logic: Option<&LogicFile>,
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
    let (mut categories, mut summary) = match evaluation {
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
    let stage = refresh
        .and_then(|state| {
            state
                .slots
                .iter()
                .find(|slot| Some(slot.name.as_str()) == active_slot.as_deref())
        })
        .and_then(|slot| caption::read_area(&slot.caption));
    let locations = controller
        .save()
        .and_then(|save| save.entry(LOCATION_KEY))
        .and_then(|entry| text_list(&entry.value))
        .unwrap_or_default();
    let raw_area = stage.as_deref().map(|stage| area_from(stage, &locations));
    let area_regions = regions_for_area(raw_area.as_deref(), &regions_of(controller));
    if let Some(summary) = summary.as_mut() {
        let age = match (raw_area.as_deref(), stage.as_deref()) {
            (Some(raw), Some(stage)) if raw != stage => age_suffix(stage),
            _ => "",
        };
        summary.area = raw_area.as_ref().map(|raw| {
            let place = raw.rsplit('/').next().unwrap_or(raw);
            pretty_area(&format!("{place}{age}"))
        });
    }
    let (available, can_be_adult) = match (controller.save(), logic) {
        (Some(save), Some(logic)) => apply_logic(
            &mut categories,
            &controller.tracker().checklist,
            save,
            logic,
            &area_regions,
        ),
        _ => (Vec::new(), false),
    };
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
                area: caption::read_area(&slot.caption)
                    .map(|raw| pretty_area(raw.rsplit('/').next().unwrap_or(&raw))),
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
        area_regions,
        available,
        can_be_adult,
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

fn text_list(value: &Value) -> Option<Vec<String>> {
    let Value::List(items) = value else {
        return None;
    };
    Some(
        items
            .iter()
            .filter_map(|item| match item {
                Value::Text(text) => Some(text.clone()),
                _ => None,
            })
            .collect(),
    )
}

fn regions_of(controller: &Controller) -> Vec<String> {
    let mut regions: Vec<String> = Vec::new();
    for category in &controller.tracker().checklist.categories {
        for item in &category.items {
            if let Some(chapter) = &item.chapter {
                if !regions.contains(chapter) {
                    regions.push(chapter.clone());
                }
            }
        }
    }
    regions
}

fn age_suffix(stage: &str) -> &'static str {
    if stage.ends_with("_Adult") {
        "_Adult"
    } else if stage.ends_with("_Child") {
        "_Child"
    } else {
        ""
    }
}

fn apply_logic(
    categories: &mut [TrackedCategory],
    checklist: &ChecklistFile,
    save: &GameDataFile,
    logic: &LogicFile,
    area_regions: &[String],
) -> (Vec<AvailableEntry>, bool) {
    let Ok(statuses) = evaluate_logic(logic, save, &rows_of(checklist)) else {
        return (Vec::new(), false);
    };
    let engine = Logic::new(logic, save);
    let here: Vec<String> = area_regions
        .iter()
        .map(|region| {
            engine
                .resolve_region(Some(region.as_str()))
                .unwrap_or_else(|| region.clone())
        })
        .collect();
    let mut available = Vec::new();
    for category in categories {
        for item in &mut category.items {
            let Some(status) = statuses.get(&item.id) else {
                continue;
            };
            if category.part == Part::A && !item.done && !status.ages.is_empty() {
                available.push(AvailableEntry {
                    id: item.id.clone(),
                    category_id: category.id.clone(),
                    category_label: category.label.clone(),
                    number: item.number,
                    name: item.name.clone(),
                    region: status.region.clone(),
                    ages: status.ages.clone(),
                    night: status.night,
                    unsure: status.unsure,
                    here: here.contains(&status.region),
                    uses: Some(requirement_labels(Some(logic), status.needs.as_deref())),
                    note: status.note.clone(),
                });
            }
            item.logic = Some(status.clone());
        }
    }
    available.sort_by(|a, b| b.here.cmp(&a.here).then_with(|| a.region.cmp(&b.region)));
    (available, engine.can_be_adult().unwrap_or(false))
}
