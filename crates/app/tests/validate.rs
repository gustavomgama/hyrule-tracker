mod common;

use app::validate::{
    bounds_visible, clean_bounds, is_locale, is_string, is_string_array, parse_hotkeys,
    parse_overlay_mode, parse_overlay_patch, sanitize_ui_prefs, Rect,
};
use model::state::{OverlayMode, ShowParts, UiPrefs};
use serde_json::json;

fn prefs() -> UiPrefs {
    UiPrefs {
        hide_collected: false,
        hidden_categories: Vec::new(),
        collapsed: Vec::new(),
        show_parts: ShowParts { b: true, c: false },
    }
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn merges_ui_prefs_and_drops_bad_fields() {
    let current = prefs();
    assert_eq!(sanitize_ui_prefs(&json!("nope"), &current), None);
    let merged = sanitize_ui_prefs(
        &json!({ "hideCollected": true, "collapsed": ["a", 3], "showParts": { "C": true } }),
        &current,
    )
    .expect("object accepted");
    assert_eq!(
        merged,
        UiPrefs {
            hide_collected: true,
            hidden_categories: Vec::new(),
            collapsed: vec!["a".to_string()],
            show_parts: ShowParts { b: true, c: true },
        }
    );
    assert_eq!(
        sanitize_ui_prefs(
            &json!({ "hideCollected": "yes", "hiddenCategories": "x" }),
            &current
        ),
        Some(current)
    );
}

#[test]
fn checks_overlay_mode_and_clamps_opacity() {
    let wide = parse_overlay_patch(&json!({ "opacity": 5, "mode": "available" }));
    assert_eq!(wide.opacity, Some(1.0));
    assert_eq!(wide.mode, Some(OverlayMode::Available));
    let narrow = parse_overlay_patch(&json!({ "opacity": 0, "mode": "evil" }));
    assert_eq!(narrow.opacity, Some(0.2));
    assert_eq!(narrow.mode, None);
    assert_eq!(
        parse_overlay_patch(&json!({ "opacity": null })).opacity,
        None
    );
    assert_eq!(
        parse_overlay_patch(&json!({ "opacity": "0.5" })).opacity,
        None
    );
    assert_eq!(parse_overlay_patch(&json!(null)).opacity, None);
    assert_eq!(parse_overlay_mode("map"), Some(OverlayMode::Map));
    assert_eq!(parse_overlay_mode("Map"), None);
}

#[test]
fn checks_hotkeys_after_trimming() {
    let hotkeys = parse_hotkeys(&json!({ "toggleOverlay": " Control+O ", "lockOverlay": "" }))
        .expect("accepted");
    assert_eq!(hotkeys.toggle_overlay, "Control+O");
    assert_eq!(hotkeys.lock_overlay, "");
    assert_eq!(
        parse_hotkeys(&json!({ "toggleOverlay": 1, "lockOverlay": "x" })),
        None
    );
    assert_eq!(parse_hotkeys(&json!(null)), None);
    let long = "k".repeat(101);
    assert_eq!(
        parse_hotkeys(&json!({ "toggleOverlay": long, "lockOverlay": "x" })),
        None
    );
}

#[test]
fn knows_the_app_languages_and_string_shapes() {
    assert!(is_locale(&json!("pt-BR")));
    assert!(is_locale(&json!("fr-FR")));
    assert!(is_locale(&json!("zh-TW")));
    assert!(!is_locale(&json!("sv-SE")));
    assert!(!is_locale(&json!(1)));
    assert!(is_string(&json!("short"), 5));
    assert!(!is_string(&json!("longer"), 5));
    assert!(!is_string(&json!(5), 5));
    assert!(is_string_array(&json!(["a", "b"]), 4));
    assert!(!is_string_array(&json!(["a", 2]), 4));
    assert!(!is_string_array(&json!("a"), 4));
    assert!(!is_string_array(&json!(["a"]), 0));
}

#[test]
fn rejects_malformed_bounds() {
    assert_eq!(clean_bounds(&json!(null)), None);
    assert_eq!(
        clean_bounds(&json!({ "x": 0, "y": 0, "width": "a", "height": 10 })),
        None
    );
    assert_eq!(
        clean_bounds(&json!({ "x": 0, "y": 0, "width": 10, "height": 10 })),
        None
    );
    assert_eq!(
        clean_bounds(&json!({ "x": 1.4, "y": 2, "width": 800, "height": 600 })),
        Some(rect(1.0, 2.0, 800.0, 600.0))
    );
}

#[test]
fn keeps_windows_on_a_display_and_drops_ones_off_screen() {
    let screens = [rect(0.0, 0.0, 1920.0, 1040.0)];
    assert!(bounds_visible(
        &rect(100.0, 100.0, 800.0, 600.0),
        &screens,
        80.0
    ));
    assert!(!bounds_visible(
        &rect(2500.0, 100.0, 800.0, 600.0),
        &screens,
        80.0
    ));
    assert!(!bounds_visible(
        &rect(100.0, -590.0, 800.0, 600.0),
        &screens,
        80.0
    ));
    assert!(!bounds_visible(
        &rect(1880.0, 100.0, 800.0, 600.0),
        &screens,
        80.0
    ));
}
