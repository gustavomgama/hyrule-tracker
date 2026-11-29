use std::cmp::Ordering;
use std::collections::BTreeSet;

use serde::Deserialize;

use crate::diff::Key;
use crate::murmur3::murmur3_str;
use crate::parser::{GameDataFile, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Yes,
    No,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct AlwaysRule {
    pub always: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct B64Rule {
    pub b64: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct AnyRule {
    pub any: Vec<Rule>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct AllRule {
    pub all: Vec<Rule>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct CountRule {
    pub count: Vec<Rule>,
    pub gte: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SumRule {
    pub sum: Vec<String>,
    pub gte: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum EqValue {
    Num(f64),
    Bool(bool),
    Str(String),
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct LeafRule {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub index: Option<f64>,
    #[serde(default)]
    pub gte: Option<f64>,
    #[serde(default)]
    pub lte: Option<f64>,
    #[serde(default)]
    pub eq: Option<EqValue>,
    #[serde(default, rename = "in")]
    pub in_list: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Rule {
    Always(AlwaysRule),
    B64(B64Rule),
    Any(AnyRule),
    All(AllRule),
    Count(CountRule),
    Sum(SumRule),
    Leaf(LeafRule),
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct KeyRule {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub key: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct CounterFloor {
    pub when: Rule,
    pub value: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CounterValue {
    pub value: KeyRule,
    #[serde(default)]
    pub cap: Option<f64>,
    #[serde(default)]
    pub points_per: Option<f64>,
    #[serde(default)]
    pub at_least: Option<Vec<CounterFloor>>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CounterOf {
    pub count_of: Vec<Rule>,
    #[serde(default)]
    pub cap: Option<f64>,
    #[serde(default)]
    pub at_least: Option<Vec<CounterFloor>>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum CounterRule {
    Value(CounterValue),
    CountOf(CounterOf),
}

pub fn key_of(name: Option<&str>, key: Option<&str>) -> Option<u32> {
    if let Some(key) = key {
        return parse_u64(key).map(|value| value as u32);
    }
    name.map(murmur3_str)
}

pub fn read_value(g: &GameDataFile, key: u32, index: Option<f64>) -> Option<&Value> {
    let value = &g.entry(key)?.value;
    match index {
        Some(index) => match value {
            Value::List(items) => items.get(array_index(index)?),
            _ => None,
        },
        None => Some(value),
    }
}

pub fn read_leaf<'a>(g: &'a GameDataFile, leaf: &LeafRule) -> Option<&'a Value> {
    let key = key_of(leaf.name.as_deref(), leaf.key.as_deref())?;
    read_value(g, key, leaf.index)
}

pub fn read_key<'a>(g: &'a GameDataFile, key: &KeyRule) -> Option<&'a Value> {
    read_value(g, key_of(key.name.as_deref(), key.key.as_deref())?, None)
}

fn array_index(index: f64) -> Option<usize> {
    if index >= 0.0 && index.fract() == 0.0 && index <= usize::MAX as f64 {
        Some(index as usize)
    } else {
        None
    }
}

fn parse_u64(text: &str) -> Option<u64> {
    let digits = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X"));
    match digits {
        Some(digits) => u64::from_str_radix(digits, 16).ok(),
        None => text.parse().ok(),
    }
}

fn uint32(value: &Value) -> Option<u32> {
    match value {
        Value::Int(v) => Some(*v as u32),
        Value::UInt(v) => Some(*v),
        Value::Float(v) => Some(js_to_uint32(f64::from(*v))),
        _ => None,
    }
}

fn js_to_uint32(n: f64) -> u32 {
    if !n.is_finite() || n == 0.0 {
        return 0;
    }
    n.trunc().rem_euclid(4294967296.0) as u32
}

fn js_number(value: &Value) -> f64 {
    match value {
        Value::Bool(v) => f64::from(u8::from(*v)),
        Value::Int(v) => f64::from(*v),
        Value::UInt(v) => f64::from(*v),
        Value::Float(v) => f64::from(*v),
        Value::Int64(v) => *v as f64,
        Value::UInt64(v) => *v as f64,
        _ => f64::NAN,
    }
}

pub fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a < b {
        a
    } else if b < a {
        b
    } else if a == 0.0 {
        if a.is_sign_negative() || b.is_sign_negative() {
            -0.0
        } else {
            0.0
        }
    } else {
        a
    }
}

pub fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a > b {
        a
    } else if b > a {
        b
    } else if a == 0.0 {
        if a.is_sign_negative() && b.is_sign_negative() {
            -0.0
        } else {
            0.0
        }
    } else {
        a
    }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Bool(v) => *v,
        Value::Int(v) => *v > 0,
        Value::UInt(v) => *v > 0,
        Value::Float(v) => *v > 0.0,
        Value::Int64(v) => *v > 0,
        Value::UInt64(v) => *v > 0,
        _ => false,
    }
}

fn equals(value: &Value, expected: &EqValue) -> bool {
    match (expected, value) {
        (EqValue::Num(n), Value::Int(v)) => f64::from(*v) == *n,
        (EqValue::Num(n), Value::UInt(v)) => f64::from(*v) == *n,
        (EqValue::Num(n), Value::Float(v)) => f64::from(*v) == *n,
        (EqValue::Bool(b), Value::Bool(v)) => b == v,
        (EqValue::Str(s), Value::Text(v)) => s == v,
        (EqValue::Str(s), Value::Binary(v)) => s == v,
        _ => false,
    }
}

pub fn evaluate(rule: &Rule, g: &GameDataFile) -> State {
    match rule {
        Rule::Always(r) => {
            if r.always {
                State::Yes
            } else {
                State::No
            }
        }
        Rule::B64(r) => match parse_u64(&r.b64) {
            Some(flag) if g.bool64.contains(&flag) => State::Yes,
            _ => State::No,
        },
        Rule::Any(r) => {
            let states: Vec<State> = r.any.iter().map(|sub| evaluate(sub, g)).collect();
            if states.contains(&State::Yes) {
                State::Yes
            } else if states.contains(&State::Unknown) {
                State::Unknown
            } else {
                State::No
            }
        }
        Rule::All(r) => {
            let states: Vec<State> = r.all.iter().map(|sub| evaluate(sub, g)).collect();
            if states.contains(&State::No) {
                State::No
            } else if states.contains(&State::Unknown) {
                State::Unknown
            } else {
                State::Yes
            }
        }
        Rule::Count(r) => {
            let states: Vec<State> = r.count.iter().map(|sub| evaluate(sub, g)).collect();
            let yes = states.iter().filter(|s| **s == State::Yes).count();
            let unknown = states.iter().filter(|s| **s == State::Unknown).count();
            if yes as f64 >= r.gte {
                State::Yes
            } else if (yes + unknown) as f64 >= r.gte {
                State::Unknown
            } else {
                State::No
            }
        }
        Rule::Sum(r) => {
            let mut total = 0.0;
            for name in &r.sum {
                match read_value(g, murmur3_str(name), None) {
                    Some(value) => total += js_number(value),
                    None => return State::Unknown,
                }
            }
            if total >= r.gte {
                State::Yes
            } else {
                State::No
            }
        }
        Rule::Leaf(r) => {
            let value = match read_leaf(g, r) {
                Some(value) => value,
                None => return State::Unknown,
            };
            if let Some(expected) = &r.eq {
                if let (EqValue::Str(s), Some(hash)) = (expected, uint32(value)) {
                    return if hash == murmur3_str(s) {
                        State::Yes
                    } else {
                        State::No
                    };
                }
                return if equals(value, expected) {
                    State::Yes
                } else {
                    State::No
                };
            }
            if let Some(list) = &r.in_list {
                let hit = match uint32(value) {
                    Some(hash) => list.iter().any(|s| murmur3_str(s) == hash),
                    None => false,
                };
                return if hit { State::Yes } else { State::No };
            }
            if r.gte.is_some() || r.lte.is_some() {
                let n = js_number(value);
                if let Some(gte) = r.gte {
                    if !matches!(
                        n.partial_cmp(&gte),
                        Some(Ordering::Greater | Ordering::Equal)
                    ) {
                        return State::No;
                    }
                }
                if let Some(lte) = r.lte {
                    if !matches!(n.partial_cmp(&lte), Some(Ordering::Less | Ordering::Equal)) {
                        return State::No;
                    }
                }
                return State::Yes;
            }
            if truthy(value) {
                State::Yes
            } else {
                State::No
            }
        }
    }
}

pub fn evaluate_counter(counter: &CounterRule, g: &GameDataFile) -> Option<f64> {
    let mut n = match counter {
        CounterRule::Value(c) => {
            let mut n = read_key(g, &c.value).map(js_number);
            if let Some(current) = n.as_mut() {
                if let Some(points_per) = c.points_per {
                    if points_per != 0.0 && *current >= points_per {
                        *current = (*current / points_per).floor();
                    }
                }
            }
            n
        }
        CounterRule::CountOf(c) => {
            let states: Vec<State> = c.count_of.iter().map(|sub| evaluate(sub, g)).collect();
            if states.contains(&State::Unknown) {
                None
            } else {
                Some(states.iter().filter(|s| **s == State::Yes).count() as f64)
            }
        }
    };
    let floors = match counter {
        CounterRule::Value(c) => c.at_least.as_deref(),
        CounterRule::CountOf(c) => c.at_least.as_deref(),
    };
    for floor in floors.unwrap_or(&[]) {
        if evaluate(&floor.when, g) == State::Yes {
            n = Some(js_max(n.unwrap_or(0.0), floor.value));
        }
    }
    let n = n?;
    let cap = match counter {
        CounterRule::Value(c) => c.cap,
        CounterRule::CountOf(c) => c.cap,
    };
    Some(match cap {
        Some(cap) => js_min(n, cap),
        None => n,
    })
}

pub fn rule_keys(rule: &Rule, out: &mut BTreeSet<Key>) {
    match rule {
        Rule::Always(_) => {}
        Rule::B64(r) => {
            if let Some(flag) = parse_u64(&r.b64) {
                out.insert(Key::Bool64(flag));
            }
        }
        Rule::Any(r) => r.any.iter().for_each(|sub| rule_keys(sub, out)),
        Rule::All(r) => r.all.iter().for_each(|sub| rule_keys(sub, out)),
        Rule::Count(r) => r.count.iter().for_each(|sub| rule_keys(sub, out)),
        Rule::Sum(r) => {
            for name in &r.sum {
                out.insert(Key::Hash(murmur3_str(name)));
            }
        }
        Rule::Leaf(r) => {
            if let Some(key) = key_of(r.name.as_deref(), r.key.as_deref()) {
                out.insert(Key::Hash(key));
            }
        }
    }
}
