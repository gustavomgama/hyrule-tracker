use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use gamedata::detect::{evaluate, evaluate_counter, rule_keys, CounterRule, Rule, State};
use gamedata::diff::Key;
use gamedata::parser::{parse_game_data, GameDataFile};
use serde::Deserialize;

#[derive(Deserialize)]
struct Cases {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    save: String,
    rules: Vec<Rule>,
    counters: Vec<CounterRule>,
    corpus: bool,
}

#[derive(Deserialize)]
struct Mapping {
    entries: BTreeMap<String, Entry>,
    counters: BTreeMap<String, CounterRule>,
}

#[derive(Deserialize)]
struct Entry {
    detect: Rule,
}

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn dir() -> PathBuf {
    here().join("../../fixtures/mapping")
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

fn state(state: State) -> &'static str {
    match state {
        State::Yes => "yes",
        State::No => "no",
        State::Unknown => "unknown",
    }
}

fn bits(number: f64) -> String {
    format!("{:016x}", number.to_bits())
}

fn counter(number: Option<f64>) -> String {
    number.map_or_else(|| String::from("-"), bits)
}

fn keys(rule: &Rule) -> String {
    let mut set = BTreeSet::new();
    rule_keys(rule, &mut set);
    let mut hashes = Vec::new();
    let mut flags = Vec::new();
    for key in set {
        match key {
            Key::Hash(hash) => hashes.push(format!("{hash:08x}")),
            Key::Bool64(flag) => flags.push(format!("b64:{flag:016x}")),
        }
    }
    if hashes.is_empty() && flags.is_empty() {
        return String::from("-");
    }
    hashes.extend(flags);
    hashes.join(",")
}

fn answer(case: &Case, game: &GameDataFile, mapping: Option<&Mapping>) -> Vec<String> {
    let mut lines = vec![format!("case {}", case.name)];
    for (index, rule) in case.rules.iter().enumerate() {
        lines.push(format!(
            "rule {index} {} {}",
            state(evaluate(rule, game)),
            keys(rule)
        ));
    }
    for (index, rule) in case.counters.iter().enumerate() {
        lines.push(format!(
            "counter {index} {}",
            counter(evaluate_counter(rule, game))
        ));
    }
    if let Some(mapping) = mapping {
        for (name, entry) in &mapping.entries {
            lines.push(format!(
                "corpus {name} {}",
                state(evaluate(&entry.detect, game))
            ));
        }
        for (name, rule) in &mapping.counters {
            lines.push(format!(
                "corpuscounter {name} {}",
                counter(evaluate_counter(rule, game))
            ));
        }
    }
    lines
}

#[test]
fn mapping_matches_golden() {
    let cases: Cases = serde_json::from_str(
        &fs::read_to_string(dir().join("cases.json")).expect("read cases.json"),
    )
    .expect("parse cases.json");
    let mapping: Mapping = serde_json::from_str(
        &fs::read_to_string(here().join("../../data/save-mapping.json"))
            .expect("read save-mapping"),
    )
    .expect("parse save-mapping.json");
    let mut lines = Vec::new();
    let mut names = Vec::new();
    for case in &cases.cases {
        let buf = fs::read(dir().join(&case.save)).expect("read save");
        let game = parse_game_data(&buf).expect("parse save");
        lines.extend(answer(case, &game, case.corpus.then_some(&mapping)));
        names.push(case.name.as_str());
    }
    let actual = lines.join("\n") + "\n";
    let expected = fs::read_to_string(dir().join("answers.txt")).expect("read answers golden");
    assert_eq!(
        actual,
        expected,
        "mapping goldens diverged for {names:?}:\n{}",
        first_diff(&actual, &expected)
    );
}
