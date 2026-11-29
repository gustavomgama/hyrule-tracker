use iced::theme::Palette;
use iced::{Font, Theme};

use crate::tokens;

pub fn font() -> Font {
    Font {
        family: iced::font::Family::Name("Bahnschrift"),
        ..Font::DEFAULT
    }
}

pub fn font_bold() -> Font {
    Font {
        weight: iced::font::Weight::Semibold,
        ..font()
    }
}

pub fn font_fallback() -> Font {
    Font {
        family: iced::font::Family::Name("Segoe UI"),
        ..Font::DEFAULT
    }
}

pub fn theme() -> Theme {
    Theme::custom(
        "Hyrule Tracker".to_string(),
        Palette {
            background: tokens::BACKGROUND,
            text: tokens::TEXT,
            primary: tokens::ACCENT,
            success: tokens::GREEN,
            warning: tokens::GOLD,
            danger: tokens::DANGER,
        },
    )
}
