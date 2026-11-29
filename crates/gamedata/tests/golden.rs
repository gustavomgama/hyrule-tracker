use std::fs;
use std::path::PathBuf;

use gamedata::diff::{diff_game_data, Change, Key};
use gamedata::murmur3::{hex32, hex64, murmur3, murmur3_str};
use gamedata::parser::{parse_game_data, TypeName, Value, TYPE_NAMES};

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/gamedata")
}

fn names(suffix: &str) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(dir())
        .expect("fixture dir")
        .map(|entry| entry.expect("dir entry").file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| name.ends_with(suffix))
        .map(|name| name[..name.len() - suffix.len()].to_string())
        .collect();
    out.sort();
    out
}

fn first_diff(actual: &str, expected: &str) -> String {
    let a: Vec<&str> = actual.lines().collect();
    let b: Vec<&str> = expected.lines().collect();
    for i in 0..a.len().max(b.len()) {
        let got = a.get(i).copied().unwrap_or("<missing>");
        let want = b.get(i).copied().unwrap_or("<missing>");
        if got != want {
            return format!("line {}:\n  got  {got}\n  want {want}", i + 1);
        }
    }
    String::from("identical")
}

fn fbits(f: f32) -> String {
    format!("{:08x}", f.to_bits())
}

fn codepoints(text: &str) -> String {
    text.chars()
        .map(|c| format!("{:x}", c as u32))
        .collect::<Vec<_>>()
        .join(",")
}

fn atom_of(ty: TypeName, value: &Value) -> String {
    match (ty.kind(), value) {
        ("b", Value::Bool(bit)) => u8::from(*bit).to_string(),
        ("f", Value::Float(number)) => fbits(*number),
        ("i", Value::Int(number)) => number.to_string(),
        ("u", Value::UInt(number)) => number.to_string(),
        ("q", Value::Int64(number)) => number.to_string(),
        ("q", Value::UInt64(number)) => number.to_string(),
        ("x", Value::Binary(hex)) => hex.clone(),
        ("v2", Value::Vector2([x, y])) => format!("{},{}", fbits(*x), fbits(*y)),
        ("v3", Value::Vector3([x, y, z])) => format!("{},{},{}", fbits(*x), fbits(*y), fbits(*z)),
        ("s", Value::Text(text)) => codepoints(text),
        (kind, other) => panic!("type kind {kind} cannot render {other:?}"),
    }
}

fn render(ty: TypeName, value: &Value) -> String {
    let kind = ty.kind();
    if !ty.name().ends_with("Array") {
        return format!("{kind}:{}", atom_of(ty, value));
    }
    match value {
        Value::List(items) => {
            let parts: Vec<String> = items.iter().map(|item| atom_of(ty, item)).collect();
            format!("{kind}:[{}]", parts.join(","))
        }
        other => panic!("array type {} cannot render {other:?}", ty.name()),
    }
}

fn dump(buf: &[u8]) -> String {
    let game = match parse_game_data(buf) {
        Ok(game) => game,
        Err(err) => return format!("error {err}\n"),
    };
    let mut lines = vec![format!(
        "header {} {:08x} {:08x} {} {} {}",
        game.size,
        game.version,
        game.data_start,
        game.len(),
        game.bool64.len(),
        game.warnings.len()
    )];
    for warning in &game.warnings {
        lines.push(format!("warning {warning}"));
    }
    for key in &game.bool64 {
        lines.push(format!("bool64 {key:016x}"));
    }
    for entry in game.entries() {
        let offset = match entry.data_offset {
            Some(offset) => format!("{offset:x}"),
            None => String::from("-"),
        };
        lines.push(format!(
            "entry {:08x} {:06x} {} {} {}",
            entry.hash,
            entry.record_offset,
            entry.ty,
            offset,
            render(entry.ty, &entry.value)
        ));
    }
    lines.join("\n") + "\n"
}

fn render_change(change: &Change) -> String {
    let key = match change.key {
        Key::Hash(hash) => format!("hash:{hash:08x}"),
        Key::Bool64(key) => format!("b64:0x{key:016X}"),
    };
    let cell = |value: &Option<Value>| match value {
        Some(value) => render(change.ty, value),
        None => String::from("none"),
    };
    let indices = match &change.indices {
        Some(indices) => format!(
            "[{}]",
            indices
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(",")
        ),
        None => String::from("-"),
    };
    format!(
        "change {key} {} {} {} {indices}",
        change.ty,
        cell(&change.old),
        cell(&change.new)
    )
}

#[test]
fn murmur_matches_golden() {
    let text = fs::read_to_string(dir().join("murmur.txt")).expect("read murmur golden");
    let mut lines = 0;
    for line in text.lines() {
        let parts: Vec<&str> = line.split(' ').collect();
        lines += 1;
        match parts.as_slice() {
            ["murmur", input, want] => {
                let got = hex32(murmur3_str(&from_codepoints(input)));
                assert_eq!(&got, want, "murmur3 of {input}");
            }
            ["seed", input, seed, want] => {
                let seed: u32 = seed.parse().expect("seed");
                let got = hex32(murmur3(from_codepoints(input).as_bytes(), seed));
                assert_eq!(&got, want, "murmur3 of {input} with seed {seed}");
            }
            ["hex32", input, want] => {
                let got = hex32(input.parse().expect("u32"));
                assert_eq!(&got, want, "hex32 of {input}");
            }
            ["hex64", input, want] => {
                let got = hex64(input.parse().expect("u64"));
                assert_eq!(&got, want, "hex64 of {input}");
            }
            other => panic!("murmur.txt line {lines} is not understood: {other:?}"),
        }
    }
    assert!(lines > 0, "murmur.txt is empty");
}

fn from_codepoints(input: &str) -> String {
    if input == "-" {
        return String::new();
    }
    input
        .split(',')
        .map(|code| {
            let code = u32::from_str_radix(code, 16)
                .unwrap_or_else(|err| panic!("{code} is not hex: {err}"));
            char::from_u32(code).unwrap_or_else(|| panic!("{code} is not a scalar value"))
        })
        .collect()
}

#[test]
fn every_fixture_matches_its_dump() {
    let bins = names(".bin");
    let dumps = names(".dump");
    assert_eq!(bins, dumps, "every .bin needs a .dump and the reverse");
    assert!(!bins.is_empty(), "no fixtures in {}", dir().display());
    for name in bins {
        let buf = fs::read(dir().join(format!("{name}.bin"))).expect("read fixture");
        let expected = fs::read_to_string(dir().join(format!("{name}.dump"))).expect("read golden");
        let actual = dump(&buf);
        assert_eq!(
            actual,
            expected,
            "{name}.bin diverged from its golden:\n{}",
            first_diff(&actual, &expected)
        );
    }
}

#[test]
fn diff_matches_golden() {
    let a = fs::read(dir().join("diff-a.bin")).expect("read diff-a");
    let b = fs::read(dir().join("diff-b.bin")).expect("read diff-b");
    let game_a = parse_game_data(&a).expect("parse diff-a");
    let game_b = parse_game_data(&b).expect("parse diff-b");
    let mut lines = vec![String::from("diff diff-a.bin diff-b.bin")];
    lines.extend(diff_game_data(&game_a, &game_b).iter().map(render_change));
    lines.push(String::from("diff diff-b.bin diff-a.bin"));
    lines.extend(diff_game_data(&game_b, &game_a).iter().map(render_change));
    let actual = lines.join("\n") + "\n";
    let expected = fs::read_to_string(dir().join("diff.txt")).expect("read diff golden");
    assert_eq!(actual, expected, "{}", first_diff(&actual, &expected));
}

#[test]
fn corpus_covers_every_type() {
    let mut seen: Vec<&'static str> = Vec::new();
    let mut bool64 = false;
    for name in names(".dump") {
        let text = fs::read_to_string(dir().join(format!("{name}.dump"))).expect("read golden");
        for line in text.lines() {
            if line.starts_with("bool64 ") {
                bool64 = true;
            }
            if let Some(rest) = line.strip_prefix("entry ") {
                if let Some(ty) = rest.split(' ').nth(2) {
                    let ty = TYPE_NAMES
                        .iter()
                        .map(|name| name.name())
                        .find(|name| *name == ty)
                        .unwrap_or_else(|| panic!("{name}.dump has unknown type {ty}"));
                    if !seen.contains(&ty) {
                        seen.push(ty);
                    }
                }
            }
        }
    }
    for ty in TYPE_NAMES {
        match ty {
            TypeName::Bool64bitKey => assert!(bool64, "no fixture contains a Bool64bitKey section"),
            other => assert!(
                seen.contains(&other.name()),
                "no fixture decodes {}",
                other.name()
            ),
        }
    }
}
