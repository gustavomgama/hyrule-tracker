use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;

use model::tracker::ChangeRow;
use serde::Serialize;
use serde_json::Value;

use crate::clock;

const MAX_UNKNOWN: usize = 150;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
pub enum LogEntry {
    Change {
        source: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        slot: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        area: Option<String>,
        known: Vec<ChangeRow>,
        unknown: Vec<ChangeRow>,
        unknown_total: usize,
    },
    Identify {
        how: String,
        items: Vec<String>,
        flags: Vec<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        area: Option<String>,
    },
    Manual {
        item: String,
        ticked: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        slot: Option<String>,
    },
    Source {
        status: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
    },
}

pub struct ChangeLog {
    pub dir: PathBuf,
    pub enabled: bool,
}

impl ChangeLog {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            enabled: true,
        }
    }

    pub fn file(&self, at_ms: u64) -> PathBuf {
        let (year, month) = clock::year_month(at_ms);
        self.dir.join(format!("changes-{year:04}-{month:02}.jsonl"))
    }

    pub fn write(&self, entry: &LogEntry, at_ms: u64) -> io::Result<()> {
        if !self.enabled {
            return Ok(());
        }
        let mut entry = entry.clone();
        if let LogEntry::Change { unknown, .. } = &mut entry {
            unknown.truncate(MAX_UNKNOWN);
        }
        let mut value = serde_json::to_value(&entry)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        if let Value::Object(fields) = &mut value {
            fields.insert("at".to_string(), Value::String(clock::iso8601(at_ms)));
        }
        fs::create_dir_all(&self.dir)?;
        let mut line = value.to_string();
        line.push('\n');
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.file(at_ms))?
            .write_all(line.as_bytes())
    }
}
