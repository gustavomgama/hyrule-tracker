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

pub const fn alpha(value: u32, a: f32) -> Color {
    let mut color = hex(value);
    color.a = a;
    color
}

pub const OV_BG: Color = alpha(0x0c0e14, 0.88);
pub const OV_BORDER: Color = alpha(0xffffff, 0x22 as f32 / 255.0);
pub const OV_ACCENT: Color = hex(0x5aa9ff);
pub const OV_CONTROLS: Color = hex(0x1d2433);
pub const OV_AREA: Color = hex(0x9fb6d9);
pub const OV_TEXT: Color = hex(0xffffff);
pub const OV_MUTED: Color = hex(0xcccccc);
pub const OV_WARN: Color = hex(0xe8b931);
pub const OV_LIVE: Color = hex(0x4ade80);
pub const OV_SRC: Color = hex(0x8a93a3);
pub const OV_HEART: Color = hex(0xe0352b);
pub const OV_TOKEN: Color = hex(0xd9a524);
pub const OV_ROW_FULL: Color = hex(0x8f8f8f);

pub const RADIUS: f32 = 12.0;
pub const BODY_SIZE: f32 = 15.0;
pub const SUMMARY_SIZE: f32 = 22.0;
pub const SMALL_SIZE: f32 = 13.0;
pub const TINY_SIZE: f32 = 11.0;
pub const CONTROLS_SIZE: f32 = 12.0;
pub const ICON_SIZE: f32 = 14.0;
