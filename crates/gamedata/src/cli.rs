use std::path::Path;

use crate::diff::{diff_game_data, Key};
use crate::harvest::build_name_table;
use crate::murmur3::{hex32, hex64};
use crate::names::{load_names, NameTable};
use crate::parser::{parse_game_data, Entry, GameDataFile, Value};

const USAGE: &str = "Commands: info <sav> | dump <sav> [--json --type T --nondefault --grep s] | diff <a> <b> [--json] | names <romfs>";

pub struct Output {
    pub out: String,
    pub err: String,
    pub code: i32,
}

pub fn run(args: &[String], cwd: &Path) -> Output {
    let mut out = String::new();
    let mut err = String::new();
    let argv: Vec<String> = args.to_vec();
    let names_file = cwd.join("local").join("names.json");
    let code = match argv.first().map(String::as_str) {
        Some("info") => cmd_info(&argv[1..], &mut out, &mut err),
        Some("dump") => cmd_dump(&argv[1..], &names_file, &mut out, &mut err),
        Some("diff") => cmd_diff(&argv[1..], &names_file, &mut out, &mut err),
        Some("names") => cmd_names(&argv[1..], &names_file, &mut out, &mut err),
        _ => {
            line(&mut out, USAGE);
            0
        }
    };
    Output { out, err, code }
}

fn line(out: &mut String, text: &str) {
    out.push_str(text);
    out.push('\n');
}

fn eline(err: &mut String, text: &str) {
    err.push_str(text);
    err.push('\n');
}

fn flag(args: &mut Vec<String>, name: &str) -> bool {
    match args.iter().position(|arg| arg == name) {
        Some(at) => {
            args.remove(at);
            true
        }
        None => false,
    }
}

fn opt(args: &mut Vec<String>, name: &str) -> Option<String> {
    let at = args.iter().position(|arg| arg == name)?;
    let value = args.get(at + 1).cloned();
    let end = (at + 2).min(args.len());
    args.splice(at..end, std::iter::empty());
    value
}

fn arg0(args: &[String]) -> String {
    args.first()
        .cloned()
        .unwrap_or_else(|| "undefined".to_string())
}

fn load(file: &str, err: &mut String) -> Option<GameDataFile> {
    if !Path::new(file).exists() {
        eline(err, &format!("File not found: {file}"));
        return None;
    }
    let bytes = match std::fs::read(file) {
        Ok(bytes) => bytes,
        Err(problem) => {
            eline(err, &format!("{file}: {problem}"));
            return None;
        }
    };
    match parse_game_data(&bytes) {
        Ok(file) => Some(file),
        Err(problem) => {
            eline(err, &problem.to_string());
            None
        }
    }
}

fn key_label(hash: u32, names: &NameTable) -> String {
    match names.keys.get(&hash) {
        Some(name) => format!("{} {name}", hex32(hash)),
        None => hex32(hash),
    }
}

fn enum_label(value: u32, names: &NameTable) -> String {
    match names.enums.get(&value) {
        Some(name) => name.clone(),
        None => hex32(value),
    }
}

fn pad(text: &str, width: usize) -> String {
    let mut out = text.to_string();
    for _ in out.chars().count()..width {
        out.push(' ');
    }
    out
}

fn js_number(value: f64) -> String {
    if !value.is_finite() {
        return "null".to_string();
    }
    if value == 0.0 {
        return "0".to_string();
    }
    let magnitude = value.abs();
    if magnitude >= 1e21 || magnitude < 1e-6 {
        let exponential = format!("{value:e}");
        return match exponential.split_once('e') {
            Some((mantissa, exponent)) if !exponent.starts_with('-') => {
                format!("{mantissa}e+{exponent}")
            }
            _ => exponential,
        };
    }
    format!("{value}")
}

fn to_precision6(value: f64) -> String {
    if !value.is_finite() {
        return if value.is_nan() {
            "NaN".to_string()
        } else if value > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        };
    }
    let exponential = format!("{value:.5e}");
    let (mantissa, exponent) = exponential.split_once('e').expect("exponent");
    let power: i32 = exponent.parse().expect("numeric exponent");
    if !(-6..6).contains(&power) {
        return if power < 0 {
            exponential
        } else {
            format!("{mantissa}e+{exponent}")
        };
    }
    format!("{:.*}", (5 - power) as usize, value)
}

fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn object(fields: &[(&str, Option<String>)]) -> String {
    let parts: Vec<String> = fields
        .iter()
        .filter_map(|(key, value)| {
            value
                .as_ref()
                .map(|value| format!("{}:{value}", json_string(key)))
        })
        .collect();
    format!("{{{}}}", parts.join(","))
}

fn array(items: Vec<String>) -> String {
    format!("[{}]", items.join(","))
}

fn stable(value: &Value) -> String {
    match value {
        Value::Bool(inner) => inner.to_string(),
        Value::Int(inner) => js_number(f64::from(*inner)),
        Value::UInt(inner) => js_number(f64::from(*inner)),
        Value::Float(inner) => js_number(f64::from(*inner)),
        Value::Int64(inner) => json_string(&format!("{inner}n")),
        Value::UInt64(inner) => json_string(&format!("{inner}n")),
        Value::Vector2([x, y]) => format!(
            "{{\"x\":{},\"y\":{}}}",
            js_number(f64::from(*x)),
            js_number(f64::from(*y))
        ),
        Value::Vector3([x, y, z]) => format!(
            "{{\"x\":{},\"y\":{},\"z\":{}}}",
            js_number(f64::from(*x)),
            js_number(f64::from(*y)),
            js_number(f64::from(*z))
        ),
        Value::Text(inner) => json_string(inner),
        Value::Binary(inner) => format!("{{\"bytes\":{}}}", json_string(inner)),
        Value::List(items) => array(items.iter().map(stable).collect()),
    }
}

enum Cell<'a> {
    Raw(&'a Value),
    Label(String),
}

impl Cell<'_> {
    fn text(&self) -> String {
        match self {
            Cell::Raw(value) => stable(value),
            Cell::Label(label) => json_string(label),
        }
    }

    fn defaultish(&self) -> bool {
        match self {
            Cell::Raw(value) => scalar_defaultish(value),
            Cell::Label(label) => label.is_empty(),
        }
    }
}

fn scalar_defaultish(value: &Value) -> bool {
    match value {
        Value::Bool(false) => true,
        Value::Int(0) | Value::UInt(0) => true,
        Value::Float(inner) => *inner == 0.0,
        Value::Text(inner) => inner.is_empty(),
        Value::Binary(inner) => inner.is_empty(),
        _ => false,
    }
}

fn fmt_array(items: &[Cell], indices: Option<&[usize]>) -> String {
    if let Some(indices) = indices {
        let shown: Vec<String> = indices
            .iter()
            .take(12)
            .map(|index| match items.get(*index) {
                Some(cell) => format!("{index}={}", cell.text()),
                None => format!("{index}=undefined"),
            })
            .collect();
        let more = match indices.len() {
            len if len > 12 => format!(" …(+{})", len - 12),
            _ => String::new(),
        };
        return format!("[{}] {}{more}", items.len(), shown.join(" "));
    }
    if items.len() <= 8 {
        return array(items.iter().map(Cell::text).collect());
    }
    let interesting: Vec<(usize, String)> = items
        .iter()
        .enumerate()
        .filter(|(_, cell)| !cell.defaultish())
        .map(|(index, cell)| (index, cell.text()))
        .collect();
    let shown: Vec<String> = interesting
        .iter()
        .take(12)
        .map(|(index, text)| format!("{index}={text}"))
        .collect();
    let more = match interesting.len() {
        len if len > 12 => format!(" …(+{})", len - 12),
        _ => String::new(),
    };
    let all_default = if interesting.is_empty() {
        "(all default)"
    } else {
        ""
    };
    format!("[{}] {}{more}{all_default}", items.len(), shown.join(" "))
}

fn fmt(value: Option<&Value>, ty: &str, names: &NameTable, indices: Option<&[usize]>) -> String {
    let Some(value) = value else {
        return "(absent)".to_string();
    };
    if ty == "Enum" {
        if let Value::UInt(inner) = value {
            return enum_label(*inner, names);
        }
    }
    if ty == "Enum" || ty == "EnumArray" {
        if let Value::List(items) = value {
            let cells: Vec<Cell> = items
                .iter()
                .map(|item| match item {
                    Value::UInt(inner) => Cell::Label(enum_label(*inner, names)),
                    other => Cell::Raw(other),
                })
                .collect();
            return fmt_array(&cells, indices);
        }
    }
    if let Value::List(items) = value {
        let cells: Vec<Cell> = items.iter().map(Cell::Raw).collect();
        return fmt_array(&cells, indices);
    }
    if let Value::Binary(hex) = value {
        return format!("<{} bytes>", hex.len() / 2);
    }
    if let Value::Text(text) = value {
        return json_string(text);
    }
    if let Value::Float(inner) = value {
        if !inner.is_finite() || inner.fract() != 0.0 {
            return to_precision6(f64::from(*inner));
        }
    }
    stable(value)
}

fn is_defaultish(value: &Value) -> bool {
    match value {
        Value::List(items) => items.iter().all(scalar_defaultish),
        other => scalar_defaultish(other),
    }
}

fn cmd_info(args: &[String], out: &mut String, err: &mut String) -> i32 {
    let file = arg0(args);
    let Some(data) = load(&file, err) else {
        return 1;
    };
    let mut counts: Vec<(&'static str, usize)> = Vec::new();
    for entry in data.entries() {
        let name = entry.ty.name();
        match counts.iter_mut().find(|(seen, _)| *seen == name) {
            Some((_, count)) => *count += 1,
            None => counts.push((name, 1)),
        }
    }
    line(
        out,
        &format!(
            "version {}  data at 0x{:x}  size {}",
            hex32(data.version),
            data.data_start,
            data.size
        ),
    );
    line(
        out,
        &format!(
            "entries {}  Bool64bitKey flags set: {}",
            data.len(),
            data.bool64.len()
        ),
    );
    let width_index = counts
        .iter()
        .map(|(name, _)| name.chars().count())
        .chain(["(index)".len()])
        .max()
        .unwrap_or(0);
    let width_values = counts
        .iter()
        .map(|(_, count)| count.to_string().len())
        .chain(["Values".len()])
        .max()
        .unwrap_or(0);
    let rule_top = format!(
        "┌{}┬{}┐",
        "─".repeat(width_index + 2),
        "─".repeat(width_values + 2)
    );
    let rule_mid = format!(
        "├{}┼{}┤",
        "─".repeat(width_index + 2),
        "─".repeat(width_values + 2)
    );
    let rule_bottom = format!(
        "└{}┴{}┘",
        "─".repeat(width_index + 2),
        "─".repeat(width_values + 2)
    );
    line(out, &rule_top);
    line(
        out,
        &format!(
            "│ {} │ {} │",
            pad("(index)", width_index),
            pad("Values", width_values)
        ),
    );
    line(out, &rule_mid);
    for (name, count) in &counts {
        line(
            out,
            &format!(
                "│ {} │ {} │",
                pad(name, width_index),
                pad(&count.to_string(), width_values)
            ),
        );
    }
    line(out, &rule_bottom);
    if !data.warnings.is_empty() {
        line(out, &format!("warnings:\n  {}", data.warnings.join("\n  ")));
    }
    0
}

fn cmd_dump(args: &[String], names_file: &Path, out: &mut String, err: &mut String) -> i32 {
    let mut argv: Vec<String> = args.to_vec();
    let json = flag(&mut argv, "--json");
    let nondefault = flag(&mut argv, "--nondefault");
    let ty = opt(&mut argv, "--type").filter(|text| !text.is_empty());
    let grep = opt(&mut argv, "--grep")
        .filter(|text| !text.is_empty())
        .map(|text| text.to_lowercase());
    let file = arg0(&argv);
    let Some(data) = load(&file, err) else {
        return 1;
    };
    let names = load_names(names_file);
    let mut list: Vec<&Entry> = data.entries().collect();
    if let Some(wanted) = &ty {
        list.retain(|entry| entry.ty.name() == wanted.as_str());
    }
    if nondefault {
        list.retain(|entry| !is_defaultish(&entry.value));
    }
    if let Some(needle) = &grep {
        list.retain(|entry| {
            key_label(entry.hash, &names)
                .to_lowercase()
                .contains(needle)
        });
    }
    let bool64_shown = ty.is_none() || ty.as_deref() == Some("Bool64bitKey");
    let bool64_block =
        (ty.is_none() && grep.is_none() && !nondefault) || ty.as_deref() == Some("Bool64bitKey");
    if json {
        let entries: Vec<String> = list
            .iter()
            .map(|entry| {
                object(&[
                    ("key", Some(json_string(&hex32(entry.hash)))),
                    (
                        "name",
                        names.keys.get(&entry.hash).map(|name| json_string(name)),
                    ),
                    ("type", Some(json_string(entry.ty.name()))),
                    ("value", Some(stable(&entry.value))),
                ])
            })
            .collect();
        let bool64 = if bool64_shown {
            Some(array(
                data.bool64
                    .iter()
                    .map(|key| json_string(&format!("0x{key:016x}")))
                    .collect(),
            ))
        } else {
            None
        };
        let warnings = array(data.warnings.iter().map(|text| json_string(text)).collect());
        line(
            out,
            &object(&[
                ("version", Some(js_number(f64::from(data.version)))),
                ("size", Some(js_number(data.size as f64))),
                ("warnings", Some(warnings)),
                ("entries", Some(array(entries))),
                ("bool64", bool64),
            ]),
        );
        return 0;
    }
    for entry in &list {
        line(
            out,
            &format!(
                "{} {} {}",
                pad(&key_label(entry.hash, &names), 60),
                pad(entry.ty.name(), 14),
                fmt(Some(&entry.value), entry.ty.name(), &names, None)
            ),
        );
    }
    if bool64_block {
        line(
            out,
            &format!("\nBool64bitKey flags set ({}):", data.bool64.len()),
        );
        line(
            out,
            &data
                .bool64
                .iter()
                .map(|key| format!("0x{key:016X}"))
                .collect::<Vec<String>>()
                .join(" "),
        );
    }
    let note = if names.keys.is_empty() {
        "No names loaded (run: npm run sav -- names <romfs>).".to_string()
    } else {
        format!("{} names loaded.", names.keys.len())
    };
    eline(err, &format!("\n{} entries shown. {note}", list.len()));
    0
}

fn cmd_diff(args: &[String], names_file: &Path, out: &mut String, err: &mut String) -> i32 {
    let mut argv: Vec<String> = args.to_vec();
    let json = flag(&mut argv, "--json");
    let first = arg0(&argv);
    let second = argv
        .get(1)
        .cloned()
        .unwrap_or_else(|| "undefined".to_string());
    let Some(left) = load(&first, err) else {
        return 1;
    };
    let Some(right) = load(&second, err) else {
        return 1;
    };
    let names = load_names(names_file);
    let changes = diff_game_data(&left, &right);
    if json {
        let items: Vec<String> = changes
            .iter()
            .map(|change| {
                let (key, name) = match change.key {
                    Key::Hash(hash) => (
                        json_string(&hex32(hash)),
                        names.keys.get(&hash).map(|name| json_string(name)),
                    ),
                    Key::Bool64(hash) => (json_string(&format!("b64:{}", hex64(hash))), None),
                };
                object(&[
                    ("key", Some(key)),
                    ("type", Some(json_string(change.ty.name()))),
                    ("old", change.old.as_ref().map(stable)),
                    ("new", change.new.as_ref().map(stable)),
                    (
                        "indices",
                        change.indices.as_ref().map(|indices| {
                            array(indices.iter().map(|at| js_number(*at as f64)).collect())
                        }),
                    ),
                    ("name", name),
                ])
            })
            .collect();
        line(out, &array(items));
        return 0;
    }
    for change in &changes {
        let label = match change.key {
            Key::Hash(hash) => key_label(hash, &names),
            Key::Bool64(hash) => format!("b64:{}", hex64(hash)),
        };
        let ty = change.ty.name();
        let rendered = match change.indices.as_ref() {
            Some(indices) => format!(
                "{}  →  {}",
                fmt(change.old.as_ref(), ty, &names, Some(indices)),
                fmt(change.new.as_ref(), ty, &names, Some(indices))
            ),
            None => format!(
                "{} → {}",
                fmt(change.old.as_ref(), ty, &names, None),
                fmt(change.new.as_ref(), ty, &names, None)
            ),
        };
        line(
            out,
            &format!("{} {} {rendered}", pad(&label, 60), pad(ty, 14)),
        );
    }
    eline(err, &format!("\n{} changed.", changes.len()));
    0
}

fn cmd_names(args: &[String], names_file: &Path, _out: &mut String, err: &mut String) -> i32 {
    let Some(romfs) = args.first().cloned() else {
        eline(err, "Usage: names <romfs path>");
        return 1;
    };
    let result = {
        let mut log = |text: &str| eline(err, text);
        build_name_table(Path::new(&romfs), names_file, &mut log)
    };
    match result {
        Ok(_) => 0,
        Err(problem) => {
            eline(err, &problem);
            1
        }
    }
}
