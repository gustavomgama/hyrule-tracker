use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_embedded_dataset_matches_the_files() {
    let embedded = app::Dataset::embedded().expect("embedded dataset");
    let files = app::Dataset::load(&root()).expect("file dataset");
    assert_eq!(embedded.checklist, files.checklist);
    assert_eq!(embedded.mapping, files.mapping);
    assert_eq!(embedded.logic, files.logic);
}
