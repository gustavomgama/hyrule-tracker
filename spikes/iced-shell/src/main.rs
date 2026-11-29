mod tokens;

use iced::widget::{button, column, container, row, scrollable, text};
use iced::{Alignment, Element, Font, Length, Theme};
use tokens::*;

fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title("Hyrule Tracker shell")
        .theme(theme)
        .window_size((1280.0, 820.0))
        .antialiasing(true)
        .run()
}

fn theme(_: &App) -> Theme {
    Theme::Dark
}

fn ui() -> Font {
    Font {
        family: iced::font::Family::Name("Bahnschrift"),
        ..Font::DEFAULT
    }
}

fn ui_bold() -> Font {
    Font {
        family: iced::font::Family::Name("Bahnschrift"),
        weight: iced::font::Weight::Semibold,
        ..Font::DEFAULT
    }
}

fn fallback() -> Font {
    Font {
        family: iced::font::Family::Name("Segoe UI"),
        ..Font::DEFAULT
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Overview,
    Map,
    Checklist,
    Threads,
    Foes,
    Record,
    Data,
    Studio,
    Ocarina,
    Quiz,
}

impl Page {
    const ALL: [Page; 10] = [
        Page::Overview,
        Page::Map,
        Page::Checklist,
        Page::Threads,
        Page::Foes,
        Page::Record,
        Page::Data,
        Page::Studio,
        Page::Ocarina,
        Page::Quiz,
    ];

    fn label(self) -> &'static str {
        match self {
            Page::Overview => "Visão geral",
            Page::Map => "Mapa de Hyrule",
            Page::Checklist => "Checklist 100%",
            Page::Threads => "Fios do Tempo+",
            Page::Foes => "Salão dos Inimigos",
            Page::Record => "Registro do dia",
            Page::Data => "Meus dados",
            Page::Studio => "Estúdio de fotos",
            Page::Ocarina => "Tocar ocarina",
            Page::Quiz => "Quiz diário",
        }
    }

    fn primary(self) -> bool {
        matches!(
            self,
            Page::Overview | Page::Map | Page::Checklist | Page::Threads
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Pending,
    Done,
    Available,
}

impl Filter {
    const ALL: [Filter; 4] = [Filter::All, Filter::Pending, Filter::Done, Filter::Available];

    fn label(self) -> &'static str {
        match self {
            Filter::All => "Tudo",
            Filter::Pending => "Pendentes",
            Filter::Done => "Concluídos",
            Filter::Available => "Disponíveis",
        }
    }

    fn count(self, objectives: &[Objective]) -> u16 {
        match self {
            Filter::All => objectives.len() as u16,
            Filter::Pending => objectives.iter().filter(|o| !o.done).count() as u16,
            Filter::Done => objectives.iter().filter(|o| o.done).count() as u16,
            Filter::Available => objectives.iter().filter(|o| o.available).count() as u16,
        }
    }
}

struct Objective {
    name: &'static str,
    category: &'static str,
    detail: &'static str,
    done: bool,
    available: bool,
    major: bool,
}

impl Objective {
    fn matches(&self, filter: Filter) -> bool {
        match filter {
            Filter::All => true,
            Filter::Pending => !self.done,
            Filter::Done => self.done,
            Filter::Available => self.available && !self.done,
        }
    }
}

struct App {
    page: Page,
    filter: Filter,
    done_base: u16,
    total: u16,
    objectives: Vec<Objective>,
}

#[derive(Debug, Clone)]
enum Message {
    Page(Page),
    Filter(Filter),
    Toggle(usize),
}

impl App {
    fn new() -> (Self, iced::Task<Message>) {
        let objectives = vec![
            Objective { name: "Derrotar o Gohma", category: "Floresta Kokiri", detail: "Chefe da Árvore Deku", done: true, available: false, major: true },
            Objective { name: "Abrir o baú da casa de Mido", category: "Floresta Kokiri", detail: "30 rupees", done: true, available: false, major: false },
            Objective { name: "Ensinar a Canção de Saria", category: "Floresta Kokiri", detail: "Ocarina", done: true, available: false, major: false },
            Objective { name: "Comprar a Máscara de Keaton", category: "Mercado da Cidade", detail: "10 rupees", done: true, available: false, major: false },
            Objective { name: "Correr contra o Ingo", category: "Fazenda Lon Lon", detail: "Corrida de cavalos", done: false, available: true, major: false },
            Objective { name: "Pegar o Coração de Peça no Poço", category: "Kakariko", detail: "Poço da vila", done: false, available: true, major: false },
            Objective { name: "Aprender a Canção do Sol", category: "Templo do Tempo", detail: "Bloco de mármore", done: false, available: false, major: false },
            Objective { name: "Derrotar o Rei Dodongo", category: "Caverna Dodongo", detail: "Chefe da caverna", done: true, available: false, major: true },
            Objective { name: "Pescar o peixe de 10 kg", category: "Lago Hylia", detail: "Pesca", done: false, available: true, major: false },
            Objective { name: "Abrir a Câmara do Tempo", category: "Templo do Tempo", detail: "Pedestal das Pedras", done: true, available: false, major: true },
            Objective { name: "Derrotar o Phantom Ganon", category: "Santuário da Floresta", detail: "Chefe do templo", done: false, available: false, major: true },
            Objective { name: "Coletar 20 aranhas douradas", category: "Hyrule", detail: "Coleção", done: false, available: false, major: false },
        ];
        (
            App {
                page: Page::Checklist,
                filter: Filter::All,
                done_base: 142,
                total: 237,
                objectives,
            },
            iced::Task::none(),
        )
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::Page(page) => self.page = page,
            Message::Filter(filter) => self.filter = filter,
            Message::Toggle(index) => {
                if let Some(objective) = self.objectives.get_mut(index) {
                    objective.done = !objective.done;
                }
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        row![self.sidebar(), self.page_body()]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn done_count(&self) -> u16 {
        self.done_base + self.objectives.iter().filter(|o| o.done).count() as u16
    }

    fn percent(&self) -> f32 {
        self.done_count() as f32 / self.total as f32
    }

    fn sidebar(&self) -> Element<'_, Message> {
        let brand = row![
            container(text("◆").size(17).color(ACCENT).font(fallback()))
                .width(Length::Fixed(39.0))
                .height(Length::Fixed(39.0))
                .center_x(Length::Fixed(39.0))
                .center_y(Length::Fixed(39.0))
                .style(brand_style),
            column![
                text("Hyrule Tracker").size(15).color(TEXT).font(ui_bold()),
                text("Ocarina of Time")
                    .size(SMALL_SIZE)
                    .color(MUTED)
                    .font(fallback()),
            ]
            .spacing(1),
        ]
        .spacing(11)
        .align_y(Alignment::Center);

        let source = container(
            column![
                row![
                    container("")
                        .width(Length::Fixed(8.0))
                        .height(Length::Fixed(8.0))
                        .style(dot_style(GREEN)),
                    text("Slot 1 · Gustavo")
                        .size(BODY_SIZE)
                        .color(TEXT)
                        .font(ui_bold()),
                ]
                .spacing(9)
                .align_y(Alignment::Center),
                row![
                    container("")
                        .width(Length::Fixed(8.0))
                        .height(Length::Fixed(0.0)),
                    text("Sincronizado há 2 min")
                        .size(SMALL_SIZE)
                        .color(GREEN)
                        .font(fallback()),
                ]
                .spacing(9),
            ]
            .spacing(3),
        )
        .padding(11)
        .width(Length::Fill)
        .style(source_style);

        let nav = self.nav_group(Page::ALL.iter().copied().filter(|p| p.primary()).collect());
        let more = self.nav_group(Page::ALL.iter().copied().filter(|p| !p.primary()).collect());

        container(
            column![
                brand,
                source,
                nav,
                more,
                container(
                    text("v2.0.7 · Rust spike")
                        .size(SMALL_SIZE)
                        .color(MUTED)
                        .font(fallback())
                )
                .padding([13, 4])
                .width(Length::Fill),
            ]
            .spacing(10)
            .padding([20, 14]),
        )
        .width(Length::Fixed(SIDEBAR_WIDTH))
        .height(Length::Fill)
        .style(sidebar_style)
        .into()
    }

    fn nav_group(&self, pages: Vec<Page>) -> Element<'_, Message> {
        let mut group = column![].spacing(2);
        for page in pages {
            let active = page == self.page;
            let color = if active { ACCENT } else { NAV_TEXT };
            group = group.push(
                button(
                    row![
                        container("")
                            .width(Length::Fixed(14.0))
                            .height(Length::Fixed(14.0))
                            .style(icon_style(active)),
                        text(page.label())
                            .size(13)
                            .color(color)
                            .font(if active { ui_bold() } else { ui() }),
                    ]
                    .spacing(11)
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
                )
                .on_press(Message::Page(page))
                .padding([9, 10])
                .width(Length::Fill)
                .style(move |theme, status| nav_button_style(theme, status, active)),
            );
        }
        group.into()
    }

    fn page_body(&self) -> Element<'_, Message> {
        let header = row![
            column![
                text(self.page.label())
                    .size(TITLE_SIZE)
                    .color(TEXT)
                    .font(ui_bold()),
                text(format!(
                    "{} de {} objetivos concluídos",
                    self.done_count(),
                    self.total
                ))
                .size(12)
                .color(MUTED)
                .font(fallback()),
            ]
            .spacing(3),
            container("").width(Length::Fill),
            row![
                text("●").size(11).color(GREEN).font(fallback()),
                text("Conectado").size(12).color(GREEN).font(fallback()),
                container("").width(Length::Fixed(10.0)),
                button(text("Trocar de save").size(12).color(TEXT).font(ui()))
                    .on_press(Message::Page(self.page))
                    .padding([6, 12])
                    .style(ghost_button_style),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill);

        let body = scrollable(
            column![
                self.summary(),
                self.filter_bar(),
                self.available_panel(),
                self.checklist(),
            ]
            .spacing(16)
            .width(Length::Fill)
            .padding(iced::Padding {
                right: 14.0,
                ..Default::default()
            }),
        )
        .width(Length::Fill)
        .height(Length::Fill);

        container(column![header, body].spacing(16).height(Length::Fill))
            .padding(iced::Padding {
                top: PAGE_PADDING,
                right: 40.0,
                bottom: 35.0,
                left: PAGE_PADDING,
            })
            .width(Length::Fill)
            .height(Length::Fill)
            .style(page_style)
            .into()
    }

    fn summary(&self) -> Element<'_, Message> {
        let percent = format!("{:.1}", self.percent() * 100.0).replace('.', ",");
        let left = column![
            text("Progresso do checklist")
                .size(12)
                .color(MUTED)
                .font(fallback()),
            text(format!("{}%", percent))
                .size(SCORE_SIZE)
                .color(GOLD)
                .font(ui_bold()),
            self.bar(self.percent()),
            text(format!(
                "{} de {} objetivos",
                self.done_count(),
                self.total
            ))
            .size(12)
            .color(MUTED)
            .font(fallback()),
        ]
        .spacing(8)
        .width(Length::Fill);

        let hearts = self.counter("Corações", "14", "20");
        let masks = self.counter("Máscaras", "3", "6");

        container(
            row![left, column![hearts, masks].spacing(6).width(Length::Fixed(210.0))]
                .spacing(28)
                .width(Length::Fill)
                .align_y(Alignment::Center),
        )
        .padding(16)
        .width(Length::Fill)
        .style(card_style)
        .into()
    }

    fn counter(
        &self,
        label: &'static str,
        value: &'static str,
        total: &'static str,
    ) -> Element<'_, Message> {
        container(
            row![
                text(label).size(12).color(MUTED).font(fallback()),
                container("").width(Length::Fill),
                text(value).size(16).color(TEXT).font(ui_bold()),
                text(format!("/{}", total))
                    .size(12)
                    .color(MUTED)
                    .font(fallback()),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .padding([7, 10])
        .width(Length::Fill)
        .style(counter_style)
        .into()
    }

    fn bar(&self, fraction: f32) -> Element<'_, Message> {
        let filled = ((fraction.clamp(0.0, 1.0) * 1000.0).round() as u16).max(1);
        let rest = 1001u16.saturating_sub(filled);
        container(
            row![
                container("")
                    .width(Length::FillPortion(filled))
                    .height(Length::Fill)
                    .style(fill_style),
                container("")
                    .width(Length::FillPortion(rest))
                    .height(Length::Fill),
            ]
            .height(Length::Fixed(8.0)),
        )
        .width(Length::Fill)
        .height(Length::Fixed(8.0))
        .style(track_style)
        .into()
    }

    fn filter_bar(&self) -> Element<'_, Message> {
        let mut bar = row![].spacing(8).align_y(Alignment::Center);
        for filter in Filter::ALL {
            let active = filter == self.filter;
            bar = bar.push(
                button(
                    text(format!(
                        "{} {}",
                        filter.label(),
                        filter.count(&self.objectives)
                    ))
                    .size(12)
                    .color(if active { ACCENT } else { MUTED })
                    .font(ui()),
                )
                .on_press(Message::Filter(filter))
                .padding([5, 11])
                .style(move |theme, status| chip_style(theme, status, active)),
            );
        }
        bar = bar.push(container("").width(Length::Fill));
        bar = bar.push(text("Limpar filtros").size(12).color(MUTED).font(fallback()));
        bar.into()
    }

    fn available_panel(&self) -> Element<'_, Message> {
        let mut list = column![].spacing(2);
        let mut shown = 0;
        for (index, objective) in self.objectives.iter().enumerate() {
            if !objective.available || objective.done || shown == 3 {
                continue;
            }
            shown += 1;
            list = list.push(
                button(
                    row![
                        container("")
                            .width(Length::Fixed(8.0))
                            .height(Length::Fixed(8.0))
                            .style(dot_style(GOLD)),
                        text(objective.name).size(13).color(TEXT).font(ui()),
                        container("").width(Length::Fill),
                        text(objective.category)
                            .size(11)
                            .color(MUTED)
                            .font(fallback()),
                        text("→").size(13).color(ACCENT).font(fallback()),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
                )
                .on_press(Message::Toggle(index))
                .padding([7, 9])
                .width(Length::Fill)
                .style(available_style),
            );
        }
        container(
            column![
                row![
                    text("Objetivos ao seu alcance agora")
                        .size(13)
                        .color(TEXT)
                        .font(ui_bold()),
                    container("").width(Length::Fill),
                    text("3 objetivos").size(11).color(MUTED).font(fallback()),
                ]
                .align_y(Alignment::Center),
                list,
            ]
            .spacing(6),
        )
        .padding(14)
        .width(Length::Fill)
        .style(available_panel_style)
        .into()
    }

    fn checklist(&self) -> Element<'_, Message> {
        let mut card = column![].spacing(2);
        let mut category = "";
        for (index, objective) in self.objectives.iter().enumerate() {
            if !objective.matches(self.filter) {
                continue;
            }
            if objective.category != category {
                category = objective.category;
                let total = self
                    .objectives
                    .iter()
                    .filter(|o| o.category == category)
                    .count();
                let done = self
                    .objectives
                    .iter()
                    .filter(|o| o.category == category && o.done)
                    .count();
                card = card.push(
                    container(
                        row![
                            text(category).size(12).color(MUTED).font(ui_bold()),
                            container("").width(Length::Fill),
                            text(format!("{}/{}", done, total))
                                .size(11)
                                .color(MUTED)
                                .font(fallback()),
                        ]
                        .align_y(Alignment::Center),
                    )
                    .padding([10, 6]),
                );
            }
            let done = objective.done;
            let name_color = if done { MUTED } else { TEXT };
            card = card.push(
                container(
                    button(
                        row![
                            container(
                                text(if done { "✓" } else { "" })
                                    .size(11)
                                    .color(SIDEBAR_BG)
                                    .font(fallback()),
                            )
                            .width(Length::Fixed(18.0))
                            .height(Length::Fixed(18.0))
                            .center_x(Length::Fixed(18.0))
                            .center_y(Length::Fixed(18.0))
                            .style(move |_| check_style(done)),
                            column![
                                row![
                                    text(objective.name)
                                        .size(13.5)
                                        .color(name_color)
                                        .font(ui()),
                                    if objective.major {
                                        container(text("CHEFE").size(9).color(TEXT).font(ui_bold()))
                                            .padding([1, 5])
                                            .style(major_style)
                                    } else {
                                        container("")
                                    },
                                ]
                                .spacing(8)
                                .align_y(Alignment::Center),
                                text(objective.detail)
                                    .size(11)
                                    .color(MUTED)
                                    .font(fallback()),
                            ]
                            .spacing(1),
                            container("").width(Length::Fill),
                            text(objective.category)
                                .size(11)
                                .color(MUTED)
                                .font(fallback()),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center)
                        .width(Length::Fill),
                    )
                    .on_press(Message::Toggle(index))
                    .padding([7, 8])
                    .width(Length::Fill)
                    .style(move |theme, status| row_style(theme, status, done)),
                )
                .width(Length::Fill),
            );
        }
        card = card.push(container("").height(Length::Fixed(6.0)));
        container(card)
            .padding([6, 8])
            .width(Length::Fill)
            .style(card_style)
            .into()
    }
}

fn sidebar_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(SIDEBAR_BG.into()),
        border: iced::Border {
            color: SIDEBAR_LINE,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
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
            radius: CARD_RADIUS.into(),
        },
        ..Default::default()
    }
}

fn brand_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(BRAND_BG.into()),
        border: iced::Border {
            color: BRAND_LINE,
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

fn source_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(RAISED.into()),
        border: iced::Border {
            color: SOURCE_LINE,
            width: 1.0,
            radius: 9.0.into(),
        },
        ..Default::default()
    }
}

fn dot_style(color: iced::Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color.into()),
        border: iced::Border {
            color: iced::Color::TRANSPARENT,
            width: 0.0,
            radius: 4.0.into(),
        },
        ..Default::default()
    }
}

fn icon_style(active: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(if active {
            ACCENT.into()
        } else {
            iced::Color::TRANSPARENT.into()
        }),
        border: iced::Border {
            color: if active { ACCENT } else { NAV_ICON },
            width: 1.0,
            radius: 4.0.into(),
        },
        ..Default::default()
    }
}

fn nav_button_style(_: &Theme, status: button::Status, active: bool) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(if active {
            NAV_ACTIVE_BG.into()
        } else if hovered {
            NAV_HOVER.into()
        } else {
            iced::Color::TRANSPARENT.into()
        }),
        text_color: if active { ACCENT } else { NAV_TEXT },
        border: iced::Border {
            color: if active {
                NAV_ACTIVE_LINE
            } else {
                iced::Color::TRANSPARENT
            },
            width: 1.0,
            radius: ROW_RADIUS.into(),
        },
        ..Default::default()
    }
}

fn ghost_button_style(_: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(if hovered {
            RAISED.into()
        } else {
            iced::Color::TRANSPARENT.into()
        }),
        text_color: TEXT,
        border: iced::Border {
            color: LINE,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

fn chip_style(_: &Theme, status: button::Status, active: bool) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(if active {
            NAV_ACTIVE_BG.into()
        } else if hovered {
            RAISED.into()
        } else {
            COUNTER_BG.into()
        }),
        text_color: if active { ACCENT } else { MUTED },
        border: iced::Border {
            color: if active { NAV_ACTIVE_LINE } else { LINE },
            width: 1.0,
            radius: 14.0.into(),
        },
        ..Default::default()
    }
}

fn counter_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(COUNTER_BG.into()),
        border: iced::Border {
            color: COUNTER_LINE,
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

fn fill_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(GOLD.into()),
        ..Default::default()
    }
}

fn track_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(TRACK.into()),
        border: iced::Border {
            color: iced::Color::TRANSPARENT,
            width: 0.0,
            radius: 4.0.into(),
        },
        ..Default::default()
    }
}

fn available_panel_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(PANEL.into()),
        border: iced::Border {
            color: COUNTER_LINE,
            width: 1.0,
            radius: CARD_RADIUS.into(),
        },
        ..Default::default()
    }
}

fn available_style(_: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(if hovered {
            COUNTER_ACTIVE.into()
        } else {
            iced::Color::TRANSPARENT.into()
        }),
        text_color: TEXT,
        border: iced::Border {
            color: iced::Color::TRANSPARENT,
            width: 0.0,
            radius: 7.0.into(),
        },
        ..Default::default()
    }
}

fn row_style(_: &Theme, status: button::Status, done: bool) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(if hovered {
            RAISED.into()
        } else if done {
            iced::Color { a: 0.02, ..TEXT }.into()
        } else {
            iced::Color::TRANSPARENT.into()
        }),
        text_color: TEXT,
        border: iced::Border {
            color: iced::Color::TRANSPARENT,
            width: 0.0,
            radius: 7.0.into(),
        },
        ..Default::default()
    }
}

fn check_style(done: bool) -> container::Style {
    container::Style {
        background: Some(if done {
            GREEN.into()
        } else {
            iced::Color::TRANSPARENT.into()
        }),
        border: iced::Border {
            color: if done { GREEN } else { LINE },
            width: 1.0,
            radius: 5.0.into(),
        },
        ..Default::default()
    }
}

fn major_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(REMAKE.into()),
        border: iced::Border {
            color: iced::Color::TRANSPARENT,
            width: 0.0,
            radius: 4.0.into(),
        },
        ..Default::default()
    }
}
