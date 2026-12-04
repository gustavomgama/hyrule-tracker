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
        let checklist = match read_optional(app_dir, "checklist.local.json")? {
            Some(local) => local,
            None => read(app_dir, "checklist.json")?,
        };
        let mapping = read(app_dir, "save-mapping.json")?;
        let logic = read(app_dir, "logic.json")?;
        let companion = read(app_dir, "companion.json")?;
        let descriptions = read_optional(app_dir, "descriptions.json")?;
        assemble(
            &checklist,
            &mapping,
            &logic,
            &companion,
            descriptions.as_deref(),
        )
    }

    pub fn embedded() -> Result<Self, String> {
        assemble(
            include_str!("../../../data/checklist.json"),
            include_str!("../../../data/save-mapping.json"),
            include_str!("../../../data/logic.json"),
            include_str!("../../../data/companion.json"),
            Some(include_str!("../../../data/descriptions.json")),
        )
    }
}

fn assemble(
    checklist: &str,
    mapping: &str,
    logic: &str,
    companion: &str,
    descriptions: Option<&str>,
) -> Result<Dataset, String> {
    let mut checklist: ChecklistFile = parse("checklist.json", checklist)?;
    let mut mapping: MappingFile = parse("save-mapping.json", mapping)?;
    let logic: LogicFile = parse("logic.json", logic)?;
    let companion: CompanionData = parse("companion.json", companion)?;
    if let Some(descriptions) = descriptions {
        let descriptions: DescriptionsFile = parse("descriptions.json", descriptions)?;
        checklist = apply_descriptions(&checklist, &descriptions);
    }
    extend_checklist(&mut checklist, &mut mapping, &companion);
    Ok(Dataset {
        checklist,
        mapping,
        logic,
    })
}

fn parse<T: serde::de::DeserializeOwned>(name: &str, body: &str) -> Result<T, String> {
    serde_json::from_str(body).map_err(|error| format!("data/{name}: {error}"))
}

fn read_optional(app_dir: &Path, name: &str) -> Result<Option<String>, String> {
    if !app_dir.join("data").join(name).exists() {
        return Ok(None);
    }
    read(app_dir, name).map(Some)
}

fn read(app_dir: &Path, name: &str) -> Result<String, String> {
    fs::read_to_string(app_dir.join("data").join(name))
        .map_err(|error| format!("data/{name}: {error}"))
}
