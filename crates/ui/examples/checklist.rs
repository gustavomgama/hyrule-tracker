use iced::widget::{container, scrollable};
use iced::{Color, Element, Length};
use ui::checklist::{columns, Card, Checklist, Message, Part, Tile};
use ui::theme::theme;
use ui::tokens::*;

fn main() -> iced::Result {
    iced::application(State::new, State::update, State::view)
        .title("Hyrule Tracker checklist")
        .theme(|_: &State| theme())
        .window_size((1120.0, 1000.0))
        .antialiasing(true)
        .run()
}

struct State {
    checklist: Checklist,
}

impl State {
    fn new() -> Self {
        Self {
            checklist: sample(),
        }
    }

    fn update(&mut self, message: Message) {
        self.checklist.update(message);
    }

    fn view(&self) -> Element<'_, Message> {
        container(scrollable(
            self.checklist.view(columns(1120.0 - 2.0 * SPACE_XL)),
        ))
        .padding(SPACE_XL)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

fn tile(id: &str, label: &str, glyph: &str, done: bool, color: Color) -> Tile {
    Tile {
        id: id.into(),
        label: label.into(),
        glyph: glyph.into(),
        color,
        done,
        manual: false,
    }
}

fn card(id: &str, title: &str, done: u32, total: u32, color: Color, tiles: Vec<Tile>) -> Card {
    Card {
        id: id.into(),
        title: title.into(),
        done,
        total,
        color,
        collapsed: false,
        tiles,
    }
}

fn sample() -> Checklist {
    let heart = hex(0xe5566f);
    let skull = hex(0xe8b931);
    let song = hex(0x5aa9ff);
    let item = hex(0x4fc39b);
    let quest = hex(0xd68a3a);
    let extra = hex(0x8f9bb3);
    Checklist {
        show_quest: true,
        show_extras: true,
        parts: vec![
            Part {
                title: "100% checklist".into(),
                cards: vec![
                    card(
                        "hearts",
                        "Hearts",
                        2,
                        4,
                        heart,
                        vec![
                            tile("hc1", "Gohma", "H", true, heart),
                            tile("hc2", "King Dodongo", "H", true, heart),
                            tile("hp1", "Piece", "H", false, heart),
                            tile("hp2", "Piece", "H", false, heart),
                        ],
                    ),
                    card(
                        "skulltulas",
                        "Gold Skulltulas",
                        12,
                        50,
                        skull,
                        (0..10)
                            .map(|index| {
                                tile(
                                    &format!("sk{index}"),
                                    "Skulltula",
                                    "S",
                                    index % 3 == 0,
                                    skull,
                                )
                            })
                            .collect(),
                    ),
                    card(
                        "songs",
                        "Songs",
                        3,
                        6,
                        song,
                        vec![
                            tile("s1", "Zelda's Lullaby", "S", true, song),
                            tile("s2", "Epona's Song", "S", true, song),
                            tile("s3", "Saria's Song", "S", true, song),
                            tile("s4", "Sun's Song", "S", false, song),
                            tile("s5", "Song of Time", "S", false, song),
                            tile("s6", "Song of Storms", "S", false, song),
                        ],
                    ),
                    card(
                        "items",
                        "Items",
                        4,
                        7,
                        item,
                        vec![
                            tile("i1", "Fairy Ocarina", "I", true, item),
                            tile("i2", "Boomerang", "I", true, item),
                            tile("i3", "Lens", "I", true, item),
                            tile("i4", "Hammer", "I", true, item),
                            tile("i5", "Bow", "I", false, item),
                        ],
                    ),
                    card(
                        "masks",
                        "Masks",
                        0,
                        3,
                        hex(0xe07ad8),
                        vec![
                            tile("m1", "Keaton", "M", false, hex(0xe07ad8)),
                            tile("m2", "Bunny", "M", false, hex(0xe07ad8)),
                            tile("m3", "Mask of Truth", "M", false, hex(0xe07ad8)),
                        ],
                    ),
                ],
            },
            Part {
                title: "Quest progress".into(),
                cards: vec![card(
                    "quests",
                    "Side quests",
                    1,
                    3,
                    quest,
                    vec![
                        tile("q1", "Anju and Kafei", "Q", true, quest),
                        tile("q2", "Biggoron's Sword", "Q", false, quest),
                        tile("q3", "Fishing", "Q", false, quest),
                    ],
                )],
            },
            Part {
                title: "Extras (not counted)".into(),
                cards: vec![card(
                    "extras",
                    "Extras",
                    0,
                    2,
                    extra,
                    vec![
                        tile("e1", "Bombchu Bowling", "E", false, extra),
                        tile("e2", "Horseback Archery", "E", false, extra),
                    ],
                )],
            },
        ],
        ..Checklist::empty()
    }
}
