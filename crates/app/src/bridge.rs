use std::io::{self, BufRead, Write};

use htcore::LogicFile;
use model::state::{AppState, UpdateState, UpdateStatus};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::controller::{Controller, Refresh};
use crate::state;
use crate::validate::{is_locale, sanitize_ui_prefs};

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Request {
    #[serde(default)]
    pub id: Value,
    pub channel: String,
    #[serde(default)]
    pub args: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    Unavailable(String),
    BadRequest(String),
    Internal(String),
}

impl Failure {
    pub fn code(&self) -> &'static str {
        match self {
            Failure::Unavailable(_) => "unavailable",
            Failure::BadRequest(_) => "bad-request",
            Failure::Internal(_) => "internal",
        }
    }

    pub fn message(&self) -> &str {
        match self {
            Failure::Unavailable(message)
            | Failure::BadRequest(message)
            | Failure::Internal(message) => message,
        }
    }
}

fn internal(error: io::Error) -> Failure {
    Failure::Internal(error.to_string())
}

fn text_arg(args: &[Value], index: usize, name: &str) -> Result<String, Failure> {
    args.get(index)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
        .ok_or_else(|| Failure::BadRequest(format!("{name} must be a non-empty string")))
}

fn optional_text_arg(args: &[Value], index: usize, name: &str) -> Result<Option<String>, Failure> {
    match args.get(index) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(Failure::BadRequest(format!(
            "{name} must be a string or null"
        ))),
    }
}

fn strings_arg(args: &[Value], index: usize, name: &str) -> Result<Vec<String>, Failure> {
    args.get(index)
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .ok_or_else(|| Failure::BadRequest(format!("{name} must be an array of strings")))
}

fn pushes_state(channel: &str) -> bool {
    !matches!(
        channel,
        "state:get" | "prefs:get" | "update:get" | "folder:find" | "identify:export"
    )
}

pub struct Backend {
    controller: Controller,
    logic: Option<LogicFile>,
    last: Option<Refresh>,
    version: String,
    change_log_dir: String,
}

impl Backend {
    pub fn new(
        controller: Controller,
        logic: Option<LogicFile>,
        version: &str,
        change_log_dir: &str,
    ) -> Self {
        Self {
            controller,
            logic,
            last: None,
            version: version.to_string(),
            change_log_dir: change_log_dir.to_string(),
        }
    }

    pub fn state(&self) -> AppState {
        state::build(
            &self.controller,
            self.logic.as_ref(),
            self.last.as_ref(),
            &self.version,
            &self.change_log_dir,
        )
    }

    pub fn poll_delay_ms(&self) -> u64 {
        self.controller.poll_delay_ms()
    }

    pub fn refresh(&mut self) -> Value {
        self.last = Some(self.controller.refresh(true, false));
        json!(self.state())
    }

    pub fn call(&mut self, channel: &str, args: &[Value]) -> Result<Value, Failure> {
        match channel {
            "state:get" => Ok(json!(self.state())),
            "update:get" => Ok(json!(UpdateState {
                status: UpdateStatus::Idle,
                version: None,
                percent: None,
                notes: None,
            })),
            "prefs:get" => Ok(json!(self.controller.settings().data.ui)),
            "prefs:set" => {
                let value = args.first().ok_or_else(|| {
                    Failure::BadRequest("prefs:set expects a prefs object".into())
                })?;
                let current = self.controller.settings().data.ui.clone();
                let next = sanitize_ui_prefs(value, &current)
                    .ok_or_else(|| Failure::BadRequest("prefs must be an object".into()))?;
                let stored = next.clone();
                self.controller
                    .settings_mut()
                    .update(|settings| settings.ui = next)
                    .map_err(internal)?;
                Ok(json!(stored))
            }
            "locale:set" => {
                let locale = args
                    .first()
                    .ok_or_else(|| Failure::BadRequest("locale:set expects a locale".into()))?;
                if !is_locale(locale) {
                    return Err(Failure::BadRequest(
                        "locale must be a supported language tag".into(),
                    ));
                }
                let locale = locale.as_str().unwrap_or_default().to_string();
                self.controller
                    .settings_mut()
                    .update(|settings| settings.locale = Some(locale))
                    .map_err(internal)?;
                Ok(Value::Null)
            }
            "dev:set" => {
                let on = args.first() == Some(&Value::Bool(true));
                self.controller
                    .settings_mut()
                    .update(|settings| settings.dev_panel = on)
                    .map_err(internal)?;
                Ok(Value::Null)
            }
            "log:set" => {
                let on = args.first() == Some(&Value::Bool(true));
                self.controller
                    .settings_mut()
                    .update(|settings| settings.change_log = on)
                    .map_err(internal)?;
                Ok(Value::Null)
            }
            "slot:pin" => {
                let name = optional_text_arg(args, 0, "slot name")?;
                self.controller
                    .pin_slot(name.as_deref())
                    .map_err(internal)?;
                Ok(Value::Null)
            }
            "profile:select" => {
                let id = optional_text_arg(args, 0, "profile id")?;
                self.controller
                    .select_profile(id.as_deref())
                    .map_err(internal)?;
                Ok(self.refresh())
            }
            "manual:toggle" => {
                let id = text_arg(args, 0, "item id")?;
                let done = self.controller.toggle_manual(&id).map_err(internal)?;
                Ok(json!(done))
            }
            "easter-eggs:set" => {
                let id = text_arg(args, 0, "easter egg id")?;
                let found = args.get(1).and_then(Value::as_bool).ok_or_else(|| {
                    Failure::BadRequest("easter-eggs:set expects a boolean".into())
                })?;
                self.controller
                    .settings_mut()
                    .update(|settings| {
                        settings.easter_eggs.retain(|mark| mark != &id);
                        if found {
                            settings.easter_eggs.push(id);
                        }
                    })
                    .map_err(internal)?;
                Ok(json!(true))
            }
            "folder:pick" => {
                let dir = args
                    .first()
                    .and_then(Value::as_str)
                    .filter(|dir| !dir.is_empty() && dir.len() <= 4096);
                if let Some(dir) = dir {
                    let path = std::path::Path::new(dir);
                    if path.is_absolute() {
                        self.controller.pick_folder(path).map_err(internal)?;
                    }
                }
                Ok(json!(self.state()))
            }
            "folder:find" => Ok(json!(self.controller.find_save_folders())),
            "folder:select" => {
                let dir = text_arg(args, 0, "folder")?;
                let used = self
                    .controller
                    .select_save_folder(std::path::Path::new(&dir))
                    .map_err(internal)?;
                Ok(json!(used))
            }
            "folder:scan" => {
                self.controller.scan_folders().map_err(internal)?;
                Ok(self.refresh())
            }
            "progress:refresh" => Ok(self.refresh()),
            "identify:answer" => {
                let request_id = text_arg(args, 0, "request id")?;
                let items = strings_arg(args, 1, "item ids")?;
                let accepted = self
                    .controller
                    .answer_identify(&request_id, &items)
                    .map_err(internal)?;
                Ok(json!(accepted))
            }
            "identify:skip" => {
                let request_id = text_arg(args, 0, "request id")?;
                self.controller
                    .skip_identify(&request_id)
                    .map_err(internal)?;
                Ok(Value::Null)
            }
            "identify:forget" => {
                let item_id = text_arg(args, 0, "item id")?;
                self.controller
                    .forget_identification(&item_id)
                    .map_err(internal)?;
                Ok(Value::Null)
            }
            "identify:export" => Err(Failure::Unavailable(
                "identify:export only runs in development".into(),
            )),
            _ => Err(Failure::Unavailable(format!(
                "{channel} is not ported to the Rust bridge yet"
            ))),
        }
    }

    pub fn lines(&mut self, request: &Request) -> Vec<Value> {
        match self.call(&request.channel, &request.args) {
            Ok(value) => {
                let mut lines = vec![json!({ "id": request.id, "ok": value })];
                if pushes_state(&request.channel) {
                    let state = self.refresh();
                    lines.push(json!({ "event": "state", "payload": state }));
                }
                lines
            }
            Err(failure) => vec![json!({
                "id": request.id,
                "error": { "code": failure.code(), "message": failure.message() },
            })],
        }
    }
}

pub fn serve<R: BufRead, W: Write>(
    backend: &mut Backend,
    input: R,
    output: &mut W,
) -> io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let lines = match serde_json::from_str::<Request>(&line) {
            Ok(request) => backend.lines(&request),
            Err(error) => vec![json!({
                "id": Value::Null,
                "error": { "code": "bad-request", "message": error.to_string() },
            })],
        };
        for reply in lines {
            if let Err(error) = writeln!(output, "{reply}") {
                return pipe_closed(error);
            }
        }
        if let Err(error) = output.flush() {
            return pipe_closed(error);
        }
    }
    Ok(())
}

fn pipe_closed(error: io::Error) -> io::Result<()> {
    if error.kind() == io::ErrorKind::BrokenPipe {
        Ok(())
    } else {
        Err(error)
    }
}
