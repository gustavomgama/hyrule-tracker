use std::fs;
use std::path::PathBuf;

use gamedata::detect::{EqValue, Rule};
use gamedata::parser::{parse_game_data, GameDataFile};
use htcore::checklist::ChecklistFile;
use htcore::companion::{companion_progress, extend_checklist, CompanionData};
use htcore::mapping::MappingFile;
use htcore::pools::norm;
use model::tracker::{CategoryKind, Confidence, Part};

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/companion")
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

fn load_companion(spec: &str) -> CompanionData {
    if spec == "real" {
        read_json(&root().join("data/companion.json"))
    } else {
        read_json(&dir().join(spec))
    }
}

fn load_save(name: &str) -> GameDataFile {
    let buf = fs::read(dir().join(name)).expect("save fixture");
    parse_game_data(&buf).expect("save parses")
}

#[derive(serde::Deserialize)]
struct CaseSpec {
    name: String,
    companion: String,
    checklist: String,
    mapping: String,
    saves: Vec<String>,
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

fn fields(progress: &model::companion::CompanionProgress) -> Vec<Option<f64>> {
    vec![
        progress.rupees,
        progress.play_seconds,
        progress.jumps,
        progress.rolls,
        progress.swings,
        progress.enemies,
        progress.mask_sales,
    ]
}

fn dump(spec: &CaseSpec) -> Vec<String> {
    let mut checklist = load_checklist(&spec.checklist);
    let mut mapping = load_mapping(&spec.mapping);
    let base = mapping.clone();
    let data = load_companion(&spec.companion);
    extend_checklist(&mut checklist, &mut mapping, &data);
    let mut lines = vec![format!("case {}", spec.name)];
    for (index, category) in checklist.categories.iter().enumerate() {
        lines.push(format!(
            "cat {} {} {} {} {} {} {}",
            index,
            category.id,
            part_text(category.part),
            kind_text(category.kind),
            bit(category.counts_toward100),
            text(Some(&category.label)),
            category.items.len(),
        ));
        for (at, item) in category.items.iter().enumerate() {
            lines.push(format!(
                "item {} {} {} {} {} {} {} {}",
                category.id,
                at,
                text(Some(&item.id)),
                num(Some(item.number)),
                text(Some(&item.name)),
                text(Some(&item.icon_id)),
                text(item.chapter.as_deref()),
                text(item.where_.as_deref()),
            ));
        }
    }
    let mut ids: Vec<&String> = mapping.entries.keys().collect();
    ids.sort();
    for id in ids {
        let entry = &mapping.entries[id];
        if base.entries.get(id) == Some(entry) {
            continue;
        }
        lines.push(format!(
            "map {} {} {} {} {}",
            text(Some(id)),
            text(Some(&entry.label)),
            rule_text(entry.detect.as_ref()),
            text(Some(confidence_text(entry.confidence))),
            text(entry.evidence.as_deref()),
        ));
    }
    for name in &spec.saves {
        let save = load_save(name);
        let progress = companion_progress(&data, &save);
        lines.push(format!("save {name}"));
        let fields = fields(&progress);
        let labels = [
            "rupees",
            "playSeconds",
            "jumps",
            "rolls",
            "swings",
            "enemies",
            "maskSales",
        ];
        for (label, value) in labels.iter().zip(fields) {
            lines.push(format!("prog {} {}", label, num(value)));
        }
        lines.push(format!(
            "prog visited {}",
            if progress.visited.is_empty() {
                String::from("-")
            } else {
                progress.visited.join(",")
            }
        ));
        let mut scores: Vec<&String> = progress.minigame_scores.keys().collect();
        scores.sort();
        for id in scores {
            lines.push(format!(
                "prog score {} {}",
                id,
                num(progress.minigame_scores[id])
            ));
        }
        for trial in &progress.trials {
            lines.push(format!(
                "prog trial {} {} {} {}",
                trial.id,
                text(Some(&trial.label)),
                bit(trial.done),
                num(trial.frames),
            ));
        }
        for rematch in &progress.rematches {
            lines.push(format!(
                "prog rematch {} {}",
                rematch.id,
                num(rematch.frames)
            ));
        }
        for chapter in &progress.chapters {
            lines.push(format!(
                "prog chapter {} {}",
                chapter.id,
                text(Some(&chapter.title))
            ));
            for (at, stage) in chapter.stages.iter().enumerate() {
                lines.push(format!(
                    "prog stage {} {} {} {} {}",
                    chapter.id,
                    at,
                    text(Some(&stage.label)),
                    bit(stage.done),
                    bit(stage.started),
                ));
            }
        }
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
fn companion_matches_golden() {
    let cases: Vec<CaseSpec> = read_json(&dir().join("cases.json"));
    let actual = cases.iter().flat_map(dump).collect::<Vec<_>>().join("\n");
    let expected = fs::read_to_string(dir().join("answers.txt"))
        .expect("answers fixture")
        .trim_end_matches('\n')
        .to_string();
    assert_eq!(
        first_diff(&actual, &expected),
        "identical",
        "companion golden mismatch"
    );
}
