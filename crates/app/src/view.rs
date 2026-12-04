use std::collections::HashMap;

use model::tracker::Summary;
use ui::overview::{Metric, MetricIcon, Overview, Progress};

use crate::controller::{Controller, Refresh};

pub fn overview(controller: &Controller, refresh: &Refresh) -> Overview {
    let mut view = Overview::empty();
    let Some(save) = controller.save() else {
        return view;
    };
    let manual: HashMap<String, bool> = refresh
        .manual
        .iter()
        .map(|(key, done)| (key.clone(), *done))
        .collect();
    let summary = controller.tracker().evaluate(save, &manual, None).summary;
    view.progress = Some(Progress {
        percent: summary.percent as f32,
        done: summary.done_a as u32,
        total: summary.total_a as u32,
    });
    view.metrics = vec![hearts(&summary), tokens(&summary)];
    view
}

fn hearts(summary: &Summary) -> Metric {
    let held = summary.heart_pieces_held;
    let detail = held.map_or_else(
        || "Maximum capacity".to_string(),
        |pieces| format!("{}/4 pieces for the next one", pieces as u32),
    );
    Metric {
        label: "Hearts".into(),
        icon: MetricIcon::Heart,
        value: summary.hearts.map_or_else(
            || "-".to_string(),
            |value| ui::overview::number(value as f32),
        ),
        max: Some(summary.max_hearts_possible as u32),
        detail,
    }
}

fn tokens(summary: &Summary) -> Metric {
    let detail = summary.next_reward.as_ref().map_or_else(
        || "All rewards reached".to_string(),
        |reward| format!("Next reward at {}", reward.tokens as u32),
    );
    Metric {
        label: "Gold Skulltulas".into(),
        icon: MetricIcon::Skulltula,
        value: summary.tokens.map_or_else(
            || "-".to_string(),
            |value| ui::overview::number(value as f32),
        ),
        max: Some(50),
        detail,
    }
}
