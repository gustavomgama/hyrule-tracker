use std::fs;
use std::path::PathBuf;

use gamedata::crc32::crc32_str;
use gamedata::parser::parse_game_data;
use htcore::totk::{read_botw_progress, read_totk_island, read_totk_world};
use model::totk::{IslandData, WorldItem};
use serde::Deserialize;
use serde_json::Value;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/totk")
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_json<T: serde::de::DeserializeOwned>(path: &PathBuf) -> T {
    let body = fs::read_to_string(path).expect("fixture json");
    serde_json::from_str(&body).expect("fixture json shape")
}

#[derive(Deserialize)]
struct Case {
    name: String,
    kind: String,
    save: String,
    #[serde(default)]
    expect: Option<Value>,
    #[serde(default)]
    error: Option<String>,
}

fn value_of<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).expect("progress serialises")
}

fn run(
    case: &Case,
    island: &IslandData,
    world: &[WorldItem],
    botw: &[WorldItem],
) -> Result<Value, String> {
    let bytes = fs::read(dir().join(&case.save)).expect("save fixture");
    match case.kind.as_str() {
        "island" => {
            read_totk_island(&parse_game_data(&bytes).expect("save parses"), island).map(value_of)
        }
        "world" => Ok(value_of(read_totk_world(
            &parse_game_data(&bytes).expect("save parses"),
            world,
        ))),
        "botw" => read_botw_progress(&bytes, botw).map(value_of),
        other => panic!("unknown kind {other}"),
    }
}

fn diff(actual: &Value, expected: &Value, path: &str) -> Option<String> {
    match (actual, expected) {
        (Value::Number(actual), Value::Number(expected)) => {
            let got = actual.as_f64().unwrap_or(f64::NAN);
            let want = expected.as_f64().unwrap_or(f64::NAN);
            ((got - want).abs() > 1e-6).then(|| format!("{path}: {got} != {want}"))
        }
        (Value::Array(actual), Value::Array(expected)) => {
            if actual.len() != expected.len() {
                return Some(format!(
                    "{path}: {} entries != {}",
                    actual.len(),
                    expected.len()
                ));
            }
            actual
                .iter()
                .zip(expected)
                .enumerate()
                .find_map(|(at, (actual, expected))| {
                    diff(actual, expected, &format!("{path}[{at}]"))
                })
        }
        (Value::Object(actual), Value::Object(expected)) => {
            for (key, value) in actual {
                let Some(other) = expected.get(key) else {
                    return Some(format!("{path}.{key}: unexpected"));
                };
                if let Some(found) = diff(value, other, &format!("{path}.{key}")) {
                    return Some(found);
                }
            }
            expected
                .keys()
                .find(|key| !actual.contains_key(*key))
                .map(|key| format!("{path}.{key}: missing"))
        }
        _ => (actual != expected).then(|| format!("{path}: {actual} != {expected}")),
    }
}

#[test]
fn totk_matches_golden() {
    let island: IslandData = read_json(&root().join("data/totk-island.json"));
    let world: Vec<WorldItem> = read_json(&root().join("data/totk-world.json"));
    let botw: Vec<WorldItem> = read_json(&root().join("data/botw-world.json"));
    let cases: Vec<Case> = read_json(&dir().join("cases.json"));
    assert!(!cases.is_empty(), "no fixtures");
    for case in &cases {
        let actual = run(case, &island, &world, &botw);
        match (&case.error, &case.expect) {
            (Some(error), _) => {
                let Err(message) = actual else {
                    panic!("{}: expected the error {error}, got a result", case.name);
                };
                assert_eq!(&message, error, "{}: error message", case.name);
            }
            (None, Some(expect)) => {
                let Ok(actual) = actual else {
                    panic!("{}: expected a result", case.name);
                };
                assert_eq!(
                    diff(&actual, expect, &case.name),
                    None,
                    "{}: output",
                    case.name
                );
            }
            (None, None) => panic!("{}: case carries neither expect nor error", case.name),
        }
    }
}

#[test]
fn crc32_matches_recorded_vectors() {
    let vectors = [
        ("", 0u32),
        ("123456789", 0xcbf4_3926),
        ("Player_Child", 0x4431_db93),
        ("CurrentRupee", 0x2314_9bf8),
        ("PlayerSavePos", 0xa40b_a103),
        ("PlayerSavePosMapType", 0xd913_b769),
        ("FirstTower_Activated", 0xe87b_bc20),
    ];
    for (text, want) in vectors {
        assert_eq!(crc32_str(text), want, "{text}");
    }
}
