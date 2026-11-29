use std::collections::HashMap;

use serde::{Deserialize, Serialize};

pub type IslandText = [String; 2];
pub type IslandPoint = [f64; 2];
pub type WorldCategory = String;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IslandMark {
    Unknown,
    Pending,
    Found,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorldLayer {
    Sky,
    Surface,
    Depths,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IslandStatus {
    Unlinked,
    Waiting,
    Ok,
    Error,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldPlayer {
    pub at: IslandPoint,
    pub layer: WorldLayer,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldProgress {
    pub marks: HashMap<String, IslandMark>,
    pub first_steps: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<WorldPlayer>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TotkHistoryEntry {
    pub at: f64,
    pub counts: HashMap<WorldCategory, f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TotkIslandState {
    pub status: IslandStatus,
    pub slots: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_slot: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned_slot: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<f64>,
    pub marks: HashMap<String, IslandMark>,
    pub manual: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<IslandPoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unverified_format: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world: Option<WorldProgress>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<Vec<TotkHistoryEntry>>,
}
