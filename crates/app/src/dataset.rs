use std::fs;
use std::path::Path;

use htcore::{
    apply_descriptions, extend_checklist, ChecklistFile, CompanionData, DescriptionsFile,
    LogicFile, MappingFile,
};

pub struct Dataset {
    pub checklist: ChecklistFile,
    pub mapping: MappingFile,
    pub logic: LogicFile,
}

impl Dataset {
    pub fn load(app_dir: &Path) -> Result<Self, String> {
        let mut checklist: ChecklistFile = match read_optional(app_dir, "checklist.local.json")? {
            Some(local) => local,
            None => read(app_dir, "checklist.json")?,
        };
        let mut mapping: MappingFile = read(app_dir, "save-mapping.json")?;
        let logic: LogicFile = read(app_dir, "logic.json")?;
        let companion: CompanionData = read(app_dir, "companion.json")?;
        if let Some(descriptions) = read_optional::<DescriptionsFile>(app_dir, "descriptions.json")?
        {
            checklist = apply_descriptions(&checklist, &descriptions);
        }
        extend_checklist(&mut checklist, &mut mapping, &companion);
        Ok(Self {
            checklist,
            mapping,
            logic,
        })
    }
}

fn read<T: serde::de::DeserializeOwned>(app_dir: &Path, name: &str) -> Result<T, String> {
    let body = body(app_dir, name)?;
    serde_json::from_str(&body).map_err(|error| format!("data/{name}: {error}"))
}

fn read_optional<T: serde::de::DeserializeOwned>(
    app_dir: &Path,
    name: &str,
) -> Result<Option<T>, String> {
    if !app_dir.join("data").join(name).exists() {
        return Ok(None);
    }
    read(app_dir, name).map(Some)
}

fn body(app_dir: &Path, name: &str) -> Result<String, String> {
    fs::read_to_string(app_dir.join("data").join(name))
        .map_err(|error| format!("data/{name}: {error}"))
}
