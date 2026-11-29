use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NamedCount {
    pub name: String,
    pub count: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NamedSeconds {
    pub name: String,
    pub seconds: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayDay {
    pub enemies: f64,
    pub enemy_names: Vec<NamedCount>,
    pub damage: f64,
    pub hits: f64,
    pub songs: Vec<NamedCount>,
    pub areas: Vec<NamedSeconds>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayLogSummary {
    pub from_ms: f64,
    pub to_ms: f64,
    pub days: HashMap<String, PlayDay>,
}
