use std::fs;
use std::path::PathBuf;

use htcore::easter_eggs::{lint_discoveries, Discovery};

fn path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/easter-eggs.json")
}

fn load() -> Vec<Discovery> {
    let body = fs::read_to_string(path()).expect("easter egg file");
    serde_json::from_str(&body).expect("easter egg shape")
}

fn only(errs: &[String]) -> &str {
    assert_eq!(errs.len(), 1, "expected one error, got {errs:?}");
    &errs[0]
}

#[test]
fn real_file_lints_clean() {
    let entries = load();
    assert_eq!(entries.len(), 45);
    assert_eq!(lint_discoveries(&entries), Vec::<String>::new());
}

#[test]
fn empty_list_is_reported() {
    assert_eq!(lint_discoveries(&[]), vec![String::from("no discoveries")]);
}

#[test]
fn duplicate_id_is_reported() {
    let mut entries = load();
    let copy = entries[0].clone();
    entries.push(copy);
    let errs = lint_discoveries(&entries);
    assert_eq!(
        only(&errs),
        format!("duplicate discovery id \"{}\"", entries[0].id)
    );
}

#[test]
fn bad_slug_is_reported() {
    let mut entries = load();
    let id = String::from("Not A Slug");
    entries[0].id = id.clone();
    assert_eq!(
        only(&lint_discoveries(&entries)),
        format!("discovery {id}: id is not a slug")
    );
}

#[test]
fn unknown_region_is_reported() {
    let mut entries = load();
    let id = entries[0].id.clone();
    entries[0].region = String::from("Nowhere");
    assert_eq!(
        only(&lint_discoveries(&entries)),
        format!("discovery {id}: unknown region \"Nowhere\"")
    );
}

#[test]
fn missing_sources_are_reported() {
    let mut entries = load();
    let id = entries[0].id.clone();
    entries[0].sources.clear();
    assert_eq!(
        only(&lint_discoveries(&entries)),
        format!("discovery {id}: no sources")
    );
}

#[test]
fn plain_http_source_is_reported() {
    let mut entries = load();
    let id = entries[0].id.clone();
    entries[0].sources = vec![String::from("http://example.com/page")];
    assert_eq!(
        only(&lint_discoveries(&entries)),
        format!("discovery {id}: source is not https: \"http://example.com/page\"")
    );
}

#[test]
fn blank_text_is_reported() {
    let mut entries = load();
    let id = entries[0].id.clone();
    entries[0].text.get_mut("en").expect("en text").title = String::from("   ");
    assert_eq!(
        only(&lint_discoveries(&entries)),
        format!("discovery {id}: en title is empty")
    );
}

#[test]
fn missing_locale_is_reported() {
    let mut entries = load();
    let id = entries[0].id.clone();
    entries[0].text.remove("es");
    let errs = lint_discoveries(&entries);
    assert_eq!(errs, vec![format!("discovery {id}: no es text")]);
}
