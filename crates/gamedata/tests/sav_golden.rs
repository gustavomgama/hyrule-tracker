use std::fs;
use std::path::PathBuf;

use gamedata::cli;

#[derive(serde::Deserialize)]
struct Case {
    name: String,
    args: Vec<String>,
    code: i32,
    out: String,
    err: String,
    #[serde(default)]
    names: Option<serde_json::Value>,
}

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn first_diff(actual: &str, expected: &str) -> String {
    let a: Vec<&str> = actual.lines().collect();
    let b: Vec<&str> = expected.lines().collect();
    for i in 0..a.len().max(b.len()) {
        let got = a.get(i).copied().unwrap_or("<missing>");
        let want = b.get(i).copied().unwrap_or("<missing>");
        if got != want {
            return format!("line {}:\n  rust: {got:?}\n  ts:   {want:?}", i + 1);
        }
    }
    "identical".to_string()
}

fn case_dir() -> PathBuf {
    std::env::temp_dir().join(format!("ht-sav-golden-{}", std::process::id()))
}

#[test]
fn sav_cli_matches_typescript_goldens() {
    let fixtures = dir();
    let text = fs::read_to_string(fixtures.join("sav").join("cli.json")).expect("cli.json");
    let cases: Vec<Case> = serde_json::from_str(&text).expect("cli cases");
    let cwd = case_dir();
    let fix = fixtures.display().to_string();
    let names_path = cwd.join("local").join("names.json");
    let norm = |text: &str| {
        text.replace(&names_path.display().to_string(), "<out>")
            .replace(&fix, "<FIXTURES>")
    };
    let mut failures: Vec<String> = Vec::new();

    for case in &cases {
        let _ = fs::remove_dir_all(&cwd);
        fs::create_dir_all(&cwd).expect("cwd");
        if let Some(names) = &case.names {
            fs::create_dir_all(cwd.join("local")).expect("local");
            fs::write(&names_path, serde_json::to_vec(names).expect("names json"))
                .expect("names file");
        }
        let args: Vec<String> = case
            .args
            .iter()
            .map(|arg| arg.replace("<FIXTURES>", &fix))
            .collect();
        let output = cli::run(&args, &cwd);
        if output.code != case.code {
            failures.push(format!(
                "{}: code {} != {}",
                case.name, output.code, case.code
            ));
            continue;
        }
        let got_out = norm(&output.out);
        if got_out != case.out {
            failures.push(format!(
                "{}: stdout {}",
                case.name,
                first_diff(&got_out, &case.out)
            ));
        }
        let got_err = norm(&output.err);
        if got_err != case.err {
            failures.push(format!(
                "{}: stderr {}",
                case.name,
                first_diff(&got_err, &case.err)
            ));
        }
        if case.name == "names-run" {
            let wanted =
                fs::read_to_string(fixtures.join("sav").join("names.json")).expect("names.json");
            match fs::read_to_string(&names_path) {
                Ok(written) => {
                    if written != wanted {
                        failures.push(format!(
                            "names-run: names.json {}",
                            first_diff(&written, &wanted)
                        ));
                    }
                }
                Err(err) => failures.push(format!("names-run: names.json {err}")),
            }
        }
    }

    let _ = fs::remove_dir_all(&cwd);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
