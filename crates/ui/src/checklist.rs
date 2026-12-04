use iced::widget::{button, checkbox, column, container, row, text, text_input};
use iced::{Alignment, Border, Color, Element, Length, Theme};

use crate::theme::{font_bold, font_fallback};
use crate::tokens::*;

const MIN_COLUMN: f32 = 320.0;
const COLUMN_GAP: f32 = 14.0;
const TILE: f32 = 62.0;
const TILE_GAP: f32 = 6.0;
const TILES_PER_ROW: usize = 4;
const CARD_BG: Color = hex(0x161618);
const CARD_LINE: Color = hex(0x2c2c2f);
const TILE_BG: Color = hex(0x0f1117);
const BAR_TRACK: Color = hex(0x2a2a2d);
const BAR_FILL: Color = hex(0x8bddac);
const PART_TITLE: Color = hex(0xababb1);
const DONE_TEXT: Color = hex(0x0d0f14);

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Toggle(String),
    CollapseAll,
    ExpandAll,
    HideCollected(bool),
    ShowQuest(bool),
    ShowExtras(bool),
    Query(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    pub id: String,
    pub label: String,
    pub glyph: String,
    pub color: Color,
    pub done: bool,
    pub manual: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub id: String,
    pub title: String,
    pub done: u32,
    pub total: u32,
    pub color: Color,
    pub collapsed: bool,
    pub tiles: Vec<Tile>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub title: String,
    pub cards: Vec<Card>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Checklist {
    pub query: String,
    pub hide_collected: bool,
    pub show_quest: bool,
    pub show_extras: bool,
    pub parts: Vec<Part>,
}

impl Checklist {
    pub fn empty() -> Self {
        Self {
            show_quest: true,
            show_extras: false,
            ..Self::default()
        }
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::Toggle(id) => {
                for card in self.parts.iter_mut().flat_map(|part| part.cards.iter_mut()) {
                    if card.id == id {
                        card.collapsed = !card.collapsed;
                    }
                }
            }
            Message::CollapseAll => {
                for card in self.parts.iter_mut().flat_map(|part| part.cards.iter_mut()) {
                    card.collapsed = true;
                }
            }
            Message::ExpandAll => {
                for card in self.parts.iter_mut().flat_map(|part| part.cards.iter_mut()) {
                    card.collapsed = false;
                }
            }
            Message::HideCollected(value) => self.hide_collected = value,
            Message::ShowQuest(value) => self.show_quest = value,
            Message::ShowExtras(value) => self.show_extras = value,
            Message::Query(value) => self.query = value,
        }
    }

    pub fn part_visible(&self, index: usize) -> bool {
        match index {
            1 => self.show_quest,
            2 => self.show_extras,
            _ => true,
        }
    }

    pub fn matches(&self, card: &Card) -> bool {
        let query = self.query.trim().to_lowercase();
        query.is_empty()
            || card.title.to_lowercase().contains(&query)
            || card
                .tiles
                .iter()
                .any(|tile| tile.label.to_lowercase().contains(&query))
    }

    pub fn tiles<'a>(&self, card: &'a Card) -> Vec<&'a Tile> {
        card.tiles
            .iter()
            .filter(|tile| !self.hide_collected || !tile.done)
            .filter(|tile| self.tile_matches(tile))
            .collect()
    }

    fn tile_matches(&self, tile: &Tile) -> bool {
        let query = self.query.trim().to_lowercase();
        query.is_empty() || tile.label.to_lowercase().contains(&query)
    }

    pub fn visible(&self) -> Vec<(usize, &Part, Vec<&Card>)> {
        self.parts
            .iter()
            .enumerate()
            .filter(|(index, _)| self.part_visible(*index))
            .filter_map(|(index, part)| {
                let cards: Vec<&Card> = part
                    .cards
                    .iter()
                    .filter(|card| self.matches(card))
                    .collect();
                if cards.is_empty() {
                    None
                } else {
                    Some((index, part, cards))
                }
            })
            .collect()
    }

    pub fn view(&self, columns: usize) -> Element<'_, Message> {
        let mut body = column![self.toolbar()].spacing(SPACE_MD);
        let visible = self.visible();
        if visible.is_empty() {
            body = body.push(
                text("No matching entries")
                    .size(BODY_SIZE)
                    .color(MUTED)
                    .font(font_fallback()),
            );
        }
        for (_, part, cards) in visible {
            body = body.push(part_title(&part.title));
            body = body.push(self.masonry(&cards, columns));
        }
        body.into()
    }

    fn toolbar(&self) -> Element<'_, Message> {
        row![
            text_input("Search the checklist", &self.query)
                .on_input(Message::Query)
                .padding(SPACE_XS)
                .width(Length::Fixed(215.0)),
            checkbox(self.hide_collected)
                .label("Hide collected")
                .on_toggle(Message::HideCollected),
            button(text("Collapse all").size(CAPTION_SIZE))
                .padding([4.0, 8.0])
                .on_press(Message::CollapseAll)
                .style(chip_style),
            button(text("Expand all").size(CAPTION_SIZE))
                .padding([4.0, 8.0])
                .on_press(Message::ExpandAll)
                .style(chip_style),
            checkbox(self.show_quest)
                .label("Quest progress")
                .on_toggle(Message::ShowQuest),
            checkbox(self.show_extras)
                .label("Extras")
                .on_toggle(Message::ShowExtras),
        ]
        .spacing(SPACE_MD)
        .align_y(Alignment::Center)
        .into()
    }

    fn masonry(&self, cards: &[&Card], columns: usize) -> Element<'_, Message> {
        let columns = columns.max(1);
        let mut buckets: Vec<Vec<Element<'_, Message>>> =
            (0..columns).map(|_| Vec::new()).collect();
        for (index, card) in cards.iter().enumerate() {
            buckets[index % columns].push(self.card(card));
        }
        let mut grid = row![]
            .spacing(COLUMN_GAP)
            .width(Length::Fill)
            .align_y(Alignment::Start);
        for bucket in buckets {
            let mut stack = column![].spacing(COLUMN_GAP).width(Length::Fill);
            for card in bucket {
                stack = stack.push(card);
            }
            grid = grid.push(stack);
        }
        grid.into()
    }

    fn card(&self, card: &Card) -> Element<'_, Message> {
        let chevron = if card.collapsed { ">" } else { "v" };
        let complete = card.total > 0 && card.done == card.total;
        let head = button(
            row![
                text(chevron).size(12.0).color(MUTED).font(font_fallback()),
                text(card.title.clone())
                    .size(17.0)
                    .color(TEXT)
                    .font(font_bold()),
                container(text("")).width(Length::Fill),
                text(format!("{}/{}", card.done, card.total))
                    .size(20.0)
                    .color(if complete { card.color } else { TEXT })
                    .font(font_bold()),
            ]
            .spacing(SPACE_XS)
            .align_y(Alignment::Center),
        )
        .padding(0)
        .width(Length::Fill)
        .on_press(Message::Toggle(card.id.clone()))
        .style(head_style);

        let mut body = column![head, bar(card.done, card.total)].spacing(SPACE_XS);
        if !card.collapsed {
            let tiles = self.tiles(card);
            if tiles.is_empty() && self.hide_collected {
                body = body.push(
                    text("All collected")
                        .size(CAPTION_SIZE)
                        .color(MUTED)
                        .font(font_fallback()),
                );
            }
            for chunk in tiles.chunks(TILES_PER_ROW) {
                let mut line = row![].spacing(TILE_GAP);
                for tile in chunk {
                    line = line.push(tile_view(tile));
                }
                body = body.push(line);
            }
        }

        let style = card_style(card);
        container(body)
            .padding([12.0, 14.0])
            .width(Length::Fill)
            .style(move |_| style)
            .into()
    }
}

pub fn columns(width: f32) -> usize {
    (((width + COLUMN_GAP) / (MIN_COLUMN + COLUMN_GAP)).floor() as usize).max(1)
}

pub fn portions(done: u32, total: u32) -> (u16, u16) {
    if total == 0 {
        return (0, 1);
    }
    let done = done.min(total);
    let filled =
        ((u64::from(done) * 1000 / u64::from(total)) as u16).max(if done > 0 { 1 } else { 0 });
    (
        filled,
        1000_u16
            .saturating_sub(filled)
            .max(if done < total { 1 } else { 0 }),
    )
}

fn part_title(title: &str) -> Element<'static, Message> {
    container(
        text(title.to_uppercase())
            .size(14.0)
            .color(PART_TITLE)
            .font(font_bold()),
    )
    .padding([SPACE_MD, 0.0])
    .into()
}

fn bar(done: u32, total: u32) -> Element<'static, Message> {
    let (filled, rest) = portions(done, total);
    let mut track = row![].height(Length::Fixed(3.0));
    if filled > 0 {
        track = track.push(
            container(text(""))
                .width(Length::FillPortion(filled))
                .height(Length::Fixed(3.0))
                .style(|_| container::Style {
                    background: Some(BAR_FILL.into()),
                    ..Default::default()
                }),
        );
    }
    if rest > 0 {
        track = track.push(
            container(text(""))
                .width(Length::FillPortion(rest))
                .height(Length::Fixed(3.0)),
        );
    }
    container(track)
        .width(Length::Fill)
        .height(Length::Fixed(3.0))
        .style(|_| container::Style {
            background: Some(BAR_TRACK.into()),
            border: Border {
                radius: RADIUS_PILL.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
}

fn tile_view(tile: &Tile) -> Element<'static, Message> {
    let background = if tile.done { tile.color } else { TILE_BG };
    let border = if tile.done {
        tile.color
    } else {
        Color {
            a: 0.45,
            ..tile.color
        }
    };
    let foreground = if tile.done { DONE_TEXT } else { MUTED };
    let width = if tile.manual { 2.0 } else { 1.0 };
    button(
        column![
            container(
                text(tile.glyph.clone())
                    .size(20.0)
                    .color(foreground)
                    .font(font_bold())
            )
            .width(Length::Fill)
            .align_x(Alignment::Center),
            container(
                text(tile.label.clone())
                    .size(9.5)
                    .color(foreground)
                    .font(font_fallback())
            )
            .width(Length::Fill)
            .align_x(Alignment::Center),
        ]
        .spacing(2.0)
        .align_x(Alignment::Center),
    )
    .padding([4.0, 2.0])
    .width(Length::Fixed(TILE))
    .height(Length::Fixed(TILE))
    .on_press(Message::Toggle(tile.id.clone()))
    .style(move |_, status| tile_style(background, border, width, status))
    .into()
}

fn card_style(card: &Card) -> container::Style {
    let complete = card.total > 0 && card.done == card.total;
    container::Style {
        background: Some(CARD_BG.into()),
        border: Border {
            color: if complete { card.color } else { CARD_LINE },
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

fn head_style(_: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(if hovered { RAISED } else { Color::TRANSPARENT }.into()),
        text_color: TEXT,
        border: Border::default(),
        ..Default::default()
    }
}

fn chip_style(_: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(if hovered { RAISED } else { ACTION_BG }.into()),
        text_color: TEXT,
        border: Border {
            color: ACTION_LINE,
            width: 1.0,
            radius: RADIUS_ROW.into(),
        },
        ..Default::default()
    }
}

fn tile_style(
    background: Color,
    border: Color,
    width: f32,
    status: button::Status,
) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(
            if hovered {
                blend(background)
            } else {
                background
            }
            .into(),
        ),
        text_color: TEXT,
        border: Border {
            color: border,
            width,
            radius: RADIUS_ROW.into(),
        },
        ..Default::default()
    }
}

fn blend(color: Color) -> Color {
    Color {
        r: (color.r * 1.15).min(1.0),
        g: (color.g * 1.15).min(1.0),
        b: (color.b * 1.15).min(1.0),
        a: color.a,
    }
}
