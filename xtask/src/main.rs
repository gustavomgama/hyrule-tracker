mod assets;
mod web;

use std::fs;
use std::path::Path;
use std::process::{exit, Command};

const DISPOSITIONS: [&str; 4] = ["ported", "shared", "legacy-only", "pending"];

const CORPUS: [(&str, &str); 10] = [
    ("model", "fixtures/model"),
    ("gamedata", "fixtures/gamedata"),
    ("mapping", "fixtures/mapping"),
    ("saves", "fixtures/saves"),
    ("tracker", "fixtures/tracker"),
    ("companion", "fixtures/companion"),
    ("logic", "fixtures/logic"),
    ("sav", "fixtures/sav"),
    ("totk", "fixtures/totk"),
    ("state", "test-fixtures/state"),
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("upstream") => upstream(&args[1..]),
        Some("golden") => golden(&args[1..]),
        Some("assets") => assets(&args[1..]),
        Some("web") => web(),
        _ => {
            eprintln!(
                "usage: cargo xtask upstream [--no-fetch]\n       cargo xtask golden\n       cargo xtask assets [atlas|items|reference]\n       cargo xtask web"
            );
            2
        }
    };
    exit(code)
}

fn assets(args: &[String]) -> i32 {
    match run_assets(args) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error {err}");
            1
        }
    }
}

fn run_assets(args: &[String]) -> Result<i32, String> {
    let root = git(&["rev-parse", "--show-toplevel"])?;
    crate::assets::run(Path::new(&root), args)?;
    Ok(0)
}

fn web() -> i32 {
    match run_web() {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("error {err}");
            1
        }
    }
}

fn run_web() -> Result<(), String> {
    let root = git(&["rev-parse", "--show-toplevel"])?;
    crate::web::run(Path::new(&root), &Path::new(&root).join("dist"))
}

fn golden(_args: &[String]) -> i32 {
    match run_golden() {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error {err}");
            1
        }
    }
}

fn run_golden() -> Result<i32, String> {
    let root = git(&["rev-parse", "--show-toplevel"])?;
    let npx = if cfg!(windows) { "npx.cmd" } else { "npx" };
    for (area, output) in CORPUS {
        let script = format!("scripts/{area}-fixtures.ts");
        let status = Command::new(npx)
            .args(["tsx", &script])
            .current_dir(&root)
            .status()
            .map_err(|err| format!("{npx} not found: {err}"))?;
        if !status.success() {
            return Err(format!(
                "{script} exited {}",
                status.code().unwrap_or_default()
            ));
        }
        println!("corpus {area} written to {output}");
    }
    let dirty = git(&[
        "status",
        "--porcelain",
        "--",
        "fixtures",
        "test-fixtures",
        "data/totk-island.json",
    ])?;
    let code = golden_verdict(&dirty);
    if !dirty.is_empty() {
        println!("{dirty}");
    }
    println!(
        "golden={}",
        if code == 0 { "reproducible" } else { "drift" }
    );
    Ok(code)
}

fn golden_verdict(dirty: &str) -> i32 {
    if dirty.is_empty() {
        0
    } else {
        1
    }
}

fn upstream(args: &[String]) -> i32 {
    let fetch = !args.iter().any(|arg| arg == "--no-fetch");
    match run_upstream(fetch) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error {err}");
            1
        }
    }
}

fn run_upstream(fetch: bool) -> Result<i32, String> {
    let root = git(&["rev-parse", "--show-toplevel"])?;
    let ledger_path = Path::new(&root).join("docs/upstream-sync.md");
    let text = fs::read_to_string(&ledger_path)
        .map_err(|err| format!("read {}: {err}", ledger_path.display()))?;
    let ledger = Ledger::parse(&text)?;

    if fetch {
        git(&["fetch", "--quiet", "upstream", "master"])?;
    }

    let up = "upstream/master";
    let upstream_sha = git(&["rev-parse", up])?;
    let branch = git(&["rev-parse", "--abbrev-ref", "HEAD"])?;

    if !is_ancestor(&ledger.baseline, up)? {
        return Err(format!(
            "baseline {} is not an ancestor of {up}, ledger baseline is wrong",
            ledger.baseline
        ));
    }
    if !is_ancestor(&ledger.baseline, "HEAD")? {
        return Err(format!(
            "baseline {} is not an ancestor of HEAD, the fork diverged from the sync point",
            ledger.baseline
        ));
    }

    let range = format!("{}..{up}", ledger.baseline);
    let commits = parse_commits(&git(&[
        "log",
        "--reverse",
        "--format=%H%x09%aI%x09%s",
        &range,
    ])?);
    let missing = ledger.uncovered(&commits);

    let counts = git(&[
        "rev-list",
        "--left-right",
        "--count",
        &format!("{up}...HEAD"),
    ])?;
    let mut parts = counts.split_whitespace();
    let behind = parts.next().unwrap_or("0");
    let ahead = parts.next().unwrap_or("0");

    println!("upstream master {upstream_sha} {}", subject(&upstream_sha)?);
    println!(
        "baseline {} {}",
        ledger.baseline,
        subject(&ledger.baseline)?
    );
    println!("branch {branch}");
    println!("after baseline {}", commits.len());
    println!("ledger rows {}", ledger.rows.len());
    println!("pending {}", ledger.pending());
    println!("ahead {ahead} behind {behind}");

    for commit in &missing {
        println!("{} {} {}", commit.sha, commit.date, commit.subject);
    }
    println!("missing {}", missing.len());
    println!(
        "upstream={}",
        if missing.is_empty() { "level" } else { "drift" }
    );

    Ok(exit_code(&missing))
}

fn exit_code(missing: &[Commit]) -> i32 {
    if missing.is_empty() {
        0
    } else {
        1
    }
}

fn git(args: &[&str]) -> Result<String, String> {
    match Command::new("git").args(args).output() {
        Ok(out) if out.status.success() => {
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
        }
        Ok(out) => Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        )),
        Err(err) => Err(format!("git not found: {err}")),
    }
}

fn is_ancestor(ancestor: &str, descendant: &str) -> Result<bool, String> {
    let status = Command::new("git")
        .args(["merge-base", "--is-ancestor", ancestor, descendant])
        .status()
        .map_err(|err| format!("git not found: {err}"))?;
    Ok(status.success())
}

fn subject(sha: &str) -> Result<String, String> {
    git(&["show", "-s", "--format=%s", sha])
}

#[derive(Debug)]
struct Row {
    sha: String,
    area: String,
    disposition: String,
}

#[derive(Debug)]
struct Commit {
    sha: String,
    date: String,
    subject: String,
}

#[derive(Debug)]
struct Ledger {
    baseline: String,
    rows: Vec<Row>,
}

impl Ledger {
    fn parse(text: &str) -> Result<Ledger, String> {
        let rows = parse_rows(text);
        let baseline = rows
            .iter()
            .find(|row| row.area == "baseline")
            .map(|row| row.sha.clone())
            .ok_or("ledger has no row with area baseline")?;
        for row in &rows {
            if !DISPOSITIONS.contains(&row.disposition.as_str()) {
                return Err(format!(
                    "ledger row {} has disposition {:?}, expected one of {}",
                    row.sha,
                    row.disposition,
                    DISPOSITIONS.join(", ")
                ));
            }
        }
        Ok(Ledger { baseline, rows })
    }

    fn pending(&self) -> usize {
        self.rows
            .iter()
            .filter(|row| row.disposition == "pending")
            .count()
    }

    fn uncovered(&self, commits: &[Commit]) -> Vec<Commit> {
        commits
            .iter()
            .filter(|commit| !self.rows.iter().any(|row| commit.sha.starts_with(&row.sha)))
            .map(|commit| Commit {
                sha: commit.sha.clone(),
                date: commit.date.clone(),
                subject: commit.subject.clone(),
            })
            .collect()
    }
}

fn parse_rows(text: &str) -> Vec<Row> {
    let mut rows = Vec::new();
    for line in text.lines() {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        if cells.len() < 8 {
            continue;
        }
        let sha = cells[1].trim_matches('`');
        if sha.len() < 7 || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        rows.push(Row {
            sha: sha.to_string(),
            area: cells[4].to_string(),
            disposition: cells[5].trim_matches('`').to_string(),
        });
    }
    rows
}

fn parse_commits(text: &str) -> Vec<Commit> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            Some(Commit {
                sha: parts.next()?.to_string(),
                date: parts.next()?.to_string(),
                subject: parts.next().unwrap_or("").to_string(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEDGER: &str = "\
| Upstream | Date | Subject | Area | Disposition | Rust commit or reason |
| --- | --- | --- | --- | --- | --- |
| `9643ecf` | 2026-11-28 | Release 2.0.7 | baseline | `shared` | Baseline sync point. |
";

    const BASELINE_SHA: &str = "9643ecf4d7cd824ff2b5718f57f9075d2c3d6e56";
    const PLANTED_SHA: &str = "aaaaaaa0000000000000000000000000000000aa";

    fn commit(sha: &str) -> Commit {
        Commit {
            sha: sha.to_string(),
            date: "2026-11-29".to_string(),
            subject: "Upstream work".to_string(),
        }
    }

    #[test]
    fn baseline_and_rows_are_read_from_the_ledger() {
        let ledger = Ledger::parse(LEDGER).unwrap();
        assert_eq!(ledger.baseline, "9643ecf");
        assert_eq!(ledger.rows.len(), 1);
        assert_eq!(ledger.pending(), 0);
    }

    #[test]
    fn a_ledger_row_covers_its_commit() {
        let ledger = Ledger::parse(LEDGER).unwrap();
        assert!(ledger.uncovered(&[commit(BASELINE_SHA)]).is_empty());
        assert_eq!(exit_code(&[]), 0);
    }

    #[test]
    fn planted_drift_fails_the_gate() {
        let ledger = Ledger::parse(LEDGER).unwrap();
        let missing = ledger.uncovered(&[commit(BASELINE_SHA), commit(PLANTED_SHA)]);
        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0].sha, PLANTED_SHA);
        assert_eq!(exit_code(&missing), 1);
    }

    #[test]
    fn a_ledger_without_a_baseline_is_rejected() {
        let text = "| `9643ecf` | 2026-11-28 | Release 2.0.7 | sync | `shared` | No baseline. |";
        assert!(Ledger::parse(text).is_err());
    }

    #[test]
    fn an_unknown_disposition_is_rejected() {
        let text = "| `9643ecf` | 2026-11-28 | Release 2.0.7 | baseline | `done` | Typo. |";
        assert!(Ledger::parse(text).is_err());
    }

    #[test]
    fn pending_rows_are_counted() {
        let text = "\
| `9643ecf` | 2026-11-28 | Release 2.0.7 | baseline | `shared` | Baseline. |
| `aaaaaaa` | 2026-11-29 | Upstream work | src/core | `pending` | Triage. |
";
        let ledger = Ledger::parse(text).unwrap();
        assert_eq!(ledger.pending(), 1);
        assert_eq!(ledger.rows.len(), 2);
    }

    #[test]
    fn a_clean_fixture_tree_is_reproducible() {
        assert_eq!(golden_verdict(""), 0);
        assert_eq!(golden_verdict(" M fixtures/sav/cli.json"), 1);
        assert_eq!(golden_verdict("?? fixtures/sav/extra.bin"), 1);
    }
}
