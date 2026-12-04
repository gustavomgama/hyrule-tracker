use iced::widget::{container, scrollable};
use iced::{Element, Length};
use ui::overview::{Activity, Chapter, Message, Metric, MetricIcon, Overview, Place, Progress};
use ui::theme::theme;
use ui::tokens::*;

fn main() -> iced::Result {
    iced::application(State::new, State::update, State::view)
        .title("Hyrule Tracker overview")
        .theme(|_: &State| theme())
        .window_size((1120.0, 1000.0))
        .antialiasing(true)
        .run()
}

struct State {
    overview: Overview,
}

impl State {
    fn new() -> Self {
        Self { overview: sample() }
    }

    fn update(&mut self, _: Message) {}

    fn view(&self) -> Element<'_, Message> {
        container(scrollable(self.overview.view(true)))
            .padding(SPACE_XL)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

fn sample() -> Overview {
    Overview {
        progress: Some(Progress {
            percent: 62.4,
            done: 56,
            total: 90,
        }),
        place: Some(Place {
            area: "Hyrule Field".into(),
            saved: "Last save 14:32".into(),
        }),
        metrics: vec![
            Metric {
                label: "Hearts".into(),
                icon: MetricIcon::Heart,
                value: "16".into(),
                max: Some(20),
                detail: "Maximum capacity".into(),
            },
            Metric {
                label: "Gold Skulltulas".into(),
                icon: MetricIcon::Skulltula,
                value: "42".into(),
                max: Some(50),
                detail: "Next reward at 50".into(),
            },
            Metric {
                label: "Opened chests".into(),
                icon: MetricIcon::Chest,
                value: "71".into(),
                max: Some(150),
                detail: "Hyrule exploration".into(),
            },
            Metric {
                label: "Rupees".into(),
                icon: MetricIcon::Rupee,
                value: "1,234".into(),
                max: None,
                detail: "Current balance".into(),
            },
            Metric {
                label: "Play time".into(),
                icon: MetricIcon::Clock,
                value: "7h 50m".into(),
                max: None,
                detail: "As of the last save".into(),
            },
        ],
        chapters: vec![
            Chapter {
                title: "Kokiri Forest".into(),
                done: 5,
                total: 5,
            },
            Chapter {
                title: "Hyrule Field".into(),
                done: 12,
                total: 18,
            },
            Chapter {
                title: "Death Mountain".into(),
                done: 3,
                total: 9,
            },
            Chapter {
                title: "Zora's Domain".into(),
                done: 4,
                total: 7,
            },
            Chapter {
                title: "Gerudo Desert".into(),
                done: 1,
                total: 6,
            },
        ],
        activity: vec![
            Activity {
                time: "14:32".into(),
                text: "Opened a chest in Hyrule Field".into(),
            },
            Activity {
                time: "14:28".into(),
                text: "Learned Song of Time".into(),
            },
            Activity {
                time: "14:12".into(),
                text: "Bottled a fairy".into(),
            },
        ],
        ..Overview::empty()
    }
}
