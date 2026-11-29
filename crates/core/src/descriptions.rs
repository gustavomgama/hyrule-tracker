use std::collections::HashMap;

use serde::Deserialize;

use crate::checklist::ChecklistFile;

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DescriptionsFile {
    pub rows: HashMap<String, DescriptionRow>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DescriptionRow {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(rename = "where")]
    pub where_: String,
}

pub fn apply_descriptions(checklist: &ChecklistFile, file: &DescriptionsFile) -> ChecklistFile {
    let mut out = checklist.clone();
    for category in &mut out.categories {
        for item in &mut category.items {
            let Some(row) = file.rows.get(&item.id) else {
                continue;
            };
            item.where_ = Some(row.where_.clone());
            if let Some(title) = &row.title {
                item.name = match &item.chapter {
                    Some(chapter) => format!("{chapter}: {title}"),
                    None => title.clone(),
                };
            }
        }
    }
    out
}
