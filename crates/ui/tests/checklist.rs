use std::time::Instant;

use ui::checklist::{columns, portions, Card, Checklist, Message, Part, Tile};
use ui::tokens::hex;

fn tile(id: &str, label: &str, done: bool) -> Tile {
    Tile {
        id: id.into(),
        label: label.into(),
        glyph: "?".into(),
        color: hex(0x4fc39b),
        done,
        manual: false,
    }
}

fn card(id: &str, title: &str, done: u32, total: u32, tiles: Vec<Tile>) -> Card {
    Card {
        id: id.into(),
        title: title.into(),
        done,
        total,
        color: hex(0x4fc39b),
        collapsed: false,
        tiles,
    }
}

fn sample() -> Checklist {
    Checklist {
        query: String::new(),
        hide_collected: false,
        show_quest: true,
        show_extras: true,
        parts: vec![
            Part {
                title: "100% checklist".into(),
                cards: vec![
                    card(
                        "hearts",
                        "Hearts",
                        1,
                        2,
                        vec![
                            tile("a", "Heart Container", true),
                            tile("b", "Piece of Heart", false),
                        ],
                    ),
                    card(
                        "songs",
                        "Songs",
                        0,
                        1,
                        vec![tile("c", "Song of Time", false)],
                    ),
                ],
            },
            Part {
                title: "Quest progress".into(),
                cards: vec![card(
                    "quests",
                    "Side quests",
                    0,
                    1,
                    vec![tile("d", "Anju and Kafei", false)],
                )],
            },
            Part {
                title: "Extras".into(),
                cards: vec![card(
                    "extras",
                    "Extras",
                    0,
                    1,
                    vec![tile("e", "Fishing", false)],
                )],
            },
        ],
    }
}

#[test]
fn columns_follow_the_card_width() {
    assert_eq!(columns(0.0), 1);
    assert_eq!(columns(320.0), 1);
    assert_eq!(columns(1004.0), 3);
    assert_eq!(columns(2000.0), 6);
}

#[test]
fn bar_portions_keep_a_sliver_on_both_sides() {
    assert_eq!(portions(0, 0), (0, 1));
    assert_eq!(portions(0, 10), (0, 1000));
    assert_eq!(portions(5, 10), (500, 500));
    assert_eq!(portions(10, 10), (1000, 0));
    assert_eq!(portions(1, 3), (333, 667));
    assert_eq!(portions(99, 10), (1000, 0));
}

#[test]
fn search_matches_titles_and_tile_labels() {
    let mut checklist = sample();
    checklist.update(Message::Query("hearts".into()));
    assert_eq!(checklist.visible().len(), 1);
    assert_eq!(checklist.visible()[0].2.len(), 1);

    checklist.update(Message::Query("song of time".into()));
    let visible = checklist.visible();
    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0].1.title, "100% checklist");
}

#[test]
fn a_query_with_no_hits_leaves_nothing_visible() {
    let mut checklist = sample();
    checklist.update(Message::Query("no such row".into()));
    assert!(checklist.visible().is_empty());
}

#[test]
fn parts_follow_the_toolbar_toggles() {
    let mut checklist = sample();
    assert_eq!(checklist.visible().len(), 3);
    checklist.update(Message::ShowQuest(false));
    assert_eq!(checklist.visible().len(), 2);
    checklist.update(Message::ShowExtras(false));
    assert_eq!(checklist.visible().len(), 1);
    checklist.update(Message::ShowQuest(true));
    assert_eq!(checklist.visible().len(), 2);
}

#[test]
fn hide_collected_drops_done_tiles() {
    let mut checklist = sample();
    checklist.update(Message::HideCollected(true));
    let visible = checklist.visible();
    let hearts = visible[0].2[0];
    assert_eq!(hearts.tiles.len(), 2);
    assert_eq!(checklist.tiles(hearts).len(), 1);
}

#[test]
fn collapse_all_and_expand_all_move_every_card() {
    let mut checklist = sample();
    checklist.update(Message::CollapseAll);
    assert!(checklist
        .parts
        .iter()
        .flat_map(|part| part.cards.iter())
        .all(|card| card.collapsed));
    checklist.update(Message::ExpandAll);
    assert!(checklist
        .parts
        .iter()
        .flat_map(|part| part.cards.iter())
        .all(|card| !card.collapsed));
}

#[test]
fn a_card_toggles_on_its_own_id() {
    let mut checklist = sample();
    checklist.update(Message::Toggle("songs".into()));
    let songs = &checklist.parts[0].cards[1];
    assert!(songs.collapsed);
    assert!(!checklist.parts[0].cards[0].collapsed);
}

#[test]
fn the_page_builds_and_stays_cheap_at_full_size() {
    let tiles: Vec<Tile> = (0..30)
        .map(|index| tile(&format!("t{index}"), "Heart Container", index % 3 == 0))
        .collect();
    let cards: Vec<Card> = (0..37)
        .map(|index| card(&format!("c{index}"), "Category", 10, 30, tiles.clone()))
        .collect();
    let checklist = Checklist {
        show_extras: true,
        parts: vec![Part {
            title: "100% checklist".into(),
            cards,
        }],
        ..Checklist::empty()
    };

    let started = Instant::now();
    let _view = checklist.view(3);
    let elapsed = started.elapsed();
    assert!(
        elapsed.as_millis() < 1000,
        "1110 tiles took {elapsed:?} to build"
    );
}

#[test]
fn the_view_builds_at_every_column_count() {
    let checklist = sample();
    for count in 1..=4 {
        let _view = checklist.view(count);
    }
}

#[test]
fn the_empty_page_draws_the_no_results_line() {
    let checklist = Checklist::empty();
    assert!(checklist.visible().is_empty());
    let _view = checklist.view(1);
}
