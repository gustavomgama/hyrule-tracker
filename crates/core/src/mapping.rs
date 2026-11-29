use std::collections::HashMap;

use gamedata::detect::{CounterFloor, CounterOf, CounterRule, CounterValue, KeyRule, Rule};
use model::tracker::Confidence;
use serde::Deserialize;

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct MappingFile {
    pub entries: HashMap<String, MapEntry>,
    #[serde(default)]
    pub counters: HashMap<String, CounterEntry>,
    pub derived: Derived,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct MapEntry {
    pub label: String,
    #[serde(default)]
    pub detect: Option<Rule>,
    pub confidence: Confidence,
    #[serde(default)]
    pub evidence: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CounterEntry {
    #[serde(default)]
    pub value: Option<KeyRule>,
    #[serde(default)]
    pub count_of: Option<Vec<Rule>>,
    #[serde(default)]
    pub cap: Option<f64>,
    #[serde(default)]
    pub points_per: Option<f64>,
    #[serde(default)]
    pub at_least: Option<Vec<CounterFloor>>,
    #[serde(default)]
    pub confidence: Option<String>,
    #[serde(default)]
    pub evidence: Option<String>,
}

impl CounterEntry {
    pub fn rule(&self) -> Option<CounterRule> {
        if let Some(count_of) = &self.count_of {
            return Some(CounterRule::CountOf(CounterOf {
                count_of: count_of.clone(),
                cap: self.cap,
                at_least: self.at_least.clone(),
            }));
        }
        self.value.as_ref().map(|value| {
            CounterRule::Value(CounterValue {
                value: value.clone(),
                cap: self.cap,
                points_per: self.points_per,
                at_least: self.at_least.clone(),
            })
        })
    }

    pub fn key_rules(&self) -> Vec<Rule> {
        let mut rules: Vec<Rule> = match &self.count_of {
            Some(count_of) => count_of.clone(),
            None => self
                .value
                .as_ref()
                .map(|value| {
                    vec![Rule::Leaf(gamedata::detect::LeafRule {
                        name: value.name.clone(),
                        key: value.key.clone(),
                        ..Default::default()
                    })]
                })
                .unwrap_or_default(),
        };
        if let Some(at_least) = &self.at_least {
            rules.extend(at_least.iter().map(|floor| floor.when.clone()));
        }
        rules
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Derived {
    pub max_hearts: MaxHearts,
    pub heart_pieces_held: NamedKey,
    pub gold_skulltula_tokens: NamedKey,
    pub skulltula_rewards: Rewards,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct MaxHearts {
    pub name: String,
    pub scale: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct NamedKey {
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Rewards {
    pub list: Vec<(f64, String)>,
}
