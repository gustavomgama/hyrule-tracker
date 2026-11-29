use iced::widget::{column, container, row, scrollable, text};
use iced::{Alignment, Color, Element, Length, Theme};
use ui::theme::{font, font_bold, font_fallback, theme};
use ui::tokens::*;

const SWATCHES: [(&str, Color); 30] = [
    ("background", BACKGROUND),
    ("glow", GLOW),
    ("panel", PANEL),
    ("raised", RAISED),
    ("line", LINE),
    ("text", TEXT),
    ("muted", MUTED),
    ("accent", ACCENT),
    ("gold", GOLD),
    ("green", GREEN),
    ("danger", DANGER),
    ("on accent", ON_ACCENT),
    ("input bg", INPUT_BG),
    ("input line", INPUT_LINE),
    ("action bg", ACTION_BG),
    ("action line", ACTION_LINE),
    ("sidebar bg", SIDEBAR_BG),
    ("sidebar line", SIDEBAR_LINE),
    ("nav text", NAV_TEXT),
    ("nav icon", NAV_ICON),
    ("nav active bg", NAV_ACTIVE_BG),
    ("nav active line", NAV_ACTIVE_LINE),
    ("nav hover", NAV_HOVER),
    ("nav divider", NAV_DIVIDER),
    ("source line", SOURCE_LINE),
    ("brand bg", BRAND_BG),
    ("brand line", BRAND_LINE),
    ("counter bg", COUNTER_BG),
    ("counter line", COUNTER_LINE),
    ("counter active", COUNTER_ACTIVE),
];

const TYPE_SCALE: [(&str, f32); 8] = [
    ("label", LABEL_SIZE),
    ("caption", CAPTION_SIZE),
    ("body", BODY_SIZE),
    ("lead", LEAD_SIZE),
    ("subhead", SUBHEAD_SIZE),
    ("heading", HEADING_SIZE),
    ("title", TITLE_SIZE),
    ("score", SCORE_SIZE),
];

const SPACES: [(&str, f32); 5] = [
    ("xs", SPACE_XS),
    ("sm", SPACE_SM),
    ("md", SPACE_MD),
    ("lg", SPACE_LG),
    ("xl", SPACE_XL),
];

const MOTIONS: [(&str, u64); 7] = [
    ("fast", MOTION_FAST),
    ("slide", MOTION_SLIDE),
    ("base", MOTION_BASE),
    ("page enter", MOTION_PAGE),
    ("heading", MOTION_HEADING),
    ("player pin", MOTION_PLAYER),
    ("pulse", MOTION_PULSE),
];

fn main() -> iced::Result {
    iced::application(State::new, State::update, State::view)
        .title("Hyrule Tracker tokens")
        .theme(|_: &State| theme())
        .window_size((1120.0, 900.0))
        .antialiasing(true)
        .run()
}

struct State;

impl State {
    fn new() -> Self {
        State
    }

    fn update(&mut self, _message: ()) {}

    fn view(&self) -> Element<'_, ()> {
        container(
            scrollable(
                column![
                    heading(),
                    section("Colours", colour_grid()),
                    section("Type scale", type_scale()),
                    section("Spacing", spacing_bars()),
                    section("Motion", motion_bars()),
                    section("Focus", focus_sample()),
                ]
                .spacing(SPACE_LG)
                .padding(PAGE_PADDING),
            )
            .height(Length::Fill),
        )
        .style(page_style)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

fn heading() -> Element<'static, ()> {
    column![
        text("Hyrule Tracker tokens")
            .size(TITLE_SIZE)
            .color(TEXT)
            .font(font_bold()),
        text("Palette, type scale, spacing and motion as the iced theme reads them")
            .size(BODY_SIZE)
            .color(MUTED)
            .font(font_fallback()),
    ]
    .spacing(SPACE_XS)
    .into()
}

fn colour_grid() -> Element<'static, ()> {
    let rows = SWATCHES.chunks(6).map(|chunk| {
        row(chunk.iter().map(|(name, colour)| swatch(name, *colour)))
            .spacing(SPACE_MD)
            .width(Length::Fill)
            .into()
    });
    column(rows).spacing(SPACE_MD).into()
}

fn swatch(name: &'static str, colour: Color) -> Element<'static, ()> {
    column![
        container("")
            .height(Length::Fixed(56.0))
            .width(Length::Fill)
            .style(move |_: &Theme| container::Style {
                background: Some(colour.into()),
                border: iced::Border {
                    color: LINE,
                    width: 1.0,
                    radius: RADIUS_ROW.into(),
                },
                ..Default::default()
            }),
        text(name).size(CAPTION_SIZE).color(TEXT).font(font()),
        text(hex_label(colour))
            .size(LABEL_SIZE)
            .color(MUTED)
            .font(font_fallback()),
    ]
    .spacing(3)
    .width(Length::Fill)
    .into()
}

fn type_scale() -> Element<'static, ()> {
    let rows = TYPE_SCALE.iter().map(|(name, size)| {
        row![
            text(*name)
                .size(LABEL_SIZE)
                .color(MUTED)
                .font(font_fallback())
                .width(Length::Fixed(90.0)),
            text("Hyrule Tracker Aa 0123")
                .size(*size)
                .color(TEXT)
                .font(font())
                .width(Length::Fill),
            text(format!("{size} px"))
                .size(LABEL_SIZE)
                .color(MUTED)
                .font(font_fallback()),
        ]
        .spacing(SPACE_MD)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
    });
    column(rows).spacing(SPACE_SM).into()
}

fn spacing_bars() -> Element<'static, ()> {
    let rows = SPACES.iter().map(|(name, value)| {
        row![
            text(*name)
                .size(LABEL_SIZE)
                .color(MUTED)
                .font(font_fallback())
                .width(Length::Fixed(90.0)),
            container("")
                .height(Length::Fixed(12.0))
                .width(Length::Fixed(value * 4.0))
                .style(accent_bar_style),
            text(format!("{value} px"))
                .size(LABEL_SIZE)
                .color(MUTED)
                .font(font_fallback()),
        ]
        .spacing(SPACE_MD)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
    });
    column(rows).spacing(SPACE_SM).into()
}

fn motion_bars() -> Element<'static, ()> {
    let rows = MOTIONS.iter().map(|(name, millis)| {
        row![
            text(*name)
                .size(LABEL_SIZE)
                .color(MUTED)
                .font(font_fallback())
                .width(Length::Fixed(90.0)),
            container("")
                .height(Length::Fixed(12.0))
                .width(Length::Fixed(*millis as f32 / MOTION_PULSE as f32 * 560.0))
                .style(gold_bar_style),
            text(format!("{millis} ms"))
                .size(LABEL_SIZE)
                .color(MUTED)
                .font(font_fallback()),
        ]
        .spacing(SPACE_MD)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
    });
    column![
        column(rows).spacing(SPACE_SM),
        text(format!(
            "page enter rises {PAGE_RISE} px on {PAGE_EASE:?}, the pulse repeats {PULSE_REPEATS} times"
        ))
        .size(LABEL_SIZE)
        .color(MUTED)
        .font(font_fallback()),
    ]
    .spacing(SPACE_SM)
    .into()
}

fn focus_sample() -> Element<'static, ()> {
    column![
        container(text("Focused row").size(BODY_SIZE).color(TEXT).font(font()))
            .padding(SPACE_SM)
            .width(Length::Fixed(320.0))
            .style(focus_style),
        text(format!(
            "{FOCUS_WIDTH} px accent ring at {FOCUS_OFFSET} px offset"
        ))
        .size(LABEL_SIZE)
        .color(MUTED)
        .font(font_fallback()),
    ]
    .spacing(SPACE_SM)
    .into()
}

fn section(title: &'static str, body: Element<'static, ()>) -> Element<'static, ()> {
    container(
        column![
            text(title).size(LABEL_SIZE).color(GOLD).font(font_bold()),
            body,
        ]
        .spacing(SPACE_MD),
    )
    .padding(21)
    .width(Length::Fill)
    .style(card_style)
    .into()
}

fn hex_label(colour: Color) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        byte(colour.r),
        byte(colour.g),
        byte(colour.b)
    )
}

fn byte(value: f32) -> u8 {
    (value * 255.0).round() as u8
}

fn page_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(BACKGROUND.into()),
        ..Default::default()
    }
}

fn card_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(PANEL.into()),
        border: iced::Border {
            color: LINE,
            width: 1.0,
            radius: RADIUS.into(),
        },
        ..Default::default()
    }
}

fn focus_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(ACTION_BG.into()),
        border: iced::Border {
            color: ACCENT,
            width: FOCUS_WIDTH,
            radius: RADIUS_ROW.into(),
        },
        ..Default::default()
    }
}

fn accent_bar_style(_: &Theme) -> container::Style {
    bar_style(ACCENT)
}

fn gold_bar_style(_: &Theme) -> container::Style {
    bar_style(GOLD)
}

fn bar_style(colour: Color) -> container::Style {
    container::Style {
        background: Some(colour.into()),
        border: iced::Border {
            color: colour,
            width: 0.0,
            radius: RADIUS_PILL.into(),
        },
        ..Default::default()
    }
}
