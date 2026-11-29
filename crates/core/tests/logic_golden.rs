use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;

use gamedata::parser::{parse_game_data, GameDataFile};
use htcore::checklist::ChecklistFile;
use htcore::descriptions::{apply_descriptions, DescriptionsFile};
use htcore::logic::{
    evaluate_logic, lint_logic, location_needs, missing_label, parse_expr, requirement_labels,
    rows_of, Expr, Logic, LogicFile, LogicLocation, RowRef, Warp,
};
use model::tracker::Age;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/logic")
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_json<T: serde::de::DeserializeOwned>(path: &PathBuf) -> T {
    let body = fs::read_to_string(path).expect("fixture json");
    serde_json::from_str(&body).expect("fixture json shape")
}

fn load_logic(spec: &str) -> LogicFile {
    if spec == "mini" {
        read_json(&dir().join("mini.json"))
    } else {
        read_json(&root().join("data/logic.json"))
    }
}

fn load_save(name: &str) -> GameDataFile {
    let buf = fs::read(dir().join(name)).expect("save fixture");
    parse_game_data(&buf).expect("save parses")
}

#[derive(serde::Deserialize)]
struct CaseSpec {
    name: String,
    data: String,
    save: String,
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

fn texts(values: &[String]) -> String {
    if values.is_empty() {
        return String::from("-");
    }
    values
        .iter()
        .map(|value| text(Some(value)))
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

fn opt_bit(value: Option<bool>) -> &'static str {
    match value {
        None => "-",
        Some(inner) => bit(inner),
    }
}

fn age_text(age: Age) -> &'static str {
    match age {
        Age::Child => "child",
        Age::Adult => "adult",
    }
}

fn age_list(ages: &[Age]) -> String {
    if ages.is_empty() {
        return String::from("-");
    }
    ages.iter()
        .map(|age| age_text(*age))
        .collect::<Vec<_>>()
        .join(",")
}

fn expr_text(expr: &Expr) -> String {
    match expr {
        Expr::And(args) => format!(
            "and({})",
            args.iter().map(expr_text).collect::<Vec<_>>().join(",")
        ),
        Expr::Or(args) => format!(
            "or({})",
            args.iter().map(expr_text).collect::<Vec<_>>().join(",")
        ),
        Expr::Atom(name) => format!("atom:{name}"),
        Expr::Num { name, min } => format!("num:{name}>={min}"),
        Expr::Const(value) => format!("const:{}", if *value { 1 } else { 0 }),
    }
}

fn mutants(real: &LogicFile) -> Vec<(&'static str, LogicFile)> {
    let mut out = Vec::new();

    let mut data = real.clone();
    data.macros
        .insert(String::from("Broken"), String::from("NoSuchThing"));
    out.push(("macro-name", data));

    let mut data = real.clone();
    data.macros
        .insert(String::from("Broken"), String::from("Broken and ("));
    out.push(("macro-parse", data));

    let mut data = real.clone();
    data.can_be_adult = String::from("(MasterSword");
    out.push(("can-be-adult", data));

    let mut data = real.clone();
    data.regions
        .get_mut("Kokiri Forest")
        .expect("start region")
        .exits
        .insert(String::from("Nowhere"), String::from("true"));
    out.push(("exit-region", data));

    let mut data = real.clone();
    data.regions
        .get_mut("Kokiri Forest")
        .expect("start region")
        .exits
        .insert(String::from("Hyrule Field"), String::from("NoSuchThing"));
    out.push(("exit-expr", data));

    let mut data = real.clone();
    data.warps.push(Warp {
        to: String::from("Nowhere"),
        needs: String::from("true"),
    });
    out.push(("warp-region", data));

    let mut data = real.clone();
    data.warps[0].needs = String::from("NoSuchThing");
    out.push(("warp-expr", data));

    let mut data = real.clone();
    data.start.child = String::from("Nowhere");
    out.push(("start", data));

    let mut data = real.clone();
    data.locations.insert(
        String::from("nope#1"),
        LogicLocation {
            region: None,
            age: None,
            needs: Some(String::from("true")),
            night: None,
            unsure: None,
            note: None,
        },
    );
    out.push(("location-row", data));

    let mut data = real.clone();
    data.locations
        .get_mut("heart_pieces#1")
        .expect("logic row")
        .region = Some(String::from("Nowhere"));
    out.push(("location-region", data));

    let mut data = real.clone();
    data.locations
        .get_mut("heart_pieces#1")
        .expect("logic row")
        .needs = Some(String::from("NoSuchThing"));
    out.push(("location-name", data));

    let mut data = real.clone();
    data.category_needs
        .as_mut()
        .expect("category needs")
        .insert(String::from("gold_skulltulas"), String::from("NoSuchThing"));
    out.push(("category", data));

    let mut data = real.clone();
    data.progressive
        .as_mut()
        .expect("progressive")
        .get_mut("seed_bag")
        .expect("seed bag")
        .rows = vec![String::from("capacity#7")];
    out.push(("rows-differ", data));

    let mut data = real.clone();
    data.progressive
        .as_mut()
        .expect("progressive")
        .get_mut("seed_bag")
        .expect("seed bag")
        .rows[0] = String::from("capacity#999");
    out.push(("progressive-row", data));

    let mut data = real.clone();
    data.progressive
        .as_mut()
        .expect("progressive")
        .get_mut("seed_bag")
        .expect("seed bag")
        .have[0] = String::from("NoSuchThing");
    out.push(("progressive-have", data));

    let mut data = real.clone();
    data.progressive
        .as_mut()
        .expect("progressive")
        .get_mut("seed_bag")
        .expect("seed bag")
        .sources[0]
        .region = String::from("Nowhere");
    out.push(("progressive-region", data));

    let mut data = real.clone();
    data.progressive
        .as_mut()
        .expect("progressive")
        .get_mut("seed_bag")
        .expect("seed bag")
        .sources[0]
        .done = Some(String::from("NoSuchThing"));
    out.push(("progressive-done", data));

    let mut data = real.clone();
    data.region_aliases
        .insert(String::from("Nowhere"), String::from("Nowhere"));
    out.push(("alias", data));

    let mut data = real.clone();
    data.labels.as_mut().expect("labels").remove("Explosives");
    out.push(("no-label", data));

    out
}

fn fixed_lines(real: &LogicFile, rows: &[RowRef], row_keys: &HashSet<String>) -> Vec<String> {
    let mut lines = Vec::new();
    for name in [
        "Explosives",
        "HookshotItem",
        "Tokens 50",
        "Tokens 30",
        "adult",
        "Nope",
    ] {
        lines.push(format!(
            "label {} {}",
            text(Some(name)),
            text(Some(&missing_label(real, name)))
        ));
    }
    let labelled = [
        "(child and DinsFireItem and BlastOrSmash) or (adult and Hookshot)",
        "Tokens>=50",
        "child or Hookshot or Hookshot",
        "",
    ];
    for src in labelled {
        lines.push(format!(
            "labels {} {}",
            text(Some(src)),
            texts(&requirement_labels(Some(real), Some(src)))
        ));
    }
    lines.push(format!(
        "labels - {}",
        texts(&requirement_labels(Some(real), None))
    ));
    let sources = [
        "child and A or adult and B",
        "(child or adult) and Bombs",
        "Tokens>=50",
        "true",
        "not",
        "A and (B or C)",
    ];
    for src in sources {
        let dump = expr_text(&parse_expr(src).expect("expr parses"));
        lines.push(format!("expr {} {}", text(Some(src)), text(Some(&dump))));
    }
    for row in rows {
        lines.push(format!(
            "nav {} {}",
            text(Some(&row.key)),
            text(location_needs(real, &row.key).as_deref())
        ));
    }
    let checklist: ChecklistFile = read_json(&root().join("data/checklist.json"));
    let descriptions: DescriptionsFile = read_json(&root().join("data/descriptions.json"));
    let described = apply_descriptions(&checklist, &descriptions);
    let mut before = HashMap::new();
    for category in &checklist.categories {
        for item in &category.items {
            before.insert(item.id.as_str(), item);
        }
    }
    for category in &described.categories {
        for item in &category.items {
            let old = before[item.id.as_str()];
            if old.name == item.name && old.where_ == item.where_ {
                continue;
            }
            lines.push(format!(
                "desc {} {} {}",
                text(Some(&item.id)),
                text(Some(&item.name)),
                text(item.where_.as_deref())
            ));
        }
    }
    let mut blocks: Vec<(&str, LogicFile)> = vec![("real", real.clone())];
    blocks.push(("mini", load_logic("mini")));
    blocks.extend(mutants(real));
    for (name, data) in &blocks {
        lines.push(format!("lint {name}"));
        let mut errs = lint_logic(data, row_keys);
        errs.sort();
        for err in &errs {
            lines.push(format!("err {}", text(Some(err))));
        }
    }
    let fails: [(&str, &str); 6] = [
        ("real", "NoSuchName"),
        ("real", "Tokens>=50 and"),
        ("real", "(child"),
        ("real", "child adult"),
        ("real", "Foo>=3"),
        ("mini", "Loop"),
    ];
    for (spec, src) in fails {
        let data = load_logic(spec);
        let save = load_save("empty.bin");
        let message = match Logic::new(&data, &save).test(Some(src), Age::Child, None) {
            Ok(_) => String::new(),
            Err(err) => err,
        };
        lines.push(format!(
            "fail {} empty.bin {} {}",
            spec,
            text(Some(src)),
            text(Some(&message))
        ));
    }
    lines
}

fn case_lines(spec: &CaseSpec, rows: &[RowRef]) -> Vec<String> {
    let data = load_logic(&spec.data);
    let save = load_save(&spec.save);
    let logic = Logic::new(&data, &save);
    let mut child = logic
        .reachable(Age::Child)
        .expect("child reach")
        .into_iter()
        .collect::<Vec<_>>();
    child.sort();
    let mut adult = logic
        .reachable(Age::Adult)
        .expect("adult reach")
        .into_iter()
        .collect::<Vec<_>>();
    adult.sort();
    let mut lines = vec![
        format!("case {}", spec.name),
        format!("data {}", spec.data),
        format!("adult {}", bit(logic.can_be_adult().expect("can be adult"))),
        format!("reach child {}", texts(&child)),
        format!("reach adult {}", texts(&adult)),
    ];
    let status = evaluate_logic(&data, &save, rows).expect("evaluate logic");
    for row in rows {
        let Some(status) = status.get(&row.id) else {
            continue;
        };
        lines.push(format!(
            "row {} {} {} {} {} {} {} {} {}",
            text(Some(&row.key)),
            text(Some(&row.id)),
            age_list(&status.ages),
            text(Some(&status.region)),
            text(status.needs.as_deref()),
            opt_bit(status.night),
            opt_bit(status.unsure),
            text(status.note.as_deref()),
            texts(&status.missing)
        ));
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
fn logic_matches_golden() {
    let cases: Vec<CaseSpec> = read_json(&dir().join("cases.json"));
    let checklist: ChecklistFile = read_json(&root().join("data/checklist.json"));
    let rows = rows_of(&checklist);
    let row_keys: HashSet<String> = rows.iter().map(|row| row.key.clone()).collect();
    let real = load_logic("real");
    let mut lines = fixed_lines(&real, &rows, &row_keys);
    for spec in &cases {
        lines.extend(case_lines(spec, &rows));
    }
    let actual = lines.join("\n");
    let expected = fs::read_to_string(dir().join("answers.txt"))
        .expect("answers fixture")
        .trim_end_matches('\n')
        .to_string();
    assert_eq!(
        first_diff(&actual, &expected),
        "identical",
        "logic golden mismatch"
    );
}
