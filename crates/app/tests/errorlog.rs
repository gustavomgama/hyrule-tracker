mod common;

use std::fs;

use app::clock;
use app::errorlog::log_error;
use common::TempDir;

#[test]
fn formats_instants_as_utc_iso_8601() {
    assert_eq!(clock::iso8601(0), "1970-01-01T00:00:00.000Z");
    assert_eq!(
        clock::iso8601(1_700_000_000_123),
        "2023-11-14T22:13:20.123Z"
    );
    assert_eq!(clock::iso8601(951_782_400_000), "2000-02-29T00:00:00.000Z");
    assert_eq!(clock::iso8601(1_000), "1970-01-01T00:00:01.000Z");
}

#[test]
fn reads_the_month_and_year_of_an_instant() {
    assert_eq!(clock::year_month(0), (1970, 1));
    assert_eq!(clock::year_month(1_700_000_000_123), (2023, 11));
    assert_eq!(clock::year_month(951_782_400_000), (2000, 2));
    assert_eq!(clock::year_month(1_735_689_599_000), (2024, 12));
}

#[test]
fn appends_one_line_per_error() {
    let dir = TempDir::new("errorlog");
    log_error(dir.path(), "startup", "settings.json could not be read").expect("first");
    log_error(dir.path(), "live", "no process").expect("second");
    let text = fs::read_to_string(dir.path().join("error.log")).expect("read");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].starts_with("[20"));
    assert!(lines[0][1..25].ends_with('Z'), "{}", lines[0]);
    assert!(lines[0].contains("] startup: settings.json could not be read"));
    assert!(lines[1].contains("] live: no process"));
}
