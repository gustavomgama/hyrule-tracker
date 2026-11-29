use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;

use app::live::nx2saria::{tracker_api_settings, ApiRead, Session};
use gamedata::parser::{parse_game_data, GameDataFile, TypeName, Value};
use serde_json::{json, Value as Json};

const KINDS: [(&str, usize); 6] = [
    ("Bool", 8),
    ("Int", 8),
    ("Enum", 8),
    ("String64", 68),
    ("String64Array", 0),
    ("Int64", 12),
];

fn reference() -> GameDataFile {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/gamedata/types.bin");
    let bytes = std::fs::read(path).expect("types.bin");
    parse_game_data(&bytes).expect("types.bin parses")
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn unhex(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() / 2);
    let mut high: Option<u8> = None;
    for c in text.chars() {
        let Some(digit) = c.to_digit(16) else {
            break;
        };
        match high.take() {
            Some(h) => out.push((h << 4) | digit as u8),
            None => high = Some(digit as u8),
        }
    }
    out
}

fn encode(reference: &GameDataFile, kind: &str) -> Vec<u8> {
    let mut bytes: Vec<u8> = Vec::new();
    for entry in reference.entries().filter(|e| e.ty.name() == kind) {
        bytes.extend_from_slice(&entry.hash.to_le_bytes());
        match (&entry.value, kind) {
            (Value::List(items), _) => {
                bytes.extend_from_slice(&(items.len() as u32).to_le_bytes());
                for item in items {
                    let Value::Text(text) = item else { continue };
                    let mut cell = [0u8; 64];
                    let raw = text.as_bytes();
                    let n = raw.len().min(63);
                    cell[..n].copy_from_slice(&raw[..n]);
                    bytes.extend_from_slice(&cell);
                }
            }
            (Value::Text(text), _) => {
                let mut cell = [0u8; 64];
                let raw = text.as_bytes();
                let n = raw.len().min(63);
                cell[..n].copy_from_slice(&raw[..n]);
                bytes.extend_from_slice(&cell);
            }
            (Value::Int(value), _) => bytes.extend_from_slice(&value.to_le_bytes()),
            (Value::UInt(value), _) => bytes.extend_from_slice(&value.to_le_bytes()),
            (Value::Int64(value), _) => bytes.extend_from_slice(&value.to_le_bytes()),
            (Value::Bool(value), _) => {
                bytes.extend_from_slice(&u32::from(*value).to_le_bytes());
            }
            _ => {}
        }
    }
    bytes
}

fn keys(reference: &GameDataFile) -> Vec<u8> {
    let mut bytes: Vec<u8> = Vec::new();
    for key in &reference.bool64 {
        bytes.extend_from_slice(&key.to_le_bytes());
        bytes.extend_from_slice(&[0, 0, 0, 0]);
        bytes.extend_from_slice(&[1, 0, 0, 0]);
    }
    bytes.extend_from_slice(&0xdead_beef_0000_0001u64.to_le_bytes());
    bytes.extend_from_slice(&[0x40, 0, 0, 0]);
    bytes.extend_from_slice(&[0, 0, 0, 0]);
    bytes
}

fn status(save_dir: &str, emulator: &str) -> Json {
    json!({
        "powered_on": true,
        "emulator": emulator,
        "game_version": "1.0.0",
        "api_version": 1,
        "methods": ["status", "nx2saria.state", "nx2saria.game_data"],
        "save_dir": save_dir,
    })
}

fn data(kind: &str, records: &[u8]) -> Json {
    let stride = KINDS
        .iter()
        .find(|(name, _)| *name == kind)
        .map_or(0, |(_, stride)| *stride);
    let count = records
        .len()
        .checked_div(stride)
        .unwrap_or(records.len() / 8);
    json!({
        "kind": kind,
        "format": 1,
        "count": count,
        "record_size": stride,
        "digest": format!("digest-{kind}"),
        "records": hex(records),
    })
}

fn serve(
    mut reply: impl FnMut(&str, &Json) -> Result<Json, (i64, String)> + Send + 'static,
) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut reader = BufReader::new(stream.try_clone().expect("clone"));
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                let request: Json = serde_json::from_str(&line).expect("request json");
                let method = request["method"].as_str().unwrap_or_default().to_string();
                let params = request.get("params").cloned().unwrap_or(Json::Null);
                let body = match reply(&method, &params) {
                    Ok(result) => json!({ "id": request["id"], "result": result }),
                    Err((code, message)) => {
                        json!({ "id": request["id"], "error": { "code": code, "message": message } })
                    }
                };
                if writeln!(stream, "{body}")
                    .and_then(|()| stream.flush())
                    .is_err()
                {
                    break;
                }
            }
        }
    });
    port
}

fn full_server(reference: &GameDataFile, status: Json) -> u16 {
    let answers: Vec<(&str, Json)> = KINDS
        .iter()
        .map(|(kind, _)| (*kind, data(kind, &encode(reference, kind))))
        .collect();
    let keys = data("Bool64bitKey", &keys(reference));
    serve(move |method, params| match method {
        "status" => Ok(status.clone()),
        "nx2saria.state" => Ok(json!({
            "area": "Hyrule Field",
            "player": {
                "x": 1234.5678,
                "y": 100.0,
                "z": -78.9012,
                "rotation": [0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0],
            },
        })),
        "nx2saria.game_data" => {
            let kind = params["kind"].as_str().unwrap_or_default();
            if kind == "Bool64bitKey" {
                return Ok(keys.clone());
            }
            answers
                .iter()
                .find(|(name, _)| *name == kind)
                .map(|(_, answer)| answer.clone())
                .ok_or((-32601, format!("no kind {kind}")))
        }
        other => Err((-32601, format!("unknown method {other}"))),
    })
}

fn open(reference: &GameDataFile) -> Session {
    let port = full_server(reference, status("C:/saves", "nx2saria"));
    Session::open(port).expect("the fake tracker answers")
}

#[test]
fn open_reads_status() {
    let reference = reference();
    let session = open(&reference);
    assert_eq!(session.save_dir(), Some("C:/saves"));
}

#[test]
fn open_rejects_another_game() {
    let reference = reference();
    let port = full_server(&reference, status("C:/saves", "dolphin"));
    assert!(Session::open(port).is_none());
}

#[test]
fn open_rejects_a_closed_port() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    drop(listener);
    assert!(Session::open(port).is_none());
}

#[test]
fn player_rounds_and_carries_the_scene() {
    let reference = reference();
    let mut session = open(&reference);
    let player = session.player().expect("player answers").expect("a player");
    assert_eq!(player.scene.as_deref(), Some("Hyrule Field"));
    assert!((player.pos.x - 1234.57).abs() < 1e-9, "{}", player.pos.x);
    assert!((player.pos.y - 100.0).abs() < 1e-9, "{}", player.pos.y);
    assert!((player.pos.z + 78.9).abs() < 1e-9, "{}", player.pos.z);
    assert!((player.pos.yaw - 90.0).abs() < 1e-9, "{}", player.pos.yaw);
}

#[test]
fn read_overlays_the_reference() {
    let reference = reference();
    let mut session = open(&reference);
    let watch: BTreeSet<u32> = BTreeSet::new();
    let read = match session.read(&reference, &watch).expect("read answers") {
        ApiRead::Live { read, .. } => read,
        other => panic!("expected a live read, got {other:?}"),
    };
    assert!(read.raw.is_empty());
    assert!(read.resettable_known);
    assert!(read.resettable.contains(&0xdead_beef_0000_0001));
    let booleans = read
        .agreement
        .iter()
        .find(|a| a.kind == Some(app::live::tables::AgreementKind::Bool))
        .expect("a bool agreement");
    assert!(booleans.checked > 0, "the fixture has bool entries");
    assert_eq!(booleans.agree, booleans.checked);
    let keys = read
        .agreement
        .iter()
        .find(|a| a.kind == Some(app::live::tables::AgreementKind::Bool64bitKey))
        .expect("a key agreement");
    assert_eq!(keys.agree, keys.checked);
    assert_eq!(read.data.bool64, reference.bool64);
}

#[test]
fn read_keeps_the_cached_values_when_the_digest_matches() {
    let reference = reference();
    let answers: Vec<(&str, Json)> = KINDS
        .iter()
        .map(|(kind, _)| (*kind, data(kind, &encode(&reference, kind))))
        .collect();
    let keys = data("Bool64bitKey", &keys(&reference));
    let port = serve(move |method, params| match method {
        "status" => Ok(status("", "nx2saria")),
        "nx2saria.game_data" => {
            let kind = params["kind"].as_str().unwrap_or_default();
            if kind == "Bool64bitKey" {
                return Ok(keys.clone());
            }
            if params.get("if_digest").is_some() {
                return Ok(json!({
                    "kind": kind,
                    "format": 1,
                    "digest": format!("digest-{kind}"),
                    "unchanged": true,
                }));
            }
            answers
                .iter()
                .find(|(name, _)| *name == kind)
                .map(|(_, answer)| answer.clone())
                .ok_or((-32601, format!("no kind {kind}")))
        }
        other => Err((-32601, format!("unknown method {other}"))),
    });
    let mut session = Session::open(port).expect("open");
    let watch: BTreeSet<u32> = BTreeSet::new();
    let first = match session.read(&reference, &watch).expect("first read") {
        ApiRead::Live { print, read } => (print, read),
        other => panic!("expected a live read, got {other:?}"),
    };
    let second = match session.read(&reference, &watch).expect("second read") {
        ApiRead::Live { print, read } => (print, read),
        other => panic!("expected a live read, got {other:?}"),
    };
    assert_eq!(first.0, second.0);
    for entry in reference.entries() {
        assert_eq!(
            second.1.data.entry(entry.hash).map(|found| &found.value),
            Some(&entry.value),
            "{:?}",
            entry.hash
        );
    }
}

#[test]
fn read_waits_when_a_required_kind_refuses() {
    let reference = reference();
    let port = serve(move |method, params| match method {
        "status" => Ok(status("", "nx2saria")),
        "nx2saria.game_data" => {
            let kind = params["kind"].as_str().unwrap_or_default();
            if kind == "Bool" {
                return Err((-32002, "no tables yet".to_string()));
            }
            Ok(data(kind, &[]))
        }
        other => Err((-32601, format!("unknown method {other}"))),
    });
    let mut session = Session::open(port).expect("open");
    let read = session
        .read(&reference, &BTreeSet::new())
        .expect("read answers");
    assert!(matches!(read, ApiRead::Wait), "got {read:?}");
}

#[test]
fn read_skips_an_optional_kind_that_refuses() {
    let reference = reference();
    let port = serve(move |method, params| match method {
        "status" => Ok(status("", "nx2saria")),
        "nx2saria.game_data" => {
            let kind = params["kind"].as_str().unwrap_or_default();
            if kind == "Int64" {
                return Err((-32002, "no tables yet".to_string()));
            }
            Ok(data(kind, &[]))
        }
        other => Err((-32601, format!("unknown method {other}"))),
    });
    let mut session = Session::open(port).expect("open");
    let read = match session
        .read(&reference, &BTreeSet::new())
        .expect("read answers")
    {
        ApiRead::Live { read, .. } => read,
        other => panic!("expected a live read, got {other:?}"),
    };
    for entry in reference.entries().filter(|e| e.ty == TypeName::Int64) {
        assert_eq!(read.data.entry(entry.hash), Some(entry));
    }
}

#[test]
fn read_reports_an_unsupported_format() {
    let called: std::sync::Arc<std::sync::atomic::AtomicUsize> = Default::default();
    let seen = called.clone();
    let port = serve(move |method, params| match method {
        "status" => Ok(status("", "nx2saria")),
        "nx2saria.game_data" => {
            seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let kind = params["kind"].as_str().unwrap_or_default();
            Ok(json!({ "kind": kind, "format": 2, "digest": "x" }))
        }
        other => Err((-32601, format!("unknown method {other}"))),
    });
    let mut session = Session::open(port).expect("open");
    let read = session
        .read(&reference(), &BTreeSet::new())
        .expect("read answers");
    assert!(matches!(read, ApiRead::Unsupported), "got {read:?}");
}

#[test]
fn settings_read_the_ini() {
    let settings = tracker_api_settings("; a comment\ntracker_api = 1\ntracker_api_port = 7000\n");
    assert!(settings.on);
    assert_eq!(settings.port, 7000);
    let settings = tracker_api_settings("tracker_api=0");
    assert!(!settings.on);
    assert_eq!(settings.port, 6545);
    let settings = tracker_api_settings("tracker_api_port = 99\n");
    assert_eq!(settings.port, 6545);
    assert!(!settings.on);
}

#[test]
fn unhex_round_trips() {
    assert_eq!(unhex(&hex(&[0x00, 0x0f, 0xff])), vec![0x00, 0x0f, 0xff]);
}
