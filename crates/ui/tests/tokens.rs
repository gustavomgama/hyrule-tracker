use iced::Color;
use ui::tokens::*;

fn channel(value: f32) -> f32 {
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(colour: Color) -> f32 {
    0.2126 * channel(colour.r) + 0.7152 * channel(colour.g) + 0.0722 * channel(colour.b)
}

fn contrast(one: Color, other: Color) -> f32 {
    let first = luminance(one);
    let second = luminance(other);
    let (high, low) = if first > second {
        (first, second)
    } else {
        (second, first)
    };
    (high + 0.05) / (low + 0.05)
}

#[test]
fn primary_text_reads_on_every_surface() {
    for surface in [
        BACKGROUND, PANEL, RAISED, SIDEBAR_BG, INPUT_BG, ACTION_BG, COUNTER_BG, BRAND_BG,
    ] {
        let ratio = contrast(TEXT, surface);
        assert!(ratio >= 7.0, "text on a surface reads at {ratio:.2}:1");
    }
}

#[test]
fn secondary_text_stays_legible() {
    for surface in [BACKGROUND, PANEL, RAISED, SIDEBAR_BG, INPUT_BG] {
        let ratio = contrast(MUTED, surface);
        assert!(ratio >= 4.5, "muted on a surface reads at {ratio:.2}:1");
    }
}

#[test]
fn status_colours_stay_legible() {
    for colour in [ACCENT, GOLD, GREEN] {
        for surface in [BACKGROUND, PANEL, RAISED, SIDEBAR_BG] {
            let ratio = contrast(colour, surface);
            assert!(ratio >= 4.5, "a status colour reads at {ratio:.2}:1");
        }
    }
    let on_accent = contrast(ON_ACCENT, ACCENT);
    assert!(
        on_accent >= 4.5,
        "a label on accent reads at {on_accent:.2}:1"
    );
    let nav = contrast(NAV_TEXT, SIDEBAR_BG);
    assert!(nav >= 4.5, "a nav label reads at {nav:.2}:1");
    let badge = contrast(GOLD, COUNTER_ACTIVE);
    assert!(badge >= 4.5, "a counter label reads at {badge:.2}:1");
}

#[test]
fn scales_climb() {
    let sizes = [
        LABEL_SIZE,
        CAPTION_SIZE,
        BODY_SIZE,
        LEAD_SIZE,
        SUBHEAD_SIZE,
        HEADING_SIZE,
        TITLE_SIZE,
        SCORE_SIZE,
    ];
    assert!(
        sizes.windows(2).all(|pair| pair[1] > pair[0]),
        "the type scale climbs: {sizes:?}"
    );
    let spaces = [SPACE_XS, SPACE_SM, SPACE_MD, SPACE_LG, SPACE_XL];
    assert!(
        spaces.windows(2).all(|pair| pair[1] > pair[0]),
        "the spacing scale climbs: {spaces:?}"
    );
    let motions = [
        MOTION_FAST,
        MOTION_SLIDE,
        MOTION_BASE,
        MOTION_PAGE,
        MOTION_HEADING,
        MOTION_PLAYER,
        MOTION_PULSE,
    ];
    assert!(
        motions.windows(2).all(|pair| pair[1] > pair[0]),
        "the motion scale climbs: {motions:?}"
    );
}

#[test]
fn the_page_transition_stays_short_and_rises() {
    const {
        assert!(PAGE_RISE > 0.0);
        assert!(MOTION_PAGE <= 300, "a page enter under 300 ms");
        assert!(FOCUS_WIDTH >= 2.0 && FOCUS_OFFSET >= 2.0);
    }
    assert!(PAGE_EASE.iter().all(|value| (0.0..=1.0).contains(value)));
    assert_eq!(PULSE_REPEATS, 3);
}
