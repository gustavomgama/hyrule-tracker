use std::collections::{HashMap, HashSet};

use serde::Deserialize;

use crate::companion::LOCAL_NAMES;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiscoveryKind {
    Detail,
    Interaction,
    Dialogue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiscoveryAge {
    Child,
    Adult,
    Both,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DiscoveryText {
    pub title: String,
    pub hint: String,
    pub solution: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Discovery {
    pub id: String,
    pub region: String,
    pub kind: DiscoveryKind,
    #[serde(default)]
    pub age: Option<DiscoveryAge>,
    #[serde(default)]
    pub early: Option<bool>,
    pub text: HashMap<String, DiscoveryText>,
    pub sources: Vec<String>,
}

pub fn lint_discoveries(discoveries: &[Discovery]) -> Vec<String> {
    let mut errs = Vec::new();
    if discoveries.is_empty() {
        errs.push("no discoveries".to_string());
        return errs;
    }
    let mut seen: HashSet<&str> = HashSet::new();
    for entry in discoveries {
        let id = entry.id.as_str();
        if !seen.insert(id) {
            errs.push(format!("duplicate discovery id \"{id}\""));
        }
        if !is_slug(id) {
            errs.push(format!("discovery {id}: id is not a slug"));
        }
        if !LOCAL_NAMES.iter().any(|(_, label)| *label == entry.region) {
            errs.push(format!(
                "discovery {id}: unknown region \"{}\"",
                entry.region
            ));
        }
        if entry.sources.is_empty() {
            errs.push(format!("discovery {id}: no sources"));
        }
        for source in &entry.sources {
            if !is_https(source) {
                errs.push(format!("discovery {id}: source is not https: \"{source}\""));
            }
        }
        for locale in ["pt", "en", "es"] {
            let Some(text) = entry.text.get(locale) else {
                errs.push(format!("discovery {id}: no {locale} text"));
                continue;
            };
            for (field, value) in [
                ("title", &text.title),
                ("hint", &text.hint),
                ("solution", &text.solution),
            ] {
                if value.trim().is_empty() {
                    errs.push(format!("discovery {id}: {locale} {field} is empty"));
                }
            }
        }
    }
    errs
}

fn is_slug(id: &str) -> bool {
    !id.is_empty()
        && id.split('-').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

fn is_https(source: &str) -> bool {
    let Some(rest) = source.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.is_empty()
        && !source.chars().any(char::is_whitespace)
        && host.starts_with(|c: char| c.is_ascii_alphanumeric())
}
