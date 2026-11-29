use std::collections::{BTreeSet, HashMap};

use gamedata::detect::{CountRule, Rule};
use model::state::{IdentifyCandidate, IdentifyRequest};
use serde::{Deserialize, Serialize};

use crate::mapping::MapEntry;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct LearnedGroup {
    pub flags: Vec<String>,
    pub items: Vec<String>,
    #[serde(default)]
    pub at: Option<String>,
    #[serde(default)]
    pub area: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pool {
    pub key: String,
    pub flags: Vec<String>,
    pub rows: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Desc {
    pub number: f64,
    pub name: String,
    pub category: String,
    pub chapter: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Identifications {
    pub ask: Vec<IdentifyRequest>,
    pub auto: Vec<LearnedGroup>,
}

fn is_pool_rule(rule: Option<&Rule>) -> Option<&CountRule> {
    match rule? {
        Rule::Count(count) if count.count.iter().all(|sub| matches!(sub, Rule::B64(_))) => {
            Some(count)
        }
        _ => None,
    }
}

pub fn norm(flag: &str) -> String {
    format!("0x{:016X}", flag_value(flag))
}

fn flag_value(flag: &str) -> u64 {
    let text = flag.trim();
    let digits = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    u64::from_str_radix(digits, 16).unwrap_or(0)
}

fn b64_rule(flag: &str) -> Rule {
    Rule::B64(gamedata::detect::B64Rule {
        b64: flag.to_string(),
    })
}

fn count_rule(flags: &[String], gte: f64) -> Rule {
    Rule::Count(CountRule {
        count: flags.iter().map(|flag| b64_rule(flag)).collect::<Vec<_>>(),
        gte,
    })
}

pub fn find_pools(entries: &HashMap<String, MapEntry>, order: &[String]) -> Vec<Pool> {
    let mut keys: Vec<String> = Vec::new();
    let mut pools: HashMap<String, Pool> = HashMap::new();
    for id in order {
        let Some(count) = entries
            .get(id)
            .and_then(|entry| is_pool_rule(entry.detect.as_ref()))
        else {
            continue;
        };
        let flags: Vec<String> = count
            .count
            .iter()
            .filter_map(|sub| match sub {
                Rule::B64(rule) => Some(norm(&rule.b64)),
                _ => None,
            })
            .collect();
        let mut sorted = flags.clone();
        sorted.sort();
        let key = sorted.join(",");
        match pools.get_mut(&key) {
            Some(pool) => pool.rows.push(id.clone()),
            None => {
                keys.push(key.clone());
                pools.insert(
                    key.clone(),
                    Pool {
                        key,
                        flags,
                        rows: vec![id.clone()],
                    },
                );
            }
        }
    }
    keys.iter()
        .filter_map(|key| pools.get(key).cloned())
        .collect()
}

pub fn apply_learned(
    entries: &HashMap<String, MapEntry>,
    order: &[String],
    learned: &[LearnedGroup],
) -> (HashMap<String, MapEntry>, Vec<Pool>) {
    let mut out = entries.clone();
    let pools = find_pools(entries, order);
    let learned_flags: BTreeSet<String> = learned
        .iter()
        .flat_map(|group| group.flags.iter().map(|flag| norm(flag)))
        .collect();
    let learned_items: BTreeSet<&String> = learned
        .iter()
        .flat_map(|group| group.items.iter())
        .collect();
    let mut pinned: BTreeSet<String> = BTreeSet::new();
    for entry in entries.values() {
        if let Some(Rule::B64(rule)) = &entry.detect {
            pinned.insert(norm(&rule.b64));
        }
    }

    for group in learned {
        let flags: Vec<String> = group.flags.iter().map(|flag| norm(flag)).collect();
        let items: Vec<&String> = group
            .items
            .iter()
            .filter(|id| entries.contains_key(*id))
            .collect();
        for (i, id) in items.iter().enumerate() {
            let label = entries[*id].label.clone();
            let at = group
                .at
                .as_ref()
                .map(|at| format!(" ({})", at.chars().take(10).collect::<String>()))
                .unwrap_or_default();
            let entry = if items.len() == 1 {
                let Some(flag) = flags.first() else { continue };
                match &group.area {
                    Some(area) if !area.is_empty() => MapEntry {
                        label,
                        detect: Some(b64_rule(flag)),
                        confidence: model::tracker::Confidence::Likely,
                        evidence: Some(format!(
                            "Recognised automatically: collected while you were in {area}, the only spot of its group there{at}. Flag {flag}"
                        )),
                    },
                    _ => MapEntry {
                        label,
                        detect: Some(b64_rule(flag)),
                        confidence: model::tracker::Confidence::Confirmed,
                        evidence: Some(format!("Identified by you in the tracker{at}: flag {flag}")),
                    },
                }
            } else {
                MapEntry {
                    label,
                    detect: Some(count_rule(&flags, i as f64 + 1.0)),
                    confidence: model::tracker::Confidence::Likely,
                    evidence: Some(format!(
                        "You identified these {} together; which flag is which is unknown, but all are collected",
                        items.len()
                    )),
                }
            };
            out.insert((*id).clone(), entry);
        }
    }

    let mut remaining: Vec<Pool> = Vec::new();
    for pool in &pools {
        let rows: Vec<String> = pool
            .rows
            .iter()
            .filter(|row| !learned_items.contains(row))
            .cloned()
            .collect();
        let flags: Vec<String> = pool
            .flags
            .iter()
            .filter(|flag| !learned_flags.contains(*flag) && !pinned.contains(*flag))
            .cloned()
            .collect();
        if rows.is_empty() {
            continue;
        }
        if rows.len() == 1 && flags.len() == 1 {
            if let Some(entry) = out.get_mut(&rows[0]) {
                entry.detect = Some(b64_rule(&flags[0]));
                entry.confidence = model::tracker::Confidence::Likely;
                entry.evidence = Some(format!(
                    "The last unidentified one in its group, so identified by elimination (flag {})",
                    flags[0]
                ));
            }
            continue;
        }
        for (i, id) in rows.iter().enumerate() {
            if let Some(entry) = out.get_mut(id) {
                entry.detect = Some(count_rule(&flags, i as f64 + 1.0));
            }
        }
        remaining.push(Pool {
            key: pool.key.clone(),
            flags,
            rows,
        });
    }
    (out, remaining)
}

pub fn find_identifications<F>(
    pools: &[Pool],
    new_flags: &BTreeSet<String>,
    describe: F,
    here: Option<&[String]>,
) -> Identifications
where
    F: Fn(&str) -> Desc,
{
    let mut ask: Vec<IdentifyRequest> = Vec::new();
    let mut auto: Vec<LearnedGroup> = Vec::new();
    for pool in pools {
        let fresh: Vec<String> = pool
            .flags
            .iter()
            .filter(|flag| new_flags.contains(*flag))
            .cloned()
            .collect();
        if fresh.is_empty() {
            continue;
        }
        if fresh.len() >= pool.rows.len() {
            auto.push(LearnedGroup {
                flags: fresh.iter().take(pool.rows.len()).cloned().collect(),
                items: pool.rows.clone(),
                at: None,
                area: None,
            });
            continue;
        }
        let mut candidates: Vec<(String, Desc)> = pool
            .rows
            .iter()
            .map(|id| (id.clone(), describe(id)))
            .collect();
        let mut others: Vec<(String, Desc)> = Vec::new();
        let mut narrowed_to: Option<String> = None;
        if let Some(here) = here.filter(|regions| !regions.is_empty()) {
            let local: Vec<(String, Desc)> = candidates
                .iter()
                .filter(|(_, desc)| {
                    desc.chapter
                        .as_deref()
                        .is_some_and(|chapter| here.iter().any(|region| region == chapter))
                })
                .cloned()
                .collect();
            if local.len() >= fresh.len() && local.len() < candidates.len() {
                others = candidates
                    .iter()
                    .filter(|candidate| !local.iter().any(|kept| kept.0 == candidate.0))
                    .cloned()
                    .collect();
                candidates = local;
                narrowed_to = Some(unique_strings(
                    candidates
                        .iter()
                        .filter_map(|(_, desc)| desc.chapter.clone()),
                ));
            }
        }
        if let Some(area) = narrowed_to {
            if fresh.len() >= candidates.len() {
                auto.push(LearnedGroup {
                    flags: fresh.iter().take(candidates.len()).cloned().collect(),
                    items: candidates
                        .iter()
                        .map(|candidate| candidate.0.clone())
                        .collect(),
                    at: None,
                    area: Some(area),
                });
                continue;
            }
        }
        let areas = unique_strings(
            candidates
                .iter()
                .filter_map(|(_, desc)| desc.chapter.clone()),
        );
        let mut sorted = fresh.clone();
        sorted.sort();
        let pick = |candidate: &(String, Desc)| IdentifyCandidate {
            id: candidate.0.clone(),
            number: candidate.1.number,
            name: candidate.1.name.clone(),
        };
        ask.push(IdentifyRequest {
            id: sorted.join(","),
            category_label: candidates[0].1.category.clone(),
            area: areas,
            pick: fresh.len() as f64,
            flags: fresh,
            candidates: candidates.iter().map(pick).collect(),
            others: if others.is_empty() {
                None
            } else {
                Some(others.iter().map(pick).collect())
            },
            at: None,
        });
    }
    Identifications { ask, auto }
}

fn unique_strings(values: impl Iterator<Item = String>) -> String {
    let mut seen: Vec<String> = Vec::new();
    for value in values {
        if !seen.contains(&value) {
            seen.push(value);
        }
    }
    seen.join(" / ")
}
