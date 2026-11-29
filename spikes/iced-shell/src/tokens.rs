#![allow(dead_code)]

use iced::Color;

pub const fn hex(value: u32) -> Color {
    Color {
        r: ((value >> 16) & 0xff) as f32 / 255.0,
        g: ((value >> 8) & 0xff) as f32 / 255.0,
        b: (value & 0xff) as f32 / 255.0,
        a: 1.0,
    }
}

pub const BACKGROUND: Color = hex(0x0e0e0f);
pub const PANEL: Color = hex(0x161617);
pub const RAISED: Color = hex(0x202022);
pub const LINE: Color = hex(0x303033);
pub const TEXT: Color = hex(0xf4f4f5);
pub const MUTED: Color = hex(0xababb1);
pub const ACCENT: Color = hex(0x8bddac);
pub const GOLD: Color = hex(0xffd16b);
pub const GREEN: Color = hex(0x8bddac);
pub const NAV_TEXT: Color = hex(0xd4d4d8);
pub const NAV_ICON: Color = hex(0xb2adb1);
pub const NAV_ACTIVE_BG: Color = hex(0x252020);
pub const NAV_ACTIVE_LINE: Color = hex(0x2e6947);
pub const NAV_HOVER: Color = hex(0x252527);
pub const NAV_DIVIDER: Color = hex(0x2b2b2d);
pub const SOURCE_LINE: Color = hex(0x373233);
pub const BRAND_BG: Color = hex(0x193023);
pub const BRAND_LINE: Color = hex(0x23663f);
pub const TRACK: Color = hex(0x0c0e13);
pub const COUNTER_BG: Color = hex(0x1a1816);
pub const COUNTER_LINE: Color = hex(0x2f2b27);
pub const COUNTER_ACTIVE: Color = hex(0x2a2419);
pub const LEGACY_BG: Color = hex(0x11131a);
pub const LEGACY_PANEL: Color = hex(0x1a1d27);
pub const LEGACY_RAISED: Color = hex(0x222634);
pub const LEGACY_LINE: Color = hex(0x2e3344);
pub const LEGACY_TEXT: Color = hex(0xe8ebf3);
pub const LEGACY_MUTED: Color = hex(0x8e95a8);
pub const LEGACY_ACCENT: Color = hex(0x5aa9ff);
pub const LEGACY_OK: Color = hex(0x4fc39b);
pub const LEGACY_WARN: Color = hex(0xe8b931);
pub const LEGACY_BAD: Color = hex(0xff6b6b);
pub const REMAKE: Color = hex(0x2a5ea8);

pub const SIDEBAR_WIDTH: f32 = 224.0;
pub const SIDEBAR_BG: Color = hex(0x151516);
pub const SIDEBAR_LINE: Color = hex(0x28282b);
pub const PAGE_PADDING: f32 = 26.0;
pub const RADIUS: f32 = 14.0;
pub const CARD_RADIUS: f32 = 14.0;
pub const ROW_RADIUS: f32 = 8.0;
pub const BODY_SIZE: f32 = 13.0;
pub const SMALL_SIZE: f32 = 11.0;
pub const TITLE_SIZE: f32 = 28.0;
pub const SCORE_SIZE: f32 = 38.0;
pub const GAP: f32 = 14.0;
