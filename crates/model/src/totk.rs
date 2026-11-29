use std::collections::{BTreeMap, HashMap};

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
    pub counts: BTreeMap<WorldCategory, f64>,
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

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum HashKey {
    Hash(u32),
    Name(String),
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IslandRule {
    pub key: HashKey,
    #[serde(default)]
    pub values: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IslandObjective {
    pub id: String,
    #[serde(default)]
    pub rule: Option<IslandRule>,
    #[serde(default)]
    pub found: Option<IslandRule>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IslandStep {
    pub id: String,
    #[serde(default)]
    pub rule: Option<IslandRule>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct IslandBounds {
    pub west: f64,
    pub east: f64,
    pub north: f64,
    pub south: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct IslandData {
    pub objectives: Vec<IslandObjective>,
    pub guide: Vec<IslandStep>,
    pub shrines: Vec<IslandObjective>,
    pub bounds: IslandBounds,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldItem {
    pub id: String,
    pub category: String,
    #[serde(default)]
    pub tracking: Option<String>,
    #[serde(default)]
    pub key: Option<HashKey>,
    #[serde(default)]
    pub found: Option<HashKey>,
    #[serde(default)]
    pub values: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TotkProgress {
    pub marks: HashMap<String, IslandMark>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<IslandPoint>,
    pub unverified_format: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BotwProgress {
    pub world: WorldProgress,
    pub unverified_format: bool,
}
