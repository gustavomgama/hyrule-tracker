use std::path::PathBuf;

use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;

use model::state::{AppState, UiPrefs, UpdateState};
use model::tracker::TrackedCategory;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/model")
}

fn read(name: &str) -> Value {
    let path = dir().join(name);
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

fn normalize(value: Value) -> Value {
    match value {
        Value::Number(number) => Value::from(
            number
                .as_f64()
                .unwrap_or_else(|| panic!("number {number} is not an f64")),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(normalize).collect()),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, v)| (key, normalize(v)))
                .collect(),
        ),
        other => other,
    }
}

fn first_diff(recorded: &Value, written: &Value, path: &str) -> Option<String> {
    match (recorded, written) {
        (Value::Object(a), Value::Object(b)) => {
            for (key, value) in a {
                match b.get(key) {
                    Some(other) => {
                        if let Some(diff) = first_diff(value, other, &format!("{path}.{key}")) {
                            return Some(diff);
                        }
                    }
                    None => return Some(format!("{path}.{key}: recorded, not written")),
                }
            }
            b.keys()
                .find(|key| !a.contains_key(*key))
                .map(|key| format!("{path}.{key}: written, not recorded"))
        }
        (Value::Array(a), Value::Array(b)) => {
            for (index, value) in a.iter().enumerate() {
                match b.get(index) {
                    Some(other) => {
                        if let Some(diff) = first_diff(value, other, &format!("{path}[{index}]")) {
                            return Some(diff);
                        }
                    }
                    None => return Some(format!("{path}[{index}]: recorded, not written")),
                }
            }
            (b.len() > a.len()).then(|| format!("{path}[{}]: written, not recorded", a.len()))
        }
        (a, b) if a == b => None,
        (a, b) => Some(format!("{path}: recorded {a}, written {b}")),
    }
}

fn round_trip<T: Serialize + DeserializeOwned>(fixture: &str) {
    let recorded = read(fixture);
    let model: T = serde_json::from_value(recorded.clone())
        .unwrap_or_else(|err| panic!("{fixture} did not deserialize: {err}"));
    let written = serde_json::to_value(&model)
        .unwrap_or_else(|err| panic!("{fixture} did not serialize: {err}"));
    let recorded = normalize(recorded);
    let written = normalize(written);
    if let Some(diff) = first_diff(&recorded, &written, "") {
        panic!("{fixture} did not round-trip: {diff}");
    }
}

fn recorded_fixtures() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir())
        .unwrap_or_else(|err| panic!("{}: {err}", dir().display()))
        .map(|entry| entry.expect("directory entry").file_name())
        .filter_map(|name| name.into_string().ok())
        .filter(|name| name.ends_with(".json"))
        .collect();
    names.sort();
    names
}

macro_rules! covered {
    ($(($ty:ty, $fixture:literal)),* $(,)?) => {
        fn round_trip_all() {
            $(round_trip::<$ty>($fixture);)*
        }

        const COVERED: &[&str] = &[$($fixture),*];
    };
}

covered![
    (AppState, "app-state.json"),
    (AppState, "app-state-minimal.json"),
    (TrackedCategory, "tracked-counter.json"),
    (UiPrefs, "ui-prefs.json"),
    (UpdateState, "update-state.json"),
];

#[test]
fn fixtures_round_trip() {
    round_trip_all();
}

#[test]
fn every_fixture_is_covered() {
    let mut expected: Vec<String> = COVERED.iter().map(|name| name.to_string()).collect();
    expected.sort();
    assert_eq!(recorded_fixtures(), expected);
}
