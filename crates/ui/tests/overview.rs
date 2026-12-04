use ui::overview::{count, number, percent, play_time, Message, Overview, Progress};

#[test]
fn number_keeps_one_fraction_digit_and_groups_thousands() {
    assert_eq!(number(62.4), "62.4");
    assert_eq!(number(20.0), "20");
    assert_eq!(number(1234.5), "1,234.5");
    assert_eq!(number(0.0), "0");
    assert_eq!(number(-3.5), "-3.5");
}

#[test]
fn percent_clamps_to_the_bar_range() {
    assert_eq!(percent(62.4), "62.4");
    assert_eq!(percent(100.0), "100");
    assert_eq!(percent(0.0), "0");
    assert_eq!(percent(120.0), "100");
    assert_eq!(percent(-5.0), "0");
}

#[test]
fn count_groups_thousands() {
    assert_eq!(count(0), "0");
    assert_eq!(count(999), "999");
    assert_eq!(count(1234), "1,234");
    assert_eq!(count(1234567), "1,234,567");
}

#[test]
fn play_time_matches_the_shipped_format() {
    assert_eq!(play_time(Some(28200)), "7h 50m");
    assert_eq!(play_time(Some(726)), "12m");
    assert_eq!(play_time(Some(0)), "0m");
    assert_eq!(play_time(None), "-");
}

#[test]
fn empty_overview_has_no_progress_text() {
    let overview = Overview::empty();
    assert_eq!(overview.percent_text(), None);
    assert_eq!(overview.summary_text(), None);
}

#[test]
fn summary_reads_done_of_total() {
    let overview = Overview {
        progress: Some(Progress {
            percent: 62.4,
            done: 56,
            total: 1234,
        }),
        ..Overview::empty()
    };
    assert_eq!(overview.percent_text().unwrap(), "62.4");
    assert_eq!(
        overview.summary_text().unwrap(),
        "56 of 1,234 objectives completed"
    );
}

#[test]
fn view_builds_for_both_layouts() {
    let overview = Overview::empty();
    let _wide = overview.view(true);
    let _narrow = overview.view(false);
}

#[test]
fn the_empty_state_keeps_the_typed_path_and_the_status() {
    let mut overview = Overview::empty();
    overview.update(Message::PathChanged("C:\\saves\\slot_01".into()));
    assert_eq!(overview.save_path, "C:\\saves\\slot_01");
    let typed = overview.view(false);
    assert!(!overview.save_path.is_empty());
    drop(typed);
    overview.status = Some("No saves were found in that folder.".into());
    let _with_status = overview.view(true);
}
