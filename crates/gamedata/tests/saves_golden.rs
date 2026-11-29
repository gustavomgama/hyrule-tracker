use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use gamedata::saves::{
    candidate_game_folders, detect_in_folders, installation_label, is_game_file,
    known_game_folders, latest_save_folders_by_program, latest_user_folder, list_profiles,
    list_slots, most_recent_slot, preferred_user_folder, profile_id_of, program_name,
    read_save_stable, read_save_time, resolve_picked_folder, resolve_user_folders,
    user_folder_for_exe, Roots,
};

struct Case {
    name: String,
    setup: Vec<Vec<String>>,
    queries: Vec<Vec<String>>,
}

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures() -> PathBuf {
    here().join("../../fixtures/saves")
}

fn scratch(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("gamedata-saves-{tag}-{}", std::process::id()))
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

fn tokenize(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for ch in line.chars() {
        if ch == '"' {
            quoted = !quoted;
        } else if ch == ' ' && !quoted {
            if !current.is_empty() {
                out.push(std::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn parse_manifest(text: &str) -> Vec<Case> {
    let mut cases: Vec<Case> = Vec::new();
    for line in text.lines() {
        let fields = tokenize(line);
        let Some(op) = fields.first() else { continue };
        if op == "case" {
            cases.push(Case {
                name: fields[1].clone(),
                setup: Vec::new(),
                queries: Vec::new(),
            });
            continue;
        }
        let case = cases.last_mut().expect("case header");
        if op == "q" {
            case.queries.push(fields[1..].to_vec());
        } else {
            case.setup.push(fields);
        }
    }
    cases
}

fn hex_bytes(text: &str) -> Vec<u8> {
    text.as_bytes()
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn set_mtime(path: &Path, seconds: u64) {
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_times(fs::FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(seconds)))
        .unwrap();
}

fn write_config(path: &Path, key: &str, value: &str, builds: bool) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut body = serde_json::Map::new();
    body.insert(
        key.to_string(),
        serde_json::Value::String(value.to_string()),
    );
    let root = if builds {
        let mut wrapper = serde_json::Map::new();
        wrapper.insert(
            String::from("builds"),
            serde_json::Value::Array(vec![serde_json::Value::Object(body)]),
        );
        serde_json::Value::Object(wrapper)
    } else {
        serde_json::Value::Object(body)
    };
    fs::write(path, serde_json::to_string(&root).unwrap()).unwrap();
}

fn materialize(case_dir: &Path, setup: &[Vec<String>]) {
    for fields in setup {
        let target = case_dir.join(&fields[1]);
        match fields[0].as_str() {
            "dir" => fs::create_dir_all(&target).unwrap(),
            "file" => {
                fs::create_dir_all(target.parent().unwrap()).unwrap();
                fs::write(&target, hex_bytes(&fields[2])).unwrap();
            }
            "mtime" => set_mtime(&target, fields[2].parse().unwrap()),
            op => write_config(
                &target,
                &fields[2],
                &case_dir.join(&fields[3]).to_string_lossy(),
                op == "configbuild",
            ),
        }
    }
}

fn rel(case_dir: &Path, target: &Path) -> Option<String> {
    let back = target.strip_prefix(case_dir).ok()?;
    let parts: Vec<String> = back
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    if parts.is_empty() {
        return None;
    }
    Some(parts.join("/"))
}

fn roots(case_dir: &Path) -> Roots {
    Roots {
        home: case_dir.join("home"),
        roaming: case_dir.join("roaming"),
        local: case_dir.join("local"),
        volumes: Vec::new(),
    }
}

fn dash(text: Option<String>) -> String {
    text.unwrap_or_else(|| String::from("-"))
}

fn run(case_dir: &Path, roots: &Roots, fields: &[String]) -> Vec<String> {
    let arg = |index: usize| fields.get(index).cloned().unwrap_or_default();
    let abs = |text: &str| case_dir.join(text);
    let shown = |target: Option<String>| dash(target);
    let paths = |found: Vec<PathBuf>| {
        let mut out: Vec<String> = found
            .into_iter()
            .filter_map(|path| rel(case_dir, &path))
            .collect();
        out.sort();
        out
    };
    let count = |index: usize| arg(index).parse::<usize>().unwrap();
    let slice = |start: usize, size: usize| -> Vec<PathBuf> {
        fields[start.min(fields.len())..(start + size).min(fields.len())]
            .iter()
            .map(|text| abs(text))
            .collect()
    };

    match arg(0).as_str() {
        "resolve" => {
            let found = paths(resolve_user_folders(&abs(&arg(1))));
            if found.is_empty() {
                return vec![format!("resolve {} -", arg(1))];
            }
            found
                .into_iter()
                .map(|path| format!("resolve {} {path}", arg(1)))
                .collect()
        }
        "picked" => {
            let found = paths(resolve_picked_folder(&abs(&arg(1)), count(2)));
            if found.is_empty() {
                return vec![format!("picked {} {} -", arg(1), arg(2))];
            }
            found
                .into_iter()
                .map(|path| format!("picked {} {} {path}", arg(1), arg(2)))
                .collect()
        }
        "latest" => {
            let found = latest_user_folder(slice(2, count(1)));
            vec![format!(
                "latest {}",
                shown(found.and_then(|path| rel(case_dir, &path)))
            )]
        }
        "preferred" => {
            let profile = arg(1);
            let dirs = slice(3, count(2));
            let found = preferred_user_folder(&dirs, (profile != "-").then_some(profile.as_str()));
            vec![format!(
                "preferred {}",
                shown(found.and_then(|path| rel(case_dir, &path)))
            )]
        }
        "exe" => {
            let found = user_folder_for_exe(&abs(&arg(1)), Some(&abs("roaming")));
            vec![format!(
                "exe {} {}",
                arg(1),
                shown(found.and_then(|path| rel(case_dir, &path)))
            )]
        }
        "most" => {
            let found = most_recent_slot(&list_slots(&abs(&arg(1)))).map(|slot| slot.name.clone());
            vec![format!("most {} {}", arg(1), dash(found))]
        }
        "profileid" => vec![format!(
            "profileid {} {}",
            arg(1),
            dash(profile_id_of(&abs(&arg(1))))
        )],
        "label" => vec![format!(
            "label {} {}",
            arg(1),
            dash(installation_label(&abs(&arg(1))))
        )],
        "time" => {
            let found = read_save_time(&abs(&arg(1))).map(|time| time.to_string());
            vec![format!("time {} {}", arg(1), dash(found))]
        }
        "slots" => {
            let lines: Vec<String> = list_slots(&abs(&arg(1)))
                .into_iter()
                .map(|slot| {
                    format!(
                        "slot {} {} {} {}",
                        slot.name,
                        dash(rel(case_dir, &slot.progress)),
                        dash(rel(case_dir, &slot.caption)),
                        dash(slot.save_time.map(|time| time.to_string()))
                    )
                })
                .collect();
            if lines.is_empty() {
                return vec![format!("slot {} -", arg(1))];
            }
            lines
        }
        "profiles" => {
            let lines: Vec<String> = list_profiles(&abs(&arg(1)))
                .into_iter()
                .map(|profile| {
                    format!(
                        "profile {} {} {}",
                        profile.id,
                        dash(rel(case_dir, &profile.dir)),
                        dash(profile.name)
                    )
                })
                .collect();
            if lines.is_empty() {
                return vec![format!("profile {} -", arg(1))];
            }
            lines
        }
        "known" => paths(known_game_folders(roots))
            .into_iter()
            .map(|path| format!("known {path}"))
            .collect(),
        "programs" => {
            let profile = arg(1);
            let dirs = slice(3, count(2));
            latest_save_folders_by_program(&dirs, (profile != "-").then_some(profile.as_str()))
                .into_iter()
                .map(|choice| {
                    format!(
                        "programof {} {}",
                        dash(choice.program),
                        dash(rel(case_dir, Path::new(&choice.dir)))
                    )
                })
                .collect()
        }
        "program" => vec![format!("program {} {}", arg(1), program_name(&arg(1)))],
        "isgame" => vec![format!(
            "isgame {} {}",
            arg(1),
            if is_game_file(&arg(1)) { "yes" } else { "no" }
        )],
        "stable" => match read_save_stable(&abs(&arg(1)), 1, Duration::ZERO) {
            Ok(save) => vec![format!(
                "stable {} {} {} {} {}",
                arg(1),
                save.data.size,
                save.data.len(),
                save.data.bool64.len(),
                save.data.warnings.len()
            )],
            Err(_) => vec![format!("stable {} error", arg(1))],
        },
        other => panic!("unknown op {other}"),
    }
}

#[test]
fn saves_match_golden() {
    let manifest = fs::read_to_string(fixtures().join("manifest.txt")).expect("read manifest");
    let expected = fs::read_to_string(fixtures().join("answers.txt")).expect("read answers golden");
    let root = scratch("golden");
    let _ = fs::remove_dir_all(&root);
    let mut lines = Vec::new();
    for case in parse_manifest(&manifest) {
        let case_dir = root.join(&case.name);
        fs::create_dir_all(&case_dir).unwrap();
        materialize(&case_dir, &case.setup);
        let case_roots = roots(&case_dir);
        lines.push(format!("case {}", case.name));
        for query in &case.queries {
            lines.extend(run(&case_dir, &case_roots, query));
        }
    }
    let _ = fs::remove_dir_all(&root);
    let actual = lines.join("\n") + "\n";
    assert_eq!(
        actual,
        expected,
        "saves goldens diverged:\n{}",
        first_diff(&actual, &expected)
    );
}

#[test]
fn candidate_and_detect_use_injected_roots() {
    let root = scratch("scan");
    let _ = fs::remove_dir_all(&root);
    let case_roots = roots(&root);
    let build = |name: &str, folder: &str, mtime: u64| {
        let base = root.join("home").join("Games").join(name);
        fs::create_dir_all(base.join("user").join("save").join(folder).join("slot_00")).unwrap();
        fs::write(base.join("Longshot.exe"), [0]).unwrap();
        let progress = base
            .join("user")
            .join("save")
            .join(folder)
            .join("slot_00")
            .join("progress.sav");
        fs::write(&progress, [0]).unwrap();
        set_mtime(&progress, mtime);
        base
    };
    let older = build("Old", "5a3c9e1f0b7d24680000000000000001", 1_000_000);
    let newer = build("New", "7f2b1c4d9e8a63500000000000000002", 2_000_000);

    let found = candidate_game_folders(&case_roots);
    assert!(found.contains(&older), "candidates missed {older:?}");
    assert!(found.contains(&newer), "candidates missed {newer:?}");

    let picked =
        detect_in_folders(&[older.clone(), newer.clone()], &case_roots).expect("detect a folder");
    assert_eq!(
        picked,
        newer
            .join("user")
            .join("save")
            .join("7f2b1c4d9e8a63500000000000000002"),
        "detect must pick the most recent user folder"
    );

    let _ = fs::remove_dir_all(&root);
}
