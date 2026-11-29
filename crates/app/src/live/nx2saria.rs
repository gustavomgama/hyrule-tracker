use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::{ErrorKind, Read as _, Write as _};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::time::Duration;

use gamedata::parser::{Entry, GameDataFile, TypeName, Value};
use model::position::PlayerPosition;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value as Json};

use super::player::LivePlayer;
use super::tables::{Agreement, AgreementKind, LiveRead, LOCATION_KEY};

pub const NX2SARIA_PORT: u16 = 6545;
pub const API_KINDS: [&str; 6] = ["Bool", "Int", "Enum", "String64", "String64Array", "Int64"];
const OPTIONAL_KINDS: [&str; 3] = ["String64", "String64Array", "Int64"];
pub const GAME_DATA_FORMAT: u32 = 1;
const NOT_NOW: i64 = -32002;
const UNSUPPORTED: i64 = -32003;
const MAX_LINE: usize = 16 << 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApiError {
    pub message: String,
    pub code: Option<i64>,
}

impl ApiError {
    fn new(message: impl Into<String>) -> Self {
        ApiError {
            message: message.into(),
            code: None,
        }
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ApiError {}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Status {
    #[serde(default)]
    pub powered_on: bool,
    #[serde(default)]
    pub emulator: String,
    #[serde(default)]
    pub game_version: String,
    #[serde(default)]
    pub api_version: i64,
    #[serde(default)]
    pub methods: Vec<String>,
    #[serde(default)]
    pub save_dir: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ApiState {
    #[serde(default)]
    pub area: Option<String>,
    #[serde(default)]
    pub player: Option<ApiPlayer>,
    #[serde(default)]
    pub game_data: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ApiPlayer {
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub z: f64,
    #[serde(default)]
    pub rotation: Option<Vec<f64>>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct GameDataAnswer {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub format: Option<u32>,
    #[serde(default)]
    pub count: u64,
    #[serde(default)]
    pub record_size: usize,
    #[serde(default)]
    pub digest: String,
    #[serde(default)]
    pub records: Option<String>,
    #[serde(default)]
    pub unchanged: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApiSettings {
    pub on: bool,
    pub port: u16,
}

pub fn tracker_api_settings(ini: &str) -> ApiSettings {
    let mut on = false;
    let mut port = NX2SARIA_PORT;
    for raw in ini.lines() {
        let line = raw.split(['#', ';']).next().unwrap_or_default().trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        if value.is_empty() || value.contains(char::is_whitespace) {
            continue;
        }
        match key.as_str() {
            "tracker_api" => on = value == "1",
            "tracker_api_port" => {
                if let Ok(n) = value.parse::<u32>() {
                    if (1024..=65535).contains(&n) {
                        port = n as u16;
                    }
                }
            }
            _ => {}
        }
    }
    ApiSettings { on, port }
}

pub fn is_nx2saria(status: Option<&Status>) -> bool {
    status.is_some_and(|status| {
        status.emulator == "nx2saria"
            && status.api_version >= 1
            && status.methods.iter().any(|m| m == "nx2saria.game_data")
    })
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ApiKeys {
    pub set: BTreeSet<u64>,
    pub resettable: BTreeSet<u64>,
}

pub fn decode_records(answer: &GameDataAnswer) -> BTreeMap<u32, Value> {
    let mut out = BTreeMap::new();
    let bytes = hex_bytes(answer.records.as_deref().unwrap_or_default());
    if answer.kind == "String64Array" {
        let mut at = 0usize;
        while at + 8 <= bytes.len() {
            let hash = u32_at(&bytes, at);
            let count = u32_at(&bytes, at + 4) as usize;
            let mut list = Vec::new();
            let mut i = 0usize;
            while i < count && at + 8 + (i + 1) * 64 <= bytes.len() {
                list.push(Value::Text(text_of(
                    &bytes[at + 8 + i * 64..at + 8 + (i + 1) * 64],
                )));
                i += 1;
            }
            out.insert(hash, Value::List(list));
            at += 8 + count * 64;
        }
        return out;
    }
    let size = answer.record_size;
    if size == 0 {
        return out;
    }
    let mut at = 0usize;
    while at + size <= bytes.len() {
        let hash = u32_at(&bytes, at);
        let value = match answer.kind.as_str() {
            "Bool" => Value::Bool(u32_at(&bytes, at + 4) != 0),
            "Int" => Value::Int(i32_at(&bytes, at + 4)),
            "Int64" => Value::Int64(i64_at(&bytes, at + 4)),
            "String64" => Value::Text(text_of(&bytes[at + 4..(at + 68).min(bytes.len())])),
            _ => Value::UInt(u32_at(&bytes, at + 4)),
        };
        out.insert(hash, value);
        at += size;
    }
    out
}

pub fn decode_keys(answer: &GameDataAnswer) -> ApiKeys {
    let bytes = hex_bytes(answer.records.as_deref().unwrap_or_default());
    let mut out = ApiKeys::default();
    let mut at = 0usize;
    while at + 16 <= bytes.len() {
        let key = u64_at(&bytes, at);
        if bytes[at + 12] & 1 != 0 {
            out.set.insert(key);
        }
        if bytes[at + 8] & 0x40 != 0 {
            out.resettable.insert(key);
        }
        at += 16;
    }
    out
}

pub fn yaw_from_rotation(matrix: Option<&[f64]>) -> Option<f64> {
    let m = matrix.filter(|m| m.len() == 9)?;
    let (fx, fz) = (m[2], m[8]);
    if !fx.is_finite() || !fz.is_finite() || fx.hypot(fz) < 0.01 {
        return None;
    }
    let degrees = (fx.atan2(-fz).to_degrees() + 360.0) % 360.0;
    Some((degrees * 10.0).round() / 10.0)
}

pub fn overlay(
    reference: &GameDataFile,
    kinds: &BTreeMap<&str, BTreeMap<u32, Value>>,
    keys: &BTreeSet<u64>,
    resettable: &BTreeSet<u64>,
) -> LiveRead {
    let mut data = reference.clone();
    let mut agreement = Vec::new();
    for kind in ["Bool", "Int", "Enum", "String64", "Int64"] {
        let Some(values) = kinds.get(kind) else {
            continue;
        };
        let ty = type_of(kind);
        let mut a = Agreement {
            kind: Some(agreement_kind(kind)),
            ..Agreement::default()
        };
        for (&hash, value) in values {
            let Some(prev) = reference.entry(hash) else {
                continue;
            };
            if prev.ty != ty {
                continue;
            }
            a.checked += 1;
            if *value == prev.value {
                a.agree += 1;
            } else {
                data.set_entry(Entry {
                    value: value.clone(),
                    ..prev.clone()
                });
            }
        }
        if ty == TypeName::Bool {
            for entry in reference.entries() {
                if entry.ty == TypeName::Bool && entry.value == Value::Bool(true) {
                    a.ref_true += 1;
                    if values.get(&entry.hash) == Some(&Value::Bool(true)) {
                        a.live_true_of_ref_true += 1;
                    }
                }
            }
        }
        agreement.push(a);
    }
    if let Some(lists) = kinds.get("String64Array") {
        for (&hash, value) in lists {
            let prev = reference.entry(hash);
            if hash == LOCATION_KEY || prev.is_some_and(|p| p.ty == TypeName::String64Array) {
                data.set_entry(Entry {
                    hash,
                    ty: TypeName::String64Array,
                    value: value.clone(),
                    record_offset: prev.map_or(0, |p| p.record_offset),
                    data_offset: None,
                });
            }
        }
    }
    let lost = reference
        .bool64
        .iter()
        .filter(|key| !keys.contains(key) && !resettable.contains(key))
        .count();
    agreement.push(Agreement {
        kind: Some(AgreementKind::Bool64bitKey),
        checked: reference.bool64.len(),
        agree: reference.bool64.len() - lost,
        ..Agreement::default()
    });
    data.bool64 = keys.clone();
    data.warnings = Vec::new();
    LiveRead {
        data,
        raw: Vec::new(),
        agreement,
        resettable: resettable.clone(),
        resettable_known: true,
        missing: Vec::new(),
        missing_flags: Vec::new(),
    }
}

pub struct Client {
    sock: TcpStream,
    buf: Vec<u8>,
    next_id: u64,
    closed: bool,
}

impl Client {
    pub fn connect(port: u16, timeout_ms: u64) -> Result<Client, ApiError> {
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        let sock = TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms)).map_err(
            |error| match error.kind() {
                ErrorKind::TimedOut => ApiError::new("No answer from the tracker API."),
                _ => ApiError::new(error.to_string()),
            },
        )?;
        sock.set_nodelay(true).ok();
        Ok(Client {
            sock,
            buf: Vec::new(),
            next_id: 1,
            closed: false,
        })
    }

    pub fn alive(&self) -> bool {
        !self.closed
    }

    pub fn call(&mut self, method: &str, params: Json, timeout_ms: u64) -> Result<Json, ApiError> {
        if self.closed {
            return Err(ApiError::new("The connection is closed."));
        }
        let id = self.next_id;
        self.next_id += 1;
        let timeout = Some(Duration::from_millis(timeout_ms));
        self.sock.set_write_timeout(timeout).ok();
        self.sock.set_read_timeout(timeout).ok();
        let body = json!({ "id": id, "method": method, "params": params }).to_string();
        if let Err(error) = self
            .sock
            .write_all(format!("{body}\n").as_bytes())
            .and_then(|()| self.sock.flush())
        {
            self.close();
            return Err(ApiError::new(error.to_string()));
        }
        loop {
            let Some(nl) = self.buf.iter().position(|byte| *byte == b'\n') else {
                if self.buf.len() > MAX_LINE {
                    self.close();
                    return Err(ApiError::new("The tracker API's answer is too long."));
                }
                let mut chunk = [0u8; 8192];
                match self.sock.read(&mut chunk) {
                    Ok(0) => {
                        self.close();
                        return Err(ApiError::new("The game closed the connection."));
                    }
                    Ok(n) => {
                        self.buf.extend_from_slice(&chunk[..n]);
                        continue;
                    }
                    Err(error)
                        if error.kind() == ErrorKind::WouldBlock
                            || error.kind() == ErrorKind::TimedOut =>
                    {
                        self.close();
                        return Err(ApiError::new(format!(
                            "{method}: no answer in {timeout_ms} ms"
                        )));
                    }
                    Err(error) => {
                        self.close();
                        return Err(ApiError::new(error.to_string()));
                    }
                }
            };
            let line: Vec<u8> = self.buf.drain(..=nl).collect();
            let Ok(answer) = serde_json::from_slice::<Answer>(&line) else {
                self.close();
                return Err(ApiError::new("The tracker API's answer was not JSON."));
            };
            if answer.id != Some(id) {
                continue;
            }
            return match answer.error {
                Some(error) => Err(ApiError {
                    message: error.message.unwrap_or_else(|| "error".to_string()),
                    code: error.code,
                }),
                None => Ok(answer.result.unwrap_or(Json::Null)),
            };
        }
    }

    pub fn close(&mut self) {
        self.closed = true;
        self.sock.shutdown(Shutdown::Both).ok();
    }
}

#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    id: Option<u64>,
    #[serde(default)]
    result: Option<Json>,
    #[serde(default)]
    error: Option<AnswerError>,
}

#[derive(Deserialize)]
struct AnswerError {
    #[serde(default)]
    code: Option<i64>,
    #[serde(default)]
    message: Option<String>,
}

struct Cached {
    digest: String,
    values: BTreeMap<u32, Value>,
}

#[derive(Debug)]
pub enum ApiRead {
    Live { print: String, read: Box<LiveRead> },
    Wait,
    Unsupported,
}

pub struct Session {
    client: Client,
    save_dir: Option<String>,
    last: BTreeMap<&'static str, Cached>,
    keys: Option<(String, BTreeSet<u64>)>,
    resettable: Option<BTreeSet<u64>>,
}

impl Session {
    pub fn open(port: u16) -> Option<Session> {
        let mut client = Client::connect(port, 700).ok()?;
        let status = client
            .call("status", json!({}), 700)
            .ok()
            .and_then(|value| serde_json::from_value::<Status>(value).ok());
        match status {
            Some(status) if is_nx2saria(Some(&status)) => Some(Session {
                save_dir: status.save_dir.filter(|dir| !dir.is_empty()),
                client,
                last: BTreeMap::new(),
                keys: None,
                resettable: None,
            }),
            _ => {
                client.close();
                None
            }
        }
    }

    pub fn alive(&self) -> bool {
        self.client.alive()
    }

    pub fn close(&mut self) {
        self.client.close();
    }

    pub fn save_dir(&self) -> Option<&str> {
        self.save_dir.as_deref()
    }

    pub fn player(&mut self) -> Result<Option<LivePlayer>, ApiError> {
        let state: ApiState = from_json(self.client.call("nx2saria.state", json!({}), 700)?)?;
        let Some(player) = state.player else {
            return Ok(None);
        };
        Ok(Some(LivePlayer {
            pos: PlayerPosition {
                x: round2(player.x),
                y: round2(player.y),
                z: round2(player.z),
                yaw: yaw_from_rotation(player.rotation.as_deref()).unwrap_or(0.0),
            },
            scene: state.area,
        }))
    }

    pub fn read(
        &mut self,
        reference: &GameDataFile,
        watch_ints: &BTreeSet<u32>,
    ) -> Result<ApiRead, ApiError> {
        let mut kinds: BTreeMap<&'static str, BTreeMap<u32, Value>> = BTreeMap::new();
        let mut print: Vec<String> = Vec::new();
        for kind in API_KINDS {
            let was = self.last.get(kind).map(|cached| cached.digest.clone());
            let params = match &was {
                Some(digest) => json!({ "kind": kind, "if_digest": digest }),
                None => json!({ "kind": kind }),
            };
            let answer: GameDataAnswer = match self.client.call("nx2saria.game_data", params, 1500)
            {
                Ok(value) => from_json(value)?,
                Err(error) => match refusal(&error) {
                    Some(_) if OPTIONAL_KINDS.contains(&kind) => {
                        self.last.remove(kind);
                        print.push("-".to_string());
                        continue;
                    }
                    Some(no) => return Ok(no),
                    None => return Err(error),
                },
            };
            if answer.format != Some(GAME_DATA_FORMAT) {
                return Ok(ApiRead::Unsupported);
            }
            let values = if answer.unchanged && was.is_some() {
                self.last
                    .get(kind)
                    .map(|cached| cached.values.clone())
                    .unwrap_or_default()
            } else {
                decode_records(&answer)
            };
            self.last.insert(
                kind,
                Cached {
                    digest: answer.digest.clone(),
                    values: values.clone(),
                },
            );
            if kind == "Int" || kind == "Int64" {
                for hash in watch_ints {
                    match values.get(hash) {
                        Some(Value::Int(value)) => print.push(format!("{hash}:{value}")),
                        Some(Value::Int64(value)) => print.push(format!("{hash}:{value}")),
                        _ => {}
                    }
                }
            } else {
                print.push(answer.digest.clone());
            }
            kinds.insert(kind, values);
        }
        if self.resettable.is_none() {
            let answer: GameDataAnswer = match self.client.call(
                "nx2saria.game_data",
                json!({ "kind": "Bool64bitKey", "filter": "all" }),
                3000,
            ) {
                Ok(value) => from_json(value)?,
                Err(error) => match refusal(&error) {
                    Some(no) => return Ok(no),
                    None => return Err(error),
                },
            };
            self.resettable = Some(decode_keys(&answer).resettable);
        }
        let keys = match self.client.call(
            "nx2saria.game_data",
            match &self.keys {
                Some((digest, _)) => json!({ "kind": "Bool64bitKey", "if_digest": digest }),
                None => json!({ "kind": "Bool64bitKey" }),
            },
            1500,
        ) {
            Ok(value) => from_json::<GameDataAnswer>(value)?,
            Err(error) => match refusal(&error) {
                Some(no) => return Ok(no),
                None => return Err(error),
            },
        };
        if !keys.unchanged || self.keys.is_none() {
            self.keys = Some((keys.digest.clone(), decode_keys(&keys).set));
        }
        let Some((digest, set)) = self.keys.as_ref() else {
            return Ok(ApiRead::Wait);
        };
        print.push(digest.clone());
        let resettable = self.resettable.clone().unwrap_or_default();
        Ok(ApiRead::Live {
            print: print.join("|"),
            read: Box::new(overlay(reference, &kinds, set, &resettable)),
        })
    }
}

fn refusal(error: &ApiError) -> Option<ApiRead> {
    match error.code {
        Some(NOT_NOW) => Some(ApiRead::Wait),
        Some(UNSUPPORTED) => Some(ApiRead::Unsupported),
        _ => None,
    }
}

fn from_json<T: DeserializeOwned>(value: Json) -> Result<T, ApiError> {
    serde_json::from_value(value).map_err(|error| ApiError::new(error.to_string()))
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn type_of(kind: &str) -> TypeName {
    match kind {
        "Bool" => TypeName::Bool,
        "Int" => TypeName::Int,
        "Enum" => TypeName::Enum,
        "String64" => TypeName::String64,
        _ => TypeName::Int64,
    }
}

fn agreement_kind(kind: &str) -> AgreementKind {
    match kind {
        "Bool" => AgreementKind::Bool,
        "Int" => AgreementKind::Int,
        "Enum" => AgreementKind::Enum,
        "String64" => AgreementKind::String64,
        _ => AgreementKind::Int64,
    }
}

fn hex_bytes(text: &str) -> Vec<u8> {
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

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    bytes
        .get(at..at + 4)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn i32_at(bytes: &[u8], at: usize) -> i32 {
    u32_at(bytes, at) as i32
}

fn u64_at(bytes: &[u8], at: usize) -> u64 {
    bytes.get(at..at + 8).map_or(0, |b| {
        u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
    })
}

fn i64_at(bytes: &[u8], at: usize) -> i64 {
    u64_at(bytes, at) as i64
}

fn text_of(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_read_by_key_alone() {
        let ini = "[tracker]\n; tracker_api = 0\ntracker_api = 1\ntracker_api_port = 7000\n";
        assert_eq!(
            tracker_api_settings(ini),
            ApiSettings {
                on: true,
                port: 7000
            }
        );
        assert_eq!(
            tracker_api_settings("tracker_api = 1 # on\ntracker_api_port = 80"),
            ApiSettings {
                on: true,
                port: NX2SARIA_PORT
            }
        );
        assert_eq!(
            tracker_api_settings("tracker_api=0\ntracker_api_port=70000"),
            ApiSettings {
                on: false,
                port: NX2SARIA_PORT
            }
        );
        assert_eq!(
            tracker_api_settings(""),
            ApiSettings {
                on: false,
                port: NX2SARIA_PORT
            }
        );
    }

    #[test]
    fn only_nx2saria_with_game_data() {
        let mut status = Status {
            emulator: "nx2saria".to_string(),
            api_version: 1,
            methods: vec![
                "nx2saria.game_data".to_string(),
                "nx2saria.state".to_string(),
            ],
            ..Status::default()
        };
        assert!(is_nx2saria(Some(&status)));
        status.emulator = "yuzu".to_string();
        assert!(!is_nx2saria(Some(&status)));
        status.emulator = "nx2saria".to_string();
        status.methods.clear();
        assert!(!is_nx2saria(Some(&status)));
        assert!(!is_nx2saria(None));
    }

    #[test]
    fn records_decode_each_kind() {
        let mut bools = Vec::new();
        bools.extend_from_slice(&7u32.to_le_bytes());
        bools.extend_from_slice(&1u32.to_le_bytes());
        let answer = GameDataAnswer {
            kind: "Bool".to_string(),
            record_size: 8,
            records: Some(bools.iter().map(|b| format!("{b:02x}")).collect()),
            ..GameDataAnswer::default()
        };
        assert_eq!(decode_records(&answer).get(&7), Some(&Value::Bool(true)));

        let mut int = Vec::new();
        int.extend_from_slice(&9u32.to_le_bytes());
        int.extend_from_slice(&(-2i32).to_le_bytes());
        let answer = GameDataAnswer {
            kind: "Int".to_string(),
            record_size: 8,
            records: Some(int.iter().map(|b| format!("{b:02x}")).collect()),
            ..GameDataAnswer::default()
        };
        assert_eq!(decode_records(&answer).get(&9), Some(&Value::Int(-2)));

        let mut list = Vec::new();
        list.extend_from_slice(&11u32.to_le_bytes());
        list.extend_from_slice(&2u32.to_le_bytes());
        for text in ["Hyrule Field", "Death Mountain"] {
            let mut slot = [0u8; 64];
            slot[..text.len()].copy_from_slice(text.as_bytes());
            list.extend_from_slice(&slot);
        }
        let answer = GameDataAnswer {
            kind: "String64Array".to_string(),
            records: Some(list.iter().map(|b| format!("{b:02x}")).collect()),
            ..GameDataAnswer::default()
        };
        assert_eq!(
            decode_records(&answer).get(&11),
            Some(&Value::List(vec![
                Value::Text("Hyrule Field".to_string()),
                Value::Text("Death Mountain".to_string())
            ]))
        );
    }

    #[test]
    fn keys_decode_set_and_resettable() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&1234u64.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.push(1);
        bytes.extend_from_slice(&[0, 0, 0]);
        bytes.extend_from_slice(&999u64.to_le_bytes());
        bytes.extend_from_slice(&0x40u32.to_le_bytes());
        bytes.push(0);
        bytes.extend_from_slice(&[0, 0, 0]);
        let answer = GameDataAnswer {
            kind: "Bool64bitKey".to_string(),
            records: Some(bytes.iter().map(|b| format!("{b:02x}")).collect()),
            ..GameDataAnswer::default()
        };
        let keys = decode_keys(&answer);
        assert!(keys.set.contains(&1234));
        assert!(!keys.set.contains(&999));
        assert!(keys.resettable.contains(&999));
    }

    #[test]
    fn yaw_from_the_third_column() {
        let facing_north = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -1.0];
        assert_eq!(yaw_from_rotation(Some(&facing_north)), Some(0.0));
        let facing_west = [0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0];
        assert_eq!(yaw_from_rotation(Some(&facing_west)), Some(90.0));
        assert_eq!(yaw_from_rotation(Some(&[1.0; 8])), None);
        assert_eq!(yaw_from_rotation(None), None);
    }

    #[test]
    fn hex_stops_at_the_first_non_digit() {
        assert_eq!(hex_bytes("00ff10zz20"), vec![0x00, 0xff, 0x10]);
        assert_eq!(hex_bytes("abc"), vec![0xab]);
    }
}
