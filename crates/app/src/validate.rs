use model::state::{OverlayMode, UiPrefs};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::settings::HotkeySettings;

pub const LOCALES: [&str; 12] = [
    "pt-BR", "en-US", "es-ES", "fr-FR", "de-DE", "it-IT", "nl-NL", "ru-RU", "ja-JP", "ko-KR",
    "zh-CN", "zh-TW",
];

pub fn is_locale(x: &Value) -> bool {
    x.as_str().is_some_and(|locale| LOCALES.contains(&locale))
}

pub fn is_string(x: &Value, max: usize) -> bool {
    x.as_str().is_some_and(|text| text.chars().count() <= max)
}

pub fn is_string_array(x: &Value, max: usize) -> bool {
    x.as_array()
        .is_some_and(|items| items.len() <= max && items.iter().all(|item| is_string(item, 500)))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub fn clean_bounds(bounds: &Value) -> Option<Rect> {
    let fields = bounds.as_object()?;
    let number = |key: &str| {
        fields
            .get(key)
            .and_then(Value::as_f64)
            .filter(|value| value.is_finite())
    };
    let x = number("x")?;
    let y = number("y")?;
    let width = number("width")?;
    let height = number("height")?;
    if width < 50.0 || height < 50.0 {
        return None;
    }
    Some(Rect {
        x: x.round(),
        y: y.round(),
        width: width.round(),
        height: height.round(),
    })
}

pub fn bounds_visible(rect: &Rect, work_areas: &[Rect], min: f64) -> bool {
    work_areas.iter().any(|area| {
        let overlap_width = (rect.x + rect.width).min(area.x + area.width) - rect.x.max(area.x);
        let overlap_height = (rect.y + rect.height).min(area.y + area.height) - rect.y.max(area.y);
        let top_visible = rect.y >= area.y - 10.0 && rect.y < area.y + area.height - 20.0;
        overlap_width >= min.min(rect.width)
            && overlap_height >= min.min(rect.height)
            && top_visible
    })
}

fn strings(x: Option<&Value>) -> Option<Vec<String>> {
    let items = x?.as_array()?;
    Some(
        items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_string))
            .collect(),
    )
}

pub fn sanitize_ui_prefs(x: &Value, current: &UiPrefs) -> Option<UiPrefs> {
    let fields = x.as_object()?;
    let mut out = current.clone();
    if let Some(value) = fields.get("hideCollected").and_then(Value::as_bool) {
        out.hide_collected = value;
    }
    if let Some(value) = strings(fields.get("hiddenCategories")) {
        out.hidden_categories = value;
    }
    if let Some(value) = strings(fields.get("collapsed")) {
        out.collapsed = value;
    }
    if let Some(parts) = fields.get("showParts").and_then(Value::as_object) {
        if let Some(value) = parts.get("B").and_then(Value::as_bool) {
            out.show_parts.b = value;
        }
        if let Some(value) = parts.get("C").and_then(Value::as_bool) {
            out.show_parts.c = value;
        }
    }
    Some(out)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OverlayPatch {
    pub opacity: Option<f64>,
    pub mode: Option<OverlayMode>,
}

pub fn parse_overlay_patch(x: &Value) -> OverlayPatch {
    let Some(fields) = x.as_object() else {
        return OverlayPatch::default();
    };
    let opacity = fields
        .get("opacity")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite())
        .map(|value| value.clamp(0.2, 1.0));
    let mode = fields
        .get("mode")
        .and_then(Value::as_str)
        .and_then(parse_overlay_mode);
    OverlayPatch { opacity, mode }
}

pub fn parse_overlay_mode(text: &str) -> Option<OverlayMode> {
    serde_json::from_value(Value::String(text.to_string())).ok()
}

pub fn parse_hotkeys(x: &Value) -> Option<HotkeySettings> {
    let fields = x.as_object()?;
    let toggle_overlay = fields.get("toggleOverlay")?.as_str()?.trim();
    let lock_overlay = fields.get("lockOverlay")?.as_str()?.trim();
    if toggle_overlay.chars().count() > 100 || lock_overlay.chars().count() > 100 {
        return None;
    }
    Some(HotkeySettings {
        toggle_overlay: toggle_overlay.to_string(),
        lock_overlay: lock_overlay.to_string(),
    })
}
