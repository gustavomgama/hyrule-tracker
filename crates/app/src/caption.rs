use std::fs;
use std::path::Path;

use gamedata::parser::{parse_game_data, TypeName, Value};

pub fn read_area(path: &Path) -> Option<String> {
    let buffer = fs::read(path).ok()?;
    let file = parse_game_data(&buffer).ok()?;
    let mut first: Option<String> = None;
    let mut with_slash: Option<String> = None;
    for entry in file.entries() {
        if entry.ty != TypeName::String64 {
            continue;
        }
        let Value::Text(text) = &entry.value else {
            continue;
        };
        if with_slash.is_none() && text.contains('/') {
            with_slash = Some(text.clone());
        }
        if first.is_none() {
            first = Some(text.clone());
        }
    }
    with_slash.or(first)
}
