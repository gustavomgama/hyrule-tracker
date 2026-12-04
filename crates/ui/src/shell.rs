use iced::widget::{button, column, container, row, scrollable, svg, text};
use iced::{Alignment, Border, Color, Element, Length, Theme};

use crate::checklist::{self, Checklist};
use crate::overview::{self, Overview};
use crate::theme::{font, font_bold, font_fallback};
use crate::tokens::*;

const ICON_OVERVIEW: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.55\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"m3 11 9-8 9 8M5 10v10h5v-6h4v6h5V10\"/></svg>";
const ICON_TODO: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.55\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M9 18h6m-5 3h4M12 3a6 6 0 0 0-3.5 10.9c.6.5 1 1.2 1 2.1h5c0-.9.4-1.6 1-2.1A6 6 0 0 0 12 3Z\"/></svg>";
const ICON_WALKTHROUGH: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.55\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M4 4.5A1.5 1.5 0 0 1 5.5 3H19v15H5.5A1.5 1.5 0 0 0 4 19.5zm0 15A1.5 1.5 0 0 0 5.5 21H19v-3M8 7h7m-7 4h5\"/></svg>";
const ICON_MAP: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.55\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"m3 6 6-3 6 3 6-3v15l-6 3-6-3-6 3zM9 3v15m6-12v15\"/></svg>";
const ICON_CHECKLIST: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.55\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M9 5h12M9 12h12M9 19h12M3 5l1 1 2-2m-3 8 1 1 2-2m-3 8 1 1 2-2\"/></svg>";
const ICON_THREADS: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.55\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M4 4h16v16H4zM8 8h8m-8 4h8m-8 4h5\"/></svg>";
const ICON_MINIGAMES: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.55\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Zm0 4a5 5 0 1 0 0 10 5 5 0 0 0 0-10Zm0 5h.01\"/></svg>";
const ICON_HALL: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.55\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M12 2 4 6v5c0 5 4 8 8 11 4-3 8-6 8-11V6zM9 12l2 2 4-4\"/></svg>";
const ICON_SECRETS: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.55\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"m21 21-5-5M19 10.5a8.5 8.5 0 1 1-17 0 8.5 8.5 0 0 1 17 0ZM10.5 7v7M7 10.5h7\"/></svg>";
const ICON_TIMELINE: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.55\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M12 8v5l3 2M3 12a9 9 0 1 0 2.6-6.4L3 8m0-4v4h4\"/></svg>";
const ICON_MEDALS: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.55\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M8 3h8v6l-4 4-4-4zM12 13a4 4 0 1 0 0 8 4 4 0 0 0 0-8Z\"/></svg>";
const ICON_QUIZ: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.55\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M9 8a3 3 0 1 1 4.5 2.6c-1.5.8-1.5 1.5-1.5 3.4m0 4h.01M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20Z\"/></svg>";
const ICON_SECOND: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.55\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M2 4h13v10H2zM6 18h5m-2.5-4v4M17 8h5v13h-5zm2 10h1\"/></svg>";
const ICON_SETTINGS: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.55\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M3 6h7m4 0h7M3 12h12m4 0h2M3 18h2m4 0h12M10 4h4v4h-4zm5 6h4v4h-4zM5 16h4v4H5z\"/></svg>";
const ICON_MORE: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"1.55\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M4 4h6v6H4zm10 0h6v6h-6zM4 14h6v6H4zm10 0h6v6h-6z\"/></svg>";

pub const BREAKPOINT: f32 = 640.0;
pub const NAV_ICON_SIZE: f32 = 17.0;
pub const TAB_ICON_SIZE: f32 = 21.0;
pub const NAV_GAP: f32 = 2.0;
pub const BRAND_SIZE: f32 = 17.0;
pub const MORE_LABEL: &str = "More";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    Overview,
    Todo,
    Walkthrough,
    Map,
    Checklist,
    Threads,
    Minigames,
    Hall,
    Secrets,
    Timeline,
    Medals,
    Quiz,
    Second,
    Settings,
}

pub const GROUPS: [&[Page]; 3] = [
    &[
        Page::Overview,
        Page::Todo,
        Page::Walkthrough,
        Page::Map,
        Page::Checklist,
        Page::Threads,
        Page::Minigames,
        Page::Hall,
        Page::Secrets,
    ],
    &[Page::Timeline, Page::Medals, Page::Quiz],
    &[Page::Second, Page::Settings],
];

pub const TABS: [Page; 4] = [Page::Overview, Page::Todo, Page::Map, Page::Checklist];

impl Page {
    pub const ALL: [Page; 14] = [
        Page::Overview,
        Page::Todo,
        Page::Walkthrough,
        Page::Map,
        Page::Checklist,
        Page::Threads,
        Page::Minigames,
        Page::Hall,
        Page::Secrets,
        Page::Timeline,
        Page::Medals,
        Page::Quiz,
        Page::Second,
        Page::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Page::Overview => "Overview",
            Page::Todo => "What to do?",
            Page::Walkthrough => "Walkthrough",
            Page::Map => "Hyrule map",
            Page::Checklist => "100% checklist",
            Page::Threads => "Threads of Time+",
            Page::Minigames => "Minigames",
            Page::Hall => "Hall of Fallen Foes",
            Page::Secrets => "Easter Eggs and Secrets",
            Page::Timeline => "Today's record",
            Page::Medals => "My play data",
            Page::Quiz => "Daily quiz",
            Page::Second => "Second screen",
            Page::Settings => "Settings",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Page::Overview => "See your save progress and pick up where you left off.",
            Page::Todo => "What you can do right now with the items you have.",
            Page::Walkthrough => "Follow the story from start to finish, chapter by chapter.",
            Page::Map => "Explore Hyrule's regions and find collectibles.",
            Page::Checklist => "Track the objectives you still need for 100% completion.",
            Page::Threads => "Track the story chapters and side quests.",
            Page::Hall => "Check your enemy statues, rematches and trials.",
            Page::Minigames => {
                "See which minigames you've won, along with your prizes and records."
            }
            Page::Timeline => "See the progress the tracker recorded each day.",
            Page::Medals => "See your totals and the milestones you've reached.",
            Page::Secrets => "Find hidden interactions, references and dialogue in the remake.",
            Page::Quiz => "Test your knowledge of Hyrule in the daily quiz.",
            Page::Second => "Follow your journey on your phone or tablet while you play on the TV.",
            Page::Settings => "Set your language, save source and overlay preferences.",
        }
    }

    pub fn tab_label(self) -> &'static str {
        match self {
            Page::Overview => "Home",
            Page::Map => "Map",
            _ => self.label(),
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Page::Overview => ICON_OVERVIEW,
            Page::Todo => ICON_TODO,
            Page::Walkthrough => ICON_WALKTHROUGH,
            Page::Map => ICON_MAP,
            Page::Checklist => ICON_CHECKLIST,
            Page::Threads => ICON_THREADS,
            Page::Minigames => ICON_MINIGAMES,
            Page::Hall => ICON_HALL,
            Page::Secrets => ICON_SECRETS,
            Page::Timeline => ICON_TIMELINE,
            Page::Medals => ICON_MEDALS,
            Page::Quiz => ICON_QUIZ,
            Page::Second => ICON_SECOND,
            Page::Settings => ICON_SETTINGS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Wide,
    Narrow,
}

impl Layout {
    pub fn of(width: f32) -> Self {
        if width <= BREAKPOINT {
            Self::Narrow
        } else {
            Self::Wide
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Page(Page),
    More,
}

impl Target {
    pub fn order(layout: Layout, more_open: bool) -> Vec<Target> {
        match layout {
            Layout::Wide => Page::ALL.iter().copied().map(Target::Page).collect(),
            Layout::Narrow => {
                let mut order: Vec<Target> = TABS.iter().copied().map(Target::Page).collect();
                order.push(Target::More);
                if more_open {
                    order.extend(
                        Page::ALL
                            .iter()
                            .copied()
                            .filter(|page| !TABS.contains(page))
                            .map(Target::Page),
                    );
                }
                order
            }
        }
    }

    pub fn next(self, layout: Layout, more_open: bool, backwards: bool) -> Target {
        let order = Self::order(layout, more_open);
        let index = order.iter().position(|target| *target == self).unwrap_or(0);
        let len = order.len();
        let next = if backwards {
            (index + len - 1) % len
        } else {
            (index + 1) % len
        };
        order[next]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Page(Page),
    More,
    FocusNext,
    FocusPrevious,
    Activate,
    Resized(f32),
    Overview(overview::Message),
    Checklist(checklist::Message),
}

pub struct Shell {
    page: Page,
    focus: Target,
    layout: Layout,
    width: f32,
    more_open: bool,
    overview: Overview,
    checklist: Checklist,
}

impl Shell {
    pub fn new(width: f32, overview: Overview, checklist: Checklist) -> Self {
        Self {
            page: Page::Overview,
            focus: Target::Page(Page::Overview),
            layout: Layout::of(width),
            width,
            more_open: false,
            overview,
            checklist,
        }
    }

    pub fn set_checklist(&mut self, checklist: Checklist) {
        self.checklist = checklist;
    }

    pub fn checklist(&self) -> &Checklist {
        &self.checklist
    }

    pub fn set_overview(&mut self, overview: Overview) {
        self.overview = overview;
    }

    pub fn overview(&self) -> &Overview {
        &self.overview
    }

    pub fn page(&self) -> Page {
        self.page
    }

    pub fn layout(&self) -> Layout {
        self.layout
    }

    pub fn focus(&self) -> Target {
        self.focus
    }

    pub fn more_open(&self) -> bool {
        self.more_open
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::Page(page) => {
                self.page = page;
                self.more_open = false;
            }
            Message::More => self.more_open = !self.more_open,
            Message::FocusNext => self.focus = self.focus.next(self.layout, self.more_open, false),
            Message::FocusPrevious => {
                self.focus = self.focus.next(self.layout, self.more_open, true);
            }
            Message::Activate => match self.focus {
                Target::Page(page) => {
                    self.page = page;
                    self.more_open = false;
                }
                Target::More => self.more_open = !self.more_open,
            },
            Message::Resized(width) => self.resize(width),
            Message::Overview(message) => {
                let page = match &message {
                    overview::Message::OpenChecklist => Some(Page::Checklist),
                    overview::Message::OpenThreads => Some(Page::Threads),
                    overview::Message::OpenTimeline => Some(Page::Timeline),
                    _ => None,
                };
                if let Some(page) = page {
                    self.page = page;
                    self.more_open = false;
                }
                self.overview.update(message);
            }
            Message::Checklist(message) => self.checklist.update(message),
        }
    }

    fn resize(&mut self, width: f32) {
        self.width = width;
        let layout = Layout::of(width);
        if layout == self.layout {
            return;
        }
        self.layout = layout;
        if layout == Layout::Wide {
            self.more_open = false;
        } else if !TABS.contains(&self.page) {
            self.more_open = true;
        }
        if !Target::order(layout, self.more_open).contains(&self.focus) {
            self.focus = Target::Page(self.page);
        }
        if !Target::order(layout, self.more_open).contains(&self.focus) {
            self.focus = Target::order(layout, self.more_open)[0];
        }
    }

    fn content_width(&self) -> f32 {
        let sidebar = if self.layout == Layout::Wide {
            SIDEBAR_WIDTH
        } else {
            0.0
        };
        self.width - sidebar - 2.0 * PAGE_PADDING
    }

    pub fn view(&self) -> Element<'_, Message> {
        let mut page = column![self.header()].spacing(SPACE_LG);
        if self.page == Page::Overview {
            page = page.push(
                self.overview
                    .view(self.layout == Layout::Wide)
                    .map(Message::Overview),
            );
        }
        if self.page == Page::Checklist {
            page = page.push(
                self.checklist
                    .view(checklist::columns(self.content_width()))
                    .map(Message::Checklist),
            );
        }
        let content = container(page).padding(PAGE_PADDING).width(Length::Fill);
        match self.layout {
            Layout::Wide => row![self.sidebar(), scrollable(content).height(Length::Fill)]
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            Layout::Narrow => {
                let mut body = column![scrollable(content).height(Length::Fill)];
                if self.more_open {
                    body = body.push(self.more_panel());
                }
                body.push(self.bottom_nav())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into()
            }
        }
    }

    fn header(&self) -> Element<'_, Message> {
        column![
            text(self.page.label())
                .size(TITLE_SIZE)
                .color(TEXT)
                .font(font_bold()),
            text(self.page.description())
                .size(BODY_SIZE)
                .color(MUTED)
                .font(font_fallback()),
        ]
        .spacing(SPACE_XS)
        .into()
    }

    fn sidebar(&self) -> Element<'_, Message> {
        let brand = text("Hyrule Tracker")
            .size(BRAND_SIZE)
            .color(TEXT)
            .font(font_bold());
        let mut nav = column![].spacing(SPACE_XS);
        for (index, group) in GROUPS.iter().enumerate() {
            if index > 0 {
                nav = nav.push(divider());
            }
            let mut rows = column![].spacing(NAV_GAP);
            for page in group.iter() {
                rows = rows.push(self.nav_button(*page));
            }
            nav = nav.push(rows);
        }
        container(column![brand, nav].spacing(SPACE_LG).padding([20.0, 14.0]))
            .width(Length::Fixed(SIDEBAR_WIDTH))
            .height(Length::Fill)
            .style(sidebar_style)
            .into()
    }

    fn nav_button(&self, page: Page) -> Element<'_, Message> {
        let active = page == self.page;
        let focused = self.focus == Target::Page(page);
        button(
            row![
                icon(
                    page.icon(),
                    NAV_ICON_SIZE,
                    if active { ACCENT } else { NAV_ICON }
                ),
                text(page.label())
                    .size(BODY_SIZE)
                    .color(if active { ACCENT } else { NAV_TEXT })
                    .font(if active { font_bold() } else { font() }),
            ]
            .spacing(11.0)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .on_press(Message::Page(page))
        .padding([7.0, 10.0])
        .width(Length::Fill)
        .style(move |theme, status| row_style(theme, status, active, focused))
        .into()
    }

    fn bottom_nav(&self) -> Element<'_, Message> {
        let mut bar = row![].width(Length::Fill);
        for page in TABS {
            bar = bar.push(self.tab_button(page));
        }
        bar = bar.push(self.more_button());
        container(bar)
            .padding([6.0, 8.0])
            .width(Length::Fill)
            .style(bottom_style)
            .into()
    }

    fn tab_button(&self, page: Page) -> Element<'_, Message> {
        let active = page == self.page && !self.more_open;
        let focused = self.focus == Target::Page(page);
        button(
            column![
                icon(
                    page.icon(),
                    TAB_ICON_SIZE,
                    if active { ACCENT } else { NAV_ICON }
                ),
                text(page.tab_label())
                    .size(LABEL_SIZE)
                    .color(if active { ACCENT } else { NAV_TEXT })
                    .font(font_fallback()),
            ]
            .spacing(2.0)
            .align_x(Alignment::Center)
            .width(Length::Fill),
        )
        .on_press(Message::Page(page))
        .padding([6.0, 4.0])
        .width(Length::Fill)
        .style(move |theme, status| row_style(theme, status, active, focused))
        .into()
    }

    fn more_button(&self) -> Element<'_, Message> {
        let active = self.more_open;
        let focused = self.focus == Target::More;
        button(
            column![
                icon(
                    ICON_MORE,
                    TAB_ICON_SIZE,
                    if active { ACCENT } else { NAV_ICON }
                ),
                text(MORE_LABEL)
                    .size(LABEL_SIZE)
                    .color(if active { ACCENT } else { NAV_TEXT })
                    .font(font_fallback()),
            ]
            .spacing(2.0)
            .align_x(Alignment::Center)
            .width(Length::Fill),
        )
        .on_press(Message::More)
        .padding([6.0, 4.0])
        .width(Length::Fill)
        .style(move |theme, status| row_style(theme, status, active, focused))
        .into()
    }

    fn more_panel(&self) -> Element<'_, Message> {
        let mut rows = column![].spacing(NAV_GAP);
        for page in Page::ALL
            .iter()
            .copied()
            .filter(|page| !TABS.contains(page))
        {
            rows = rows.push(self.nav_button(page));
        }
        container(scrollable(rows).height(Length::Fixed(220.0)))
            .padding([SPACE_SM, SPACE_SM])
            .width(Length::Fill)
            .style(panel_style)
            .into()
    }
}

fn icon(source: &'static str, size: f32, color: Color) -> Element<'static, Message> {
    svg::Svg::new(svg::Handle::from_memory(source.as_bytes()))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_, _| svg::Style { color: Some(color) })
        .into()
}

fn divider() -> Element<'static, Message> {
    container(
        container("")
            .width(Length::Fill)
            .height(Length::Fixed(1.0))
            .style(|_| container::Style {
                background: Some(NAV_DIVIDER.into()),
                ..Default::default()
            }),
    )
    .padding([6.0, 0.0])
    .width(Length::Fill)
    .into()
}

fn sidebar_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(SIDEBAR_BG.into()),
        border: Border {
            color: SIDEBAR_LINE,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

fn panel_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(PANEL.into()),
        border: Border {
            color: LINE,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

fn bottom_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(SIDEBAR_BG.into()),
        border: Border {
            color: SIDEBAR_LINE,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

fn row_style(_: &Theme, status: button::Status, active: bool, focused: bool) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(if active {
            NAV_ACTIVE_BG.into()
        } else if hovered {
            NAV_HOVER.into()
        } else {
            Color::TRANSPARENT.into()
        }),
        text_color: if active { ACCENT } else { NAV_TEXT },
        border: Border {
            color: if focused {
                ACCENT
            } else if active {
                NAV_ACTIVE_LINE
            } else {
                Color::TRANSPARENT
            },
            width: if focused { FOCUS_WIDTH } else { 1.0 },
            radius: RADIUS_ROW.into(),
        },
        ..Default::default()
    }
}
