use std::collections::HashMap;

use model::tracker::{CategoryKind, Part};
use serde::Deserialize;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChecklistFile {
    pub categories: Vec<ChecklistCategory>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChecklistCategory {
    pub id: String,
    pub label: String,
    pub part: Part,
    pub counts_toward100: bool,
    pub kind: CategoryKind,
    #[serde(default)]
    pub max: Option<f64>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub items: Vec<ChecklistItem>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChecklistItem {
    pub id: String,
    pub number: f64,
    pub name: String,
    #[serde(default)]
    pub chapter: Option<String>,
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default)]
    pub requirement: Option<String>,
    #[serde(default)]
    pub details: Option<HashMap<String, String>>,
    #[serde(default)]
    pub new_in_remake: Option<bool>,
    pub icon_id: String,
    #[serde(rename = "where", default)]
    pub where_: Option<String>,
}
