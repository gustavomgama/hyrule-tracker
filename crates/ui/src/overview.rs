use iced::widget::{button, column, container, row, svg, text, text_input};
use iced::{Alignment, Border, Color, Element, Length, Theme};

use crate::theme::{font_bold, font_fallback};
use crate::tokens::*;

const ICON_HEART: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.7\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M12 20.5 4.3 13a4.8 4.8 0 0 1 6.8-6.8l.9.9.9-.9A4.8 4.8 0 1 1 19.7 13z\"/></svg>";
const ICON_SKULLTULA: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M12 7a4 4 0 0 1 4 4v4H8v-4a4 4 0 0 1 4-4Zm-4 6-4 3m4-6-5-1m13 4 4 3m-4-6 5-1M8 17l-3 4m11-4 3 4M12 3v4\"/></svg>";
const ICON_CHEST: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M3 10a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v9H3zm0 4h18M9 8V6a2 2 0 0 1 2-2h2a2 2 0 0 1 2 2v2m-4 4h2v3h-2z\"/></svg>";
const ICON_RUPEE: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"m12 2 7 10-7 10-7-10zM9 12h6\"/></svg>";
const ICON_CLOCK: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18Zm0-14v5l3 2\"/></svg>";

const PROGRESS_BG: Color = hex(0x102418);
const PROGRESS_LINE: Color = hex(0x265138);
const PROGRESS_TEXT: Color = hex(0xc0e4cf);
const TRACK: Color = hex(0x2d6143);
const PLACE_BG: Color = hex(0x201713);
const PLACE_TEXT: Color = hex(0xfff3e2);
const PLACE_SMALL: Color = hex(0xafe4c5);
const METRIC_LABEL: Color = hex(0xe5eee9);
const CHAPTER_LINE: Color = hex(0x29292b);

const BAR_WIDTH: f32 = 240.0;
const BAR_HEIGHT: f32 = 7.0;
const BIG_PERCENT: f32 = 64.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    OpenChecklist,
    OpenThreads,
    OpenTimeline,
    Scan,
    Browse,
    OpenFolder,
    PathChanged(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    pub percent: f32,
    pub done: u32,
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub area: String,
    pub saved: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metric {
    pub label: String,
    pub icon: MetricIcon,
    pub value: String,
    pub max: Option<u32>,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricIcon {
    Heart,
    Skulltula,
    Chest,
    Rupee,
    Clock,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    pub title: String,
    pub done: u32,
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    pub time: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Overview {
    pub progress: Option<Progress>,
    pub place: Option<Place>,
    pub metrics: Vec<Metric>,
    pub chapters: Vec<Chapter>,
    pub activity: Vec<Activity>,
    pub save_path: String,
    pub status: Option<String>,
}

impl Overview {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn percent_text(&self) -> Option<String> {
        self.progress
            .as_ref()
            .map(|progress| percent(progress.percent))
    }

    pub fn summary_text(&self) -> Option<String> {
        self.progress.as_ref().map(|progress| {
            format!(
                "{} of {} objectives completed",
                count(progress.done),
                count(progress.total)
            )
        })
    }

    pub fn view(&self, wide: bool) -> Element<'_, Message> {
        let mut body = column![].spacing(SPACE_LG);
        match &self.progress {
            Some(progress) => body = body.push(self.progress_panel(progress)),
            None => body = body.push(self.empty_state()),
        }
        if !self.metrics.is_empty() {
            body = body.push(self.metric_strip());
        }
        if !self.chapters.is_empty() || !self.activity.is_empty() {
            body = body.push(self.grid(wide));
        }
        body.into()
    }

    pub fn update(&mut self, message: Message) {
        if let Message::PathChanged(value) = message {
            self.save_path = value;
        }
    }

    fn empty_state(&self) -> Element<'_, Message> {
        let mut body = column![
            text("Find your save")
                .size(SUBHEAD_SIZE)
                .color(TEXT)
                .font(font_bold()),
            text("Search the usual folders, or paste the save folder path and open it.")
                .size(BODY_SIZE)
                .color(MUTED)
                .font(font_fallback()),
            row![
                text_input("C:\\save folder\\slot_01", &self.save_path)
                    .on_input(Message::PathChanged)
                    .padding(SPACE_XS)
                    .width(Length::Fill),
                button(text("Browse").size(BODY_SIZE).font(font_fallback()))
                    .padding([7.0, 12.0])
                    .on_press(Message::Browse)
                    .style(text_action_style),
                button(text("Open folder").size(BODY_SIZE).font(font_bold()))
                    .padding([7.0, 12.0])
                    .on_press(Message::OpenFolder)
                    .style(primary_style),
            ]
            .spacing(SPACE_SM)
            .align_y(Alignment::Center),
            row![
                button(text("Search saves").size(BODY_SIZE).font(font_bold()))
                    .padding([7.0, 12.0])
                    .on_press(Message::Scan)
                    .style(primary_style),
            ],
        ]
        .spacing(SPACE_SM);
        if let Some(status) = &self.status {
            body = body.push(
                text(status.clone())
                    .size(BODY_SIZE)
                    .color(GOLD)
                    .font(font_fallback()),
            );
        }
        container(body)
            .padding(SPACE_XL)
            .width(Length::Fill)
            .style(panel_style)
            .into()
    }

    fn progress_panel(&self, progress: &Progress) -> Element<'_, Message> {
        let copy = column![
            text("Adventure progress")
                .size(SUBHEAD_SIZE)
                .color(TEXT)
                .font(font_bold()),
            row![
                text(percent(progress.percent))
                    .size(BIG_PERCENT)
                    .color(TEXT)
                    .font(font_bold()),
                text("%").size(30.0).color(GOLD).font(font_bold()),
            ]
            .align_y(Alignment::End),
            bar(progress.percent),
            text(self.summary_text().unwrap_or_default())
                .size(BODY_SIZE)
                .color(PROGRESS_TEXT)
                .font(font_fallback()),
            primary("Open checklist", Message::OpenChecklist),
        ]
        .spacing(SPACE_SM);

        let mut panel = row![copy].spacing(SPACE_MD).align_y(Alignment::End);
        if let Some(place) = &self.place {
            panel = panel.push(place_box(place));
        }
        container(panel)
            .padding(25.0)
            .width(Length::Fill)
            .height(Length::Fixed(245.0))
            .style(progress_style)
            .into()
    }

    fn metric_strip(&self) -> Element<'_, Message> {
        let mut cells = row![];
        for (index, metric) in self.metrics.iter().enumerate() {
            if index > 0 {
                cells = cells.push(
                    container(text(""))
                        .width(Length::Fixed(1.0))
                        .height(Length::Fill)
                        .style(|_| container::Style {
                            background: Some(LINE.into()),
                            ..Default::default()
                        }),
                );
            }
            cells = cells.push(metric_cell(metric));
        }
        container(cells)
            .width(Length::Fill)
            .style(panel_style)
            .into()
    }

    fn grid(&self, wide: bool) -> Element<'_, Message> {
        let chapters = self.chapter_panel();
        let activity = self.activity_panel();
        if wide {
            row![chapters, activity]
                .spacing(SPACE_LG)
                .width(Length::Fill)
                .into()
        } else {
            column![chapters, activity]
                .spacing(SPACE_LG)
                .width(Length::Fill)
                .into()
        }
    }

    fn chapter_panel(&self) -> Element<'_, Message> {
        let mut list = column![].spacing(0.0);
        for chapter in &self.chapters {
            list = list.push(rule()).push(chapter_row(chapter));
        }
        panel(
            "Threads of Time+",
            "View adventure",
            Message::OpenThreads,
            list.into(),
        )
    }

    fn activity_panel(&self) -> Element<'_, Message> {
        let body: Element<'_, Message> = if self.activity.is_empty() {
            text("New milestones will appear here as you play.")
                .size(BODY_SIZE)
                .color(MUTED)
                .font(font_fallback())
                .into()
        } else {
            let mut list = column![].spacing(0.0);
            for entry in self.activity.iter().take(3) {
                list = list.push(activity_row(entry));
            }
            list.into()
        };
        panel("Recent activity", "Open log", Message::OpenTimeline, body)
    }
}

pub fn number(value: f32) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    let whole = rounded.trunc() as i64;
    let fraction = ((rounded - whole as f32) * 10.0).round() as i64;
    let mut digits = count_grouped(whole.unsigned_abs());
    if rounded < 0.0 {
        digits.insert(0, '-');
    }
    if fraction != 0 {
        digits.push('.');
        digits.push(char::from(b'0' + fraction.unsigned_abs() as u8));
    }
    digits
}

pub fn percent(value: f32) -> String {
    number(value.clamp(0.0, 100.0))
}

pub fn count(value: u32) -> String {
    count_grouped(u64::from(value))
}

pub fn play_time(seconds: Option<u32>) -> String {
    let Some(seconds) = seconds else {
        return "-".into();
    };
    let hours = seconds / 3600;
    let minutes = seconds % 3600 / 60;
    if hours > 0 {
        format!("{}h {:02}m", count(hours), minutes)
    } else {
        format!("{minutes}m")
    }
}

fn count_grouped(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn icon(kind: MetricIcon, size: f32, color: Color) -> Element<'static, Message> {
    let source = match kind {
        MetricIcon::Heart => ICON_HEART,
        MetricIcon::Skulltula => ICON_SKULLTULA,
        MetricIcon::Chest => ICON_CHEST,
        MetricIcon::Rupee => ICON_RUPEE,
        MetricIcon::Clock => ICON_CLOCK,
    };
    svg::Svg::new(svg::Handle::from_memory(source.as_bytes()))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_, _| svg::Style { color: Some(color) })
        .into()
}

fn bar(value: f32) -> Element<'static, Message> {
    let filled = BAR_WIDTH * value.clamp(0.0, 100.0) / 100.0;
    container(
        row![
            container(text(""))
                .width(Length::Fixed(filled))
                .height(Length::Fixed(BAR_HEIGHT))
                .style(|_| container::Style {
                    background: Some(ACCENT.into()),
                    border: Border {
                        radius: RADIUS_ROW.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            container(text(""))
                .width(Length::Fixed(BAR_WIDTH - filled))
                .height(Length::Fixed(BAR_HEIGHT)),
        ]
        .height(Length::Fixed(BAR_HEIGHT)),
    )
    .width(Length::Fixed(BAR_WIDTH))
    .height(Length::Fixed(BAR_HEIGHT))
    .style(|_| container::Style {
        background: Some(TRACK.into()),
        border: Border {
            radius: RADIUS_ROW.into(),
            ..Default::default()
        },
        ..Default::default()
    })
    .into()
}

fn primary(label: &'static str, message: Message) -> Element<'static, Message> {
    button(text(label).size(BODY_SIZE).font(font_bold()))
        .padding([7.0, 12.0])
        .on_press(message)
        .style(primary_style)
        .into()
}

fn text_action(label: &'static str, message: Message) -> Element<'static, Message> {
    button(text(label).size(CAPTION_SIZE).font(font_fallback()))
        .padding(0)
        .on_press(message)
        .style(text_action_style)
        .into()
}

fn place_box(place: &Place) -> Element<'static, Message> {
    container(
        column![
            text(place.area.clone())
                .size(CAPTION_SIZE)
                .color(PLACE_TEXT)
                .font(font_fallback()),
            text(place.saved.clone())
                .size(LABEL_SIZE)
                .color(PLACE_SMALL)
                .font(font_fallback()),
        ]
        .spacing(4.0),
    )
    .padding([8.0, 10.0])
    .width(Length::Fixed(240.0))
    .style(place_style)
    .into()
}

fn metric_cell(metric: &Metric) -> Element<'static, Message> {
    let mut value = row![text(metric.value.clone())
        .size(29.0)
        .color(TEXT)
        .font(font_bold())]
    .align_y(Alignment::End);
    if let Some(max) = metric.max {
        value = value.push(
            text(format!("/{}", count(max)))
                .size(14.0)
                .color(MUTED)
                .font(font_fallback()),
        );
    }
    container(
        column![
            row![
                icon(metric.icon, 18.0, NAV_ICON),
                text(metric.label.clone())
                    .size(CAPTION_SIZE)
                    .color(METRIC_LABEL)
                    .font(font_bold()),
            ]
            .spacing(7.0)
            .align_y(Alignment::Center),
            value,
            text(metric.detail.clone())
                .size(CAPTION_SIZE)
                .color(MUTED)
                .font(font_fallback()),
        ]
        .spacing(SPACE_XS),
    )
    .padding([15.0, 17.0])
    .width(Length::FillPortion(1))
    .into()
}

fn chapter_row(chapter: &Chapter) -> Element<'static, Message> {
    let done = chapter.total > 0 && chapter.done >= chapter.total;
    container(
        row![
            container(text(""))
                .width(Length::Fixed(8.0))
                .height(Length::Fixed(8.0))
                .style(move |_| container::Style {
                    background: Some(if done { ACCENT } else { NAV_DIVIDER }.into()),
                    border: Border {
                        radius: RADIUS_PILL.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            text(chapter.title.clone())
                .size(BODY_SIZE)
                .color(TEXT)
                .font(font_fallback()),
            container(text("")).width(Length::Fill),
            text(format!("{}/{}", chapter.done, chapter.total))
                .size(LABEL_SIZE)
                .color(MUTED)
                .font(font_fallback()),
        ]
        .spacing(10.0)
        .align_y(Alignment::Center),
    )
    .height(Length::Fixed(39.0))
    .width(Length::Fill)
    .into()
}

fn rule() -> Element<'static, Message> {
    container(text(""))
        .width(Length::Fill)
        .height(Length::Fixed(1.0))
        .style(|_| container::Style {
            background: Some(CHAPTER_LINE.into()),
            ..Default::default()
        })
        .into()
}

fn activity_row(entry: &Activity) -> Element<'static, Message> {
    container(
        row![
            text(entry.time.clone())
                .size(LABEL_SIZE)
                .color(GOLD)
                .font(font_fallback()),
            text(entry.text.clone())
                .size(BODY_SIZE)
                .color(TEXT)
                .font(font_fallback()),
        ]
        .spacing(10.0)
        .align_y(Alignment::Center),
    )
    .height(Length::Fixed(39.0))
    .width(Length::Fill)
    .into()
}

fn panel(
    title: &'static str,
    action_label: &'static str,
    message: Message,
    body: Element<'static, Message>,
) -> Element<'static, Message> {
    let heading = row![
        text(title).size(19.0).color(TEXT).font(font_bold()),
        container(text("")).width(Length::Fill),
        text_action(action_label, message),
    ]
    .align_y(Alignment::Center);
    container(column![heading, body].spacing(SPACE_SM))
        .padding(21.0)
        .width(Length::Fill)
        .style(panel_style)
        .into()
}

fn panel_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(PANEL.into()),
        border: Border {
            color: LINE,
            width: 1.0,
            radius: RADIUS.into(),
        },
        ..Default::default()
    }
}

fn progress_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(PROGRESS_BG.into()),
        border: Border {
            color: PROGRESS_LINE,
            width: 1.0,
            radius: RADIUS.into(),
        },
        ..Default::default()
    }
}

fn place_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(PLACE_BG.into()),
        border: Border {
            color: Color {
                a: 0.47,
                ..hex(0x9d7c5d)
            },
            width: 1.0,
            radius: RADIUS_ROW.into(),
        },
        ..Default::default()
    }
}

fn primary_style(_: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(if hovered { hex(0x7ad39f) } else { ACCENT }.into()),
        text_color: ON_ACCENT,
        border: Border {
            color: ACCENT,
            width: 1.0,
            radius: RADIUS_ROW.into(),
        },
        ..Default::default()
    }
}

fn text_action_style(_: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: None,
        text_color: if hovered { ACCENT } else { hex(0x93dbb1) },
        border: Border::default(),
        ..Default::default()
    }
}
