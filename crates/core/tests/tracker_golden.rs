use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use gamedata::detect::{key_of, EqValue, Rule};
use gamedata::parser::{parse_game_data, GameDataFile};
use htcore::checklist::ChecklistFile;
use htcore::mapping::MappingFile;
use htcore::pools::{norm, LearnedGroup};
use htcore::tracker::{Evaluation, Tracker};
use model::tracker::{CategoryKind, Confidence, ItemState, Part, Placeholder, TrackedCategory};

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tracker")
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_json<T: serde::de::DeserializeOwned>(path: &PathBuf) -> T {
    let body = fs::read_to_string(path).expect("fixture json");
    serde_json::from_str(&body).expect("fixture json shape")
}

fn load_checklist(spec: &str) -> ChecklistFile {
    if spec == "real" {
        read_json(&root().join("data/checklist.json"))
    } else {
        read_json(&dir().join(spec))
    }
}

fn load_mapping(spec: &str) -> MappingFile {
    if spec == "real" {
        read_json(&root().join("data/save-mapping.json"))
    } else {
        read_json(&dir().join(spec))
    }
}

fn load_save(name: &str) -> GameDataFile {
    let buf = fs::read(dir().join(name)).expect("save fixture");
    parse_game_data(&buf).expect("save parses")
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct CaseSpec {
    name: String,
    checklist: String,
    mapping: String,
    current: String,
    #[serde(default)]
    previous: Option<String>,
    #[serde(default)]
    manual: Option<HashMap<String, bool>>,
    #[serde(default)]
    learned: Option<Vec<LearnedGroup>>,
    #[serde(default)]
    ident_here: Option<Vec<Vec<String>>>,
    #[serde(default)]
    names: Option<Vec<(String, String)>>,
    #[serde(default)]
    enum_names: Option<Vec<(String, String)>>,
}

fn text(value: Option<&str>) -> String {
    match value {
        None => String::from("-"),
        Some("") => String::from("_"),
        Some(inner) => inner
            .chars()
            .map(|c| (c as u32).to_string())
            .collect::<Vec<_>>()
            .join(","),
    }
}

fn texts(list: &[String]) -> String {
    list.iter()
        .map(|item| text(Some(item)))
        .collect::<Vec<_>>()
        .join(";")
}

fn bit(value: bool) -> &'static str {
    if value {
        "1"
    } else {
        "0"
    }
}

fn num(value: Option<f64>) -> String {
    match value {
        None => String::from("-"),
        Some(value) if value.fract() == 0.0 => format!("{}", value as i64),
        Some(value) => format!("{:016x}", value.to_bits()),
    }
}

fn part_text(part: Part) -> &'static str {
    match part {
        Part::A => "A",
        Part::B => "B",
        Part::C => "C",
    }
}

fn kind_text(kind: CategoryKind) -> &'static str {
    match kind {
        CategoryKind::List => "list",
        CategoryKind::Counter => "counter",
    }
}

fn state_text(state: ItemState) -> &'static str {
    match state {
        ItemState::Yes => "yes",
        ItemState::No => "no",
        ItemState::Unknown => "unknown",
        ItemState::Unmapped => "unmapped",
    }
}

fn confidence_text(confidence: Confidence) -> &'static str {
    match confidence {
        Confidence::Confirmed => "confirmed",
        Confidence::Likely => "likely",
        Confidence::Guess => "guess",
    }
}

fn eq_text(value: Option<&EqValue>) -> String {
    match value {
        None => String::from("-"),
        Some(EqValue::Num(number)) => format!("n{}", num(Some(*number))),
        Some(EqValue::Bool(inner)) => format!("b{}", bit(*inner)),
        Some(EqValue::Str(inner)) => format!("s{}", text(Some(inner))),
    }
}

fn rule_text(rule: Option<&Rule>) -> String {
    let Some(rule) = rule else {
        return String::from("-");
    };
    let join = |rules: &[Rule]| {
        rules
            .iter()
            .map(|sub| rule_text(Some(sub)))
            .collect::<Vec<_>>()
            .join("|")
    };
    match rule {
        Rule::Always(inner) => format!("always:{}", bit(inner.always)),
        Rule::B64(inner) => format!("b64:{}", norm(&inner.b64)),
        Rule::Any(inner) => format!("any:{}", join(&inner.any)),
        Rule::All(inner) => format!("all:{}", join(&inner.all)),
        Rule::Count(inner) => format!("count:{}:{}", num(Some(inner.gte)), join(&inner.count)),
        Rule::Sum(inner) => format!("sum:{}:{}", num(Some(inner.gte)), inner.sum.join("|")),
        Rule::Leaf(inner) => format!(
            "leaf:{}:{}:{}:{}:{}:{}:{}",
            inner.name.as_deref().unwrap_or("-"),
            inner.key.as_deref().unwrap_or("-"),
            num(inner.index),
            num(inner.gte),
            num(inner.lte),
            eq_text(inner.eq.as_ref()),
            inner
                .in_list
                .as_deref()
                .map(|list| list.join("|"))
                .unwrap_or_else(|| String::from("-")),
        ),
    }
}

fn hint_number(category: &TrackedCategory, key: &str) -> Option<f64> {
    match category.hint_values.as_ref()?.get(key)? {
        Placeholder::Number(value) => Some(*value),
        Placeholder::Text(_) => None,
    }
}

fn dump(spec: &CaseSpec) -> Vec<String> {
    let tracker = Tracker::new(
        load_checklist(&spec.checklist),
        load_mapping(&spec.mapping),
        spec.learned.as_deref().unwrap_or(&[]),
    );
    let current = load_save(&spec.current);
    let previous = spec.previous.as_ref().map(|name| load_save(name));
    let manual = spec.manual.clone().unwrap_or_default();
    let mut lines = vec![format!("case {}", spec.name)];
    let Evaluation {
        categories,
        summary,
    } = tracker.evaluate(&current, &manual, previous.as_ref());
    for category in &categories {
        lines.push(format!(
            "cat {} {} {} {} {} {} {} {} {} {} {} {} {}",
            category.id,
            part_text(category.part),
            kind_text(category.kind),
            bit(category.counts_toward100),
            num(Some(category.done)),
            num(Some(category.total)),
            num(category.value.flatten()),
            num(category.max),
            text(category.counter_confidence.as_deref()),
            text(category.note.as_deref()),
            text(category.hint.as_deref()),
            num(hint_number(category, "n")),
            num(hint_number(category, "matched")),
        ));
        for item in &category.items {
            lines.push(format!(
                "item {} {} {} {} {} {} {} {} {}",
                item.id,
                state_text(item.state),
                bit(item.manual),
                bit(item.done),
                bit(item.just_collected.unwrap_or(false)),
                text(item.confidence.map(confidence_text)),
                num(Some(item.number)),
                text(Some(&item.name)),
                text(item.chapter.as_deref()),
            ));
        }
    }
    lines.push(format!(
        "sum {} {} {} {} {} {} {} {} {}",
        num(summary.hearts),
        num(Some(summary.max_hearts_possible)),
        num(summary.heart_pieces_held),
        num(summary.tokens),
        num(Some(summary.percent)),
        num(Some(summary.done_a)),
        num(Some(summary.total_a)),
        num(summary.next_reward.as_ref().map(|reward| reward.tokens)),
        text(
            summary
                .next_reward
                .as_ref()
                .map(|reward| reward.reward.as_str())
        ),
    ));
    lines.push(format!("claims {}", summary.claimable.len()));
    for reward in &summary.claimable {
        lines.push(format!(
            "claim {} {}",
            num(Some(reward.tokens)),
            text(Some(&reward.reward)),
        ));
    }
    let mut ids: Vec<&String> = tracker.mapping.entries.keys().collect();
    ids.sort();
    for id in ids {
        let entry = &tracker.mapping.entries[id];
        lines.push(format!(
            "lentry {} {} {} {}",
            id,
            text(Some(&entry.label)),
            rule_text(entry.detect.as_ref()),
            text(Some(confidence_text(entry.confidence))),
        ));
        let base = tracker
            .base_mapping
            .entries
            .get(id)
            .and_then(|base| base.detect.as_ref());
        if base != entry.detect.as_ref() {
            lines.push(format!("lev {} {}", id, text(entry.evidence.as_deref())));
        }
    }
    for pool in &tracker.pools {
        lines.push(format!(
            "pool {} {}",
            pool.flags.join(","),
            pool.rows.join(",")
        ));
    }
    if let Some(previous) = previous.as_ref() {
        let heres: Vec<Option<Vec<String>>> = match &spec.ident_here {
            Some(list) => list
                .iter()
                .map(|inner| Some(inner.clone()))
                .collect::<Vec<_>>(),
            None => vec![None],
        };
        for here in &heres {
            let found = tracker.identifications(previous, &current, here.as_deref());
            let tag = match here {
                None => String::from("none"),
                Some(inner) if inner.is_empty() => String::from("empty"),
                Some(inner) => texts(inner),
            };
            lines.push(format!(
                "idn {} {} {}",
                tag,
                found.ask.len(),
                found.auto.len()
            ));
            for ask in &found.ask {
                let candidates = ask
                    .candidates
                    .iter()
                    .map(|candidate| candidate.id.clone())
                    .collect::<Vec<_>>()
                    .join(",");
                let others = ask
                    .others
                    .as_ref()
                    .map(|list| {
                        list.iter()
                            .map(|candidate| candidate.id.clone())
                            .collect::<Vec<_>>()
                            .join(",")
                    })
                    .unwrap_or_else(|| String::from("-"));
                lines.push(format!(
                    "ask {} {} {} {} {} {} {}",
                    num(Some(ask.pick)),
                    ask.id,
                    ask.flags.join(","),
                    candidates,
                    others,
                    text(Some(&ask.category_label)),
                    text(Some(&ask.area)),
                ));
            }
            for auto in &found.auto {
                lines.push(format!(
                    "auto {} {} {}",
                    auto.flags.join(","),
                    auto.items.join(","),
                    text(auto.area.as_deref()),
                ));
            }
        }
        let names: HashMap<u32, String> = spec
            .names
            .iter()
            .flatten()
            .map(|(name, display)| (key_of(Some(name), None).expect("name key"), display.clone()))
            .collect();
        let enums: HashMap<u32, String> = spec
            .enum_names
            .iter()
            .flatten()
            .map(|(name, display)| (key_of(Some(name), None).expect("name key"), display.clone()))
            .collect();
        let name_arg = (!names.is_empty()).then_some(&names);
        let enum_arg = (!enums.is_empty()).then_some(&enums);
        let report = tracker.describe_changes(previous, &current, "fixture", name_arg, enum_arg);
        for row in &report.known {
            lines.push(format!(
                "chg {} {} {} {} {} {}",
                row.key,
                row.type_,
                text(Some(&row.old)),
                text(Some(&row.new)),
                text(row.name.as_deref()),
                row.entries
                    .as_deref()
                    .map(texts)
                    .unwrap_or_else(|| String::from("-")),
            ));
        }
        for row in &report.unknown {
            lines.push(format!(
                "unk {} {} {} {} {}",
                row.key,
                row.type_,
                text(Some(&row.old)),
                text(Some(&row.new)),
                text(row.name.as_deref()),
            ));
        }
        lines.push(format!("hidden {}", num(Some(report.hidden_noise))));
    }
    lines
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

#[test]
fn tracker_matches_golden() {
    let cases: Vec<CaseSpec> = read_json(&dir().join("cases.json"));
    let actual = cases.iter().flat_map(dump).collect::<Vec<_>>().join("\n") + "\n";
    let expected = fs::read_to_string(dir().join("answers.txt")).expect("answers");
    assert_eq!(actual, expected, "{}", first_diff(&actual, &expected));
}
