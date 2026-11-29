use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::atlas::AtlasStatus;
use crate::companion::{ChestPlacement, CompanionProgress, WorldMarker};
use crate::geometry::{Point, Vec3};
use crate::playlog::PlayLogSummary;
use crate::totk::TotkIslandState;
use crate::tracker::{
    Activity, AvailableEntry, ChangeReport, ChangeRow, Placeholder, ProfileSummary, SlotSummary,
    Source, Summary, Toast, TrackedCategory,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppStatus {
    Ok,
    NoFolder,
    NoSlots,
    Error,
    Loading,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SlotMode {
    Recent,
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OverlayMode {
    Counters,
    Remaining,
    Available,
    Map,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LiveStatus {
    Off,
    Unavailable,
    #[serde(rename = "no-game")]
    NoGame,
    Searching,
    Waiting,
    Live,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdateStatus {
    Idle,
    Available,
    Downloading,
    Ready,
    Error,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    pub source: Source,
    pub place_id: String,
    pub map_id: Option<String>,
    pub at: Option<Point>,
    pub world: Point,
    pub yaw: f64,
    pub pos: Vec3,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub file: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotDiff {
    pub from: String,
    pub to: String,
    pub rows: Vec<ChangeRow>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hotkeys {
    pub toggle_overlay: String,
    pub lock_overlay: String,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeLogConfig {
    pub enabled: bool,
    pub dir: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayState {
    pub visible: bool,
    pub locked: bool,
    pub opacity: f64,
    pub mode: OverlayMode,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanState {
    pub enabled: bool,
    pub port: f64,
    pub urls: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_networks: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveInfo {
    pub status: LiveStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail_values: Option<HashMap<String, Placeholder>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveState {
    #[serde(flatten)]
    pub info: LiveInfo,
    pub using: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentifyCandidate {
    pub id: String,
    pub number: f64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentifyRequest {
    pub id: String,
    pub category_label: String,
    pub area: String,
    pub flags: Vec<String>,
    pub pick: f64,
    pub candidates: Vec<IdentifyCandidate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub others: Option<Vec<IdentifyCandidate>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShowParts {
    #[serde(rename = "B")]
    pub b: bool,
    #[serde(rename = "C")]
    pub c: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiPrefs {
    pub hide_collected: bool,
    pub hidden_categories: Vec<String>,
    pub collapsed: Vec<String>,
    pub show_parts: ShowParts,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteItem {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteSection {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub items: Vec<NoteItem>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateState {
    pub status: UpdateStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub percent: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<Vec<NoteSection>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    pub status: AppStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totk: Option<TotkIslandState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub botw: Option<TotkIslandState>,
    pub easter_eggs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_read_error: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_values: Option<HashMap<String, Placeholder>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_dir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub companion: Option<CompanionProgress>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placements: Option<HashMap<String, Vec<ChestPlacement>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world_markers: Option<HashMap<String, WorldMarker>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub atlas_status: Option<HashMap<String, AtlasStatus>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub atlas_manual: Option<HashMap<String, bool>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub atlas_links: Option<HashMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity: Option<Vec<Activity>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub play_log: Option<PlayLogSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_image: Option<String>,
    pub slots: Vec<SlotSummary>,
    pub profiles: Vec<ProfileSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_profile: Option<String>,
    pub slot_mode: SlotMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_slot: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<Summary>,
    pub categories: Vec<TrackedCategory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_changes: Option<ChangeReport>,
    pub snapshots: Vec<Snapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot_diff: Option<SnapshotDiff>,
    pub toasts: Vec<Toast>,
    pub dev_panel: bool,
    pub version: String,
    pub area_regions: Vec<String>,
    pub available: Vec<AvailableEntry>,
    pub can_be_adult: bool,
    pub identify: Vec<IdentifyRequest>,
    pub learned_count: f64,
    pub overlay: OverlayState,
    pub hotkeys: Hotkeys,
    pub live: LiveState,
    pub change_log: ChangeLogConfig,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lan: Option<LanState>,
}
