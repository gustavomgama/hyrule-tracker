use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::geometry::Point;
use crate::tracker::Age;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldMarker {
    pub stage: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub era: Option<Age>,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChestPlacement {
    pub hash: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub era: Option<Age>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin: Option<Point>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StageProgress {
    pub label: String,
    pub done: bool,
    pub started: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterProgress {
    pub id: String,
    pub title: String,
    pub stages: Vec<StageProgress>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrialProgress {
    pub id: String,
    pub label: String,
    pub done: bool,
    pub frames: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RematchProgress {
    pub id: String,
    pub frames: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanionProgress {
    pub rupees: Option<f64>,
    pub play_seconds: Option<f64>,
    pub jumps: Option<f64>,
    pub rolls: Option<f64>,
    pub swings: Option<f64>,
    pub enemies: Option<f64>,
    pub visited: Vec<String>,
    pub mask_sales: Option<f64>,
    pub minigame_scores: HashMap<String, Option<f64>>,
    pub trials: Vec<TrialProgress>,
    pub rematches: Vec<RematchProgress>,
    pub chapters: Vec<ChapterProgress>,
}
