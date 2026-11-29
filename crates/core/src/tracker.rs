use std::collections::{BTreeSet, HashMap};
use std::time::{SystemTime, UNIX_EPOCH};

use gamedata::detect::{
    evaluate, evaluate_counter, js_max, js_min, key_of, read_value, rule_keys, State,
};
use gamedata::diff::{diff_game_data, Change, Key};
use gamedata::murmur3::{hex32, hex64};
use gamedata::parser::{GameDataFile, TypeName, Value};
use model::tracker::{
    CategoryKind, ChangeReport, ChangeRow, ItemState, Placeholder, Reward, Summary,
    TrackedCategory, TrackedItem,
};

use crate::checklist::{ChecklistFile, ChecklistItem};
use crate::mapping::MappingFile;
use crate::pools::{
    apply_learned, find_identifications, Desc, Identifications, LearnedGroup, Pool,
};

pub struct Tracker {
    pub checklist: ChecklistFile,
    pub base_mapping: MappingFile,
    pub mapping: MappingFile,
    pub pools: Vec<Pool>,
    pub key_to_entries: HashMap<Key, Vec<String>>,
    order: Vec<String>,
}

pub struct Evaluation {
    pub categories: Vec<TrackedCategory>,
    pub summary: Summary,
}

impl Tracker {
    pub fn new(
        checklist: ChecklistFile,
        base_mapping: MappingFile,
        learned: &[LearnedGroup],
    ) -> Self {
        let order = checklist
            .categories
            .iter()
            .flat_map(|category| category.items.iter().map(|item| item.id.clone()))
            .collect();
        let mut tracker = Tracker {
            checklist,
            mapping: base_mapping.clone(),
            base_mapping,
            pools: Vec::new(),
            key_to_entries: HashMap::new(),
            order,
        };
        tracker.set_learned(learned);
        tracker
    }

    pub fn set_learned(&mut self, learned: &[LearnedGroup]) {
        let (entries, pools) = apply_learned(&self.base_mapping.entries, &self.order, learned);
        self.mapping = MappingFile {
            entries,
            ..self.base_mapping.clone()
        };
        self.pools = pools;
        self.rebuild_keys();
    }

    pub fn describe(&self, item_id: &str) -> Desc {
        for category in &self.checklist.categories {
            if let Some(item) = category.items.iter().find(|item| item.id == item_id) {
                return Desc {
                    number: item.number,
                    name: item.name.clone(),
                    category: category.label.clone(),
                    chapter: item.chapter.clone(),
                };
            }
        }
        Desc {
            number: 0.0,
            name: item_id.to_string(),
            category: "?".to_string(),
            chapter: None,
        }
    }

    pub fn identifications(
        &self,
        before: &GameDataFile,
        after: &GameDataFile,
        here: Option<&[String]>,
    ) -> Identifications {
        let fresh: BTreeSet<String> = after
            .bool64
            .difference(&before.bool64)
            .map(|flag| hex64(*flag))
            .collect();
        find_identifications(&self.pools, &fresh, |id| self.describe(id), here)
    }

    fn rebuild_keys(&mut self) {
        self.key_to_entries.clear();
        for category in &self.checklist.categories {
            for item in &category.items {
                let Some(rule) = self
                    .mapping
                    .entries
                    .get(&item.id)
                    .and_then(|entry| entry.detect.as_ref())
                else {
                    continue;
                };
                let mut keys: BTreeSet<Key> = BTreeSet::new();
                rule_keys(rule, &mut keys);
                for key in keys {
                    self.key_to_entries
                        .entry(key)
                        .or_default()
                        .push(format!("{}: {}", category.label, item.name));
                }
            }
        }
        for (id, counter) in &self.mapping.counters {
            let label = self
                .checklist
                .categories
                .iter()
                .find(|category| &category.id == id)
                .map(|category| category.label.clone())
                .unwrap_or_else(|| id.clone());
            for rule in counter.key_rules() {
                let mut keys: BTreeSet<Key> = BTreeSet::new();
                rule_keys(&rule, &mut keys);
                for key in keys {
                    self.key_to_entries
                        .entry(key)
                        .or_default()
                        .push(label.clone());
                }
            }
        }
        let derived = &self.mapping.derived;
        for name in [
            &derived.max_hearts.name,
            &derived.heart_pieces_held.name,
            &derived.gold_skulltula_tokens.name,
        ] {
            if let Some(key) = key_of(Some(name), None) {
                self.key_to_entries
                    .entry(Key::Hash(key))
                    .or_default()
                    .push("Summary".to_string());
            }
        }
    }

    pub fn evaluate(
        &self,
        save: &GameDataFile,
        manual: &HashMap<String, bool>,
        previous: Option<&GameDataFile>,
    ) -> Evaluation {
        let mut categories: Vec<TrackedCategory> = Vec::new();
        let mut done_a = 0.0;
        let mut total_a = 0.0;
        let pooled: BTreeSet<&str> = self
            .pools
            .iter()
            .flat_map(|pool| pool.rows.iter().map(String::as_str))
            .collect();
        for category in &self.checklist.categories {
            match category.kind {
                CategoryKind::Counter => {
                    let counter = self.mapping.counters.get(&category.id);
                    let value = counter
                        .and_then(|counter| counter.rule())
                        .and_then(|rule| evaluate_counter(&rule, save));
                    let max = category.max.unwrap_or(0.0);
                    if category.counts_toward100 {
                        done_a += js_min(value.unwrap_or(0.0), max);
                        total_a += max;
                    }
                    categories.push(TrackedCategory {
                        id: category.id.clone(),
                        label: category.label.clone(),
                        part: category.part,
                        counts_toward100: category.counts_toward100,
                        kind: CategoryKind::Counter,
                        note: category.note.clone(),
                        hint: None,
                        hint_values: None,
                        items: Vec::new(),
                        done: js_min(value.unwrap_or(0.0), max),
                        total: max,
                        value: Some(value),
                        max: Some(max),
                        counter_confidence: counter.and_then(|counter| counter.confidence.clone()),
                    });
                }
                CategoryKind::List => {
                    let items: Vec<TrackedItem> = category
                        .items
                        .iter()
                        .map(|item| self.tracked(item, save, previous, manual, &pooled))
                        .collect();
                    let done = items.iter().filter(|item| item.done).count() as f64;
                    if category.counts_toward100 {
                        done_a += done;
                        total_a += items.len() as f64;
                    }
                    categories.push(TrackedCategory {
                        id: category.id.clone(),
                        label: category.label.clone(),
                        part: category.part,
                        counts_toward100: category.counts_toward100,
                        kind: CategoryKind::List,
                        note: category.note.clone(),
                        hint: None,
                        hint_values: None,
                        total: items.len() as f64,
                        items,
                        done,
                        value: None,
                        max: None,
                        counter_confidence: None,
                    });
                }
            }
        }

        let derived = &self.mapping.derived;
        let max_life = derived_number(save, &derived.max_hearts.name);
        let tokens = derived_number(save, &derived.gold_skulltula_tokens.name);
        let hearts = max_life.map(|life| life * derived.max_hearts.scale);
        let held = derived_number(save, &derived.heart_pieces_held.name);
        let next_reward = tokens.and_then(|tokens| {
            derived
                .skulltula_rewards
                .list
                .iter()
                .find(|(threshold, _)| *threshold > tokens)
                .map(|(threshold, reward)| Reward {
                    tokens: *threshold,
                    reward: reward.clone(),
                })
        });
        let claimable: Vec<Reward> =
            match (tokens, category_index(&categories, "skulltula_rewards")) {
                (Some(tokens), Some(index)) => derived
                    .skulltula_rewards
                    .list
                    .iter()
                    .enumerate()
                    .filter(|(slot, (threshold, _))| {
                        *threshold <= tokens
                            && categories[index]
                                .items
                                .get(*slot)
                                .is_some_and(|item| !item.done && item.state != ItemState::Unmapped)
                    })
                    .map(|(_, (threshold, reward))| Reward {
                        tokens: *threshold,
                        reward: reward.clone(),
                    })
                    .collect(),
                _ => Vec::new(),
            };
        let percent = if total_a != 0.0 {
            ((done_a / total_a) * 1000.0).floor() / 10.0
        } else {
            0.0
        };
        let summary = Summary {
            hearts,
            max_hearts_possible: 20.0,
            heart_pieces_held: held,
            tokens,
            next_reward,
            claimable,
            percent,
            done_a,
            total_a,
            area: None,
            last_saved_ms: None,
        };

        if let (Some(pieces), Some(containers)) = (
            category_index(&categories, "heart_pieces"),
            category_index(&categories, "heart_containers"),
        ) {
            if let (Some(hearts), Some(held)) = (hearts, held) {
                let total = js_max(
                    0.0,
                    (hearts - 3.0 - categories[containers].done) * 4.0 + held,
                );
                if total != categories[pieces].done {
                    categories[pieces].hint = Some(
                        if total == 1.0 {
                            "Your save has {n} piece in total; {matched} matched to a location so far."
                        } else {
                            "Your save has {n} pieces in total; {matched} matched to a location so far."
                        }
                        .to_string(),
                    );
                    categories[pieces].hint_values =
                        Some(hint_values(total, categories[pieces].done));
                }
            }
        }
        if let (Some(index), Some(tokens)) =
            (category_index(&categories, "gold_skulltulas"), tokens)
        {
            if tokens != categories[index].done {
                categories[index].hint = Some(
                    if tokens == 1.0 {
                        "Your save has {n} token; {matched} matched to a location so far."
                    } else {
                        "Your save has {n} tokens; {matched} matched to a location so far."
                    }
                    .to_string(),
                );
                categories[index].hint_values = Some(hint_values(tokens, categories[index].done));
            }
        }

        Evaluation {
            categories,
            summary,
        }
    }

    fn tracked(
        &self,
        item: &ChecklistItem,
        save: &GameDataFile,
        previous: Option<&GameDataFile>,
        manual: &HashMap<String, bool>,
        pooled: &BTreeSet<&str>,
    ) -> TrackedItem {
        let entry = self.mapping.entries.get(&item.id);
        let detect = entry.and_then(|entry| entry.detect.as_ref());
        let state = match detect {
            Some(rule) => item_state(evaluate(rule, save)),
            None => ItemState::Unmapped,
        };
        let was_yes = match (previous, detect) {
            (Some(previous), Some(rule)) => evaluate(rule, previous) == State::Yes,
            _ => true,
        };
        let is_manual = manual.get(&item.id).copied().unwrap_or(false);
        TrackedItem {
            id: item.id.clone(),
            number: item.number,
            name: item.name.clone(),
            chapter: item.chapter.clone(),
            region: item.region.clone(),
            requirement: item.requirement.clone(),
            details: item.details.clone(),
            new_in_remake: item.new_in_remake,
            icon_id: item.icon_id.clone(),
            where_: item.where_.clone(),
            state,
            manual: is_manual && state != ItemState::Yes,
            done: state == ItemState::Yes || is_manual,
            confidence: if detect.is_some() {
                entry.map(|entry| entry.confidence)
            } else {
                None
            },
            evidence: entry.and_then(|entry| entry.evidence.clone()),
            just_collected: Some(
                state == ItemState::Yes && !was_yes && !pooled.contains(item.id.as_str()),
            ),
            logic: None,
        }
    }

    pub fn describe_changes(
        &self,
        a: &GameDataFile,
        b: &GameDataFile,
        slot: &str,
        names: Option<&HashMap<u32, String>>,
        enum_names: Option<&HashMap<u32, String>>,
    ) -> ChangeReport {
        let mut known: Vec<ChangeRow> = Vec::new();
        let mut unknown: Vec<ChangeRow> = Vec::new();
        let mut hidden_noise = 0.0;
        for change in diff_game_data(a, b) {
            let entries = self.key_to_entries.get(&change.key).cloned();
            let name = match change.key {
                Key::Hash(hash) => names.and_then(|map| map.get(&hash)).cloned(),
                Key::Bool64(_) => None,
            };
            let is_enum = change.ty == TypeName::Enum;
            let text = |old: bool| {
                let rendered = show(&change, old);
                if is_enum {
                    let slot = js_to_uint32(js_number_of_text(&rendered));
                    if let Some(mapped) = enum_names.and_then(|map| map.get(&slot)) {
                        if !mapped.is_empty() {
                            return mapped.clone();
                        }
                    }
                }
                rendered
            };
            let row = ChangeRow {
                key: key_text(change.key),
                name: name.clone(),
                type_: change.ty.name().to_string(),
                old: text(true),
                new: text(false),
                entries: entries.clone(),
            };
            if entries.is_some() {
                known.push(row);
            } else if is_noise_type(change.ty) || name.as_deref().is_some_and(is_noise_name) {
                hidden_noise += 1.0;
            } else {
                unknown.push(row);
            }
        }
        ChangeReport {
            at_ms: now_ms(),
            slot: slot.to_string(),
            known,
            unknown,
            hidden_noise,
        }
    }
}

fn category_index(categories: &[TrackedCategory], id: &str) -> Option<usize> {
    categories.iter().position(|category| category.id == id)
}

fn item_state(state: State) -> ItemState {
    match state {
        State::Yes => ItemState::Yes,
        State::No => ItemState::No,
        State::Unknown => ItemState::Unknown,
    }
}

fn derived_number(save: &GameDataFile, name: &str) -> Option<f64> {
    let key = key_of(Some(name), None)?;
    number_of(read_value(save, key, None))
}

pub fn number_of(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Int(value) => Some(*value as f64),
        Value::UInt(value) => Some(*value as f64),
        Value::Float(value) => Some(*value as f64),
        Value::Int64(value) => Some(*value as f64),
        Value::UInt64(value) => Some(*value as f64),
        _ => None,
    }
}

fn hint_values(n: f64, matched: f64) -> HashMap<String, Placeholder> {
    HashMap::from([
        ("n".to_string(), Placeholder::Number(n)),
        ("matched".to_string(), Placeholder::Number(matched)),
    ])
}

fn key_text(key: Key) -> String {
    match key {
        Key::Hash(hash) => hex32(hash),
        Key::Bool64(flag) => format!("b64:{}", hex64(flag)),
    }
}

fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs_f64() * 1000.0)
        .unwrap_or(0.0)
}

fn is_noise_type(ty: TypeName) -> bool {
    matches!(
        ty,
        TypeName::Float
            | TypeName::FloatArray
            | TypeName::Vector3
            | TypeName::Binary
            | TypeName::Int64
            | TypeName::UInt64
            | TypeName::UInt
            | TypeName::UInt64Array
            | TypeName::UIntArray
    )
}

fn is_noise_name(name: &str) -> bool {
    [
        "Position", "Rotation", "Camera", "PlayTime", "Timer", "Elapsed", "Random",
    ]
    .iter()
    .any(|needle| name.contains(needle))
        || name.ends_with("Time")
}

fn js_number_of_text(text: &str) -> f64 {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0.0;
    }
    let digits = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"));
    if let Some(digits) = digits {
        return u64::from_str_radix(digits, 16)
            .map(|value| value as f64)
            .unwrap_or(f64::NAN);
    }
    trimmed.parse::<f64>().unwrap_or(f64::NAN)
}

pub(crate) fn js_to_uint32(value: f64) -> u32 {
    if !value.is_finite() || value == 0.0 {
        return 0;
    }
    value.trunc().rem_euclid(4_294_967_296.0) as u32
}

fn show(change: &Change, old: bool) -> String {
    let value = if old { &change.old } else { &change.new };
    let Some(value) = value else {
        return "\u{2014}".to_string();
    };
    if let Value::List(items) = value {
        let indices = change.indices.as_deref().unwrap_or(&[]);
        let mut out = String::from("[");
        for (position, index) in indices.iter().take(6).enumerate() {
            if position > 0 {
                out.push(' ');
            }
            out.push_str(&format!("{index}="));
            match items.get(*index) {
                Some(item) => out.push_str(&render(item)),
                None => out.push_str("undefined"),
            }
        }
        if indices.len() > 6 {
            out.push(' ');
            out.push('\u{2026}');
        }
        out.push(']');
        return out;
    }
    render(value)
}

fn render(value: &Value) -> String {
    match value {
        Value::Bool(inner) => inner.to_string(),
        Value::Int(inner) => inner.to_string(),
        Value::UInt(inner) => inner.to_string(),
        Value::Int64(inner) => inner.to_string(),
        Value::UInt64(inner) => inner.to_string(),
        Value::Float(inner) => float_text(*inner as f64),
        Value::Text(inner) => inner.clone(),
        Value::List(_) | Value::Binary(_) | Value::Vector2(_) | Value::Vector3(_) => json(value),
    }
}

fn float_text(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        };
    }
    if value.fract() == 0.0 {
        return format!("{}", if value == 0.0 { 0.0 } else { value });
    }
    let scaled = (value * 1000.0).round() / 1000.0;
    format!("{:.3}", if scaled == 0.0 { 0.0 } else { scaled })
}

fn json(value: &Value) -> String {
    match value {
        Value::Bool(inner) => inner.to_string(),
        Value::Int(inner) => inner.to_string(),
        Value::UInt(inner) => inner.to_string(),
        Value::Int64(inner) => inner.to_string(),
        Value::UInt64(inner) => inner.to_string(),
        Value::Float(inner) => json_number(*inner as f64),
        Value::Text(inner) => json_text(inner),
        Value::Binary(inner) => format!("{{\"bytes\":{}}}", json_text(inner)),
        Value::Vector2(inner) => format!(
            "{{\"x\":{},\"y\":{}}}",
            json_number(inner[0] as f64),
            json_number(inner[1] as f64)
        ),
        Value::Vector3(inner) => format!(
            "{{\"x\":{},\"y\":{},\"z\":{}}}",
            json_number(inner[0] as f64),
            json_number(inner[1] as f64),
            json_number(inner[2] as f64)
        ),
        Value::List(items) => format!("[{}]", items.iter().map(json).collect::<Vec<_>>().join(",")),
    }
}

fn json_number(value: f64) -> String {
    if !value.is_finite() {
        return "null".to_string();
    }
    format!("{}", if value == 0.0 { 0.0 } else { value })
}

fn json_text(value: &str) -> String {
    let mut out = String::from("\"");
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            inner if (inner as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", inner as u32));
            }
            inner => out.push(inner),
        }
    }
    out.push('"');
    out
}
