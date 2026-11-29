use iced::Color;

pub const fn hex(value: u32) -> Color {
    Color {
        r: ((value >> 16) & 0xff) as f32 / 255.0,
        g: ((value >> 8) & 0xff) as f32 / 255.0,
        b: (value & 0xff) as f32 / 255.0,
        a: 1.0,
    }
}

pub const GLOW: Color = hex(0x0e2417);
pub const BACKGROUND: Color = hex(0x0e0e0f);
pub const PANEL: Color = hex(0x161617);
pub const RAISED: Color = hex(0x202022);
pub const LINE: Color = hex(0x303033);
pub const TEXT: Color = hex(0xf4f4f5);
pub const MUTED: Color = hex(0xababb1);
pub const ACCENT: Color = hex(0x8bddac);
pub const GOLD: Color = hex(0xffd16b);
pub const GREEN: Color = hex(0x8bddac);
pub const DANGER: Color = hex(0xe0352b);
pub const ON_ACCENT: Color = hex(0x08180f);

pub const INPUT_BG: Color = hex(0x19191b);
pub const INPUT_LINE: Color = hex(0x414145);
pub const ACTION_BG: Color = hex(0x232325);
pub const ACTION_LINE: Color = hex(0x424246);

pub const SIDEBAR_BG: Color = hex(0x151516);
pub const SIDEBAR_LINE: Color = hex(0x28282b);
pub const NAV_TEXT: Color = hex(0xd4d4d8);
pub const NAV_ICON: Color = hex(0xb2adb1);
pub const NAV_ACTIVE_BG: Color = hex(0x252020);
pub const NAV_ACTIVE_LINE: Color = hex(0x2e6947);
pub const NAV_HOVER: Color = hex(0x252527);
pub const NAV_DIVIDER: Color = hex(0x2b2b2d);
pub const SOURCE_LINE: Color = hex(0x373233);
pub const BRAND_BG: Color = hex(0x193023);
pub const BRAND_LINE: Color = hex(0x23663f);

pub const COUNTER_BG: Color = hex(0x1a1816);
pub const COUNTER_LINE: Color = hex(0x2f2b27);
pub const COUNTER_ACTIVE: Color = hex(0x2a2419);

pub const SIDEBAR_WIDTH: f32 = 224.0;
pub const PAGE_PADDING: f32 = 26.0;

pub const SPACE_XS: f32 = 5.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 14.0;
pub const SPACE_LG: f32 = 17.0;
pub const SPACE_XL: f32 = 26.0;

pub const RADIUS: f32 = 14.0;
pub const RADIUS_MARK: f32 = 10.0;
pub const RADIUS_ROW: f32 = 8.0;
pub const RADIUS_PILL: f32 = 999.0;

pub const LABEL_SIZE: f32 = 11.0;
pub const CAPTION_SIZE: f32 = 12.0;
pub const BODY_SIZE: f32 = 13.0;
pub const LEAD_SIZE: f32 = 15.0;
pub const SUBHEAD_SIZE: f32 = 17.0;
pub const HEADING_SIZE: f32 = 20.0;
pub const TITLE_SIZE: f32 = 28.0;
pub const SCORE_SIZE: f32 = 40.0;

pub const FOCUS_WIDTH: f32 = 2.0;
pub const FOCUS_OFFSET: f32 = 3.0;

pub const MOTION_FAST: u64 = 120;
pub const MOTION_SLIDE: u64 = 140;
pub const MOTION_BASE: u64 = 160;
pub const MOTION_PAGE: u64 = 260;
pub const MOTION_HEADING: u64 = 300;
pub const MOTION_PLAYER: u64 = 450;
pub const MOTION_PULSE: u64 = 1600;
pub const PULSE_REPEATS: u8 = 3;
pub const PAGE_RISE: f32 = 8.0;
pub const PAGE_EASE: [f32; 4] = [0.25, 0.65, 0.35, 1.0];
