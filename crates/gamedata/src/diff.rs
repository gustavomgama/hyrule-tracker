use crate::parser::{GameDataFile, TypeName, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
    Hash(u32),
    Bool64(u64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub key: Key,
    pub ty: TypeName,
    pub old: Option<Value>,
    pub new: Option<Value>,
    pub indices: Option<Vec<usize>>,
}

pub fn value_equals(a: Option<&Value>, b: Option<&Value>) -> bool {
    a == b
}

pub fn diff_game_data(a: &GameDataFile, b: &GameDataFile) -> Vec<Change> {
    let mut out = Vec::new();
    let mut keys: Vec<u32> = a.entries().map(|entry| entry.hash).collect();
    keys.extend(
        b.entries()
            .filter(|entry| a.entry(entry.hash).is_none())
            .map(|entry| entry.hash),
    );
    for hash in keys {
        let ea = a.entry(hash);
        let eb = b.entry(hash);
        if let (Some(ea), Some(eb)) = (ea, eb) {
            if value_equals(Some(&ea.value), Some(&eb.value)) {
                continue;
            }
        }
        let ty = eb.or(ea).map(|entry| entry.ty).expect("entry in one file");
        let mut change = Change {
            key: Key::Hash(hash),
            ty,
            old: ea.map(|entry| entry.value.clone()),
            new: eb.map(|entry| entry.value.clone()),
            indices: None,
        };
        if let (Some(Value::List(x)), Some(Value::List(y))) =
            (ea.map(|entry| &entry.value), eb.map(|entry| &entry.value))
        {
            change.indices = Some(
                (0..x.len().max(y.len()))
                    .filter(|&i| !value_equals(x.get(i), y.get(i)))
                    .collect(),
            );
        }
        out.push(change);
    }
    for key in &a.bool64 {
        if !b.bool64.contains(key) {
            out.push(bool64_change(*key, true));
        }
    }
    for key in &b.bool64 {
        if !a.bool64.contains(key) {
            out.push(bool64_change(*key, false));
        }
    }
    out
}

fn bool64_change(key: u64, old: bool) -> Change {
    Change {
        key: Key::Bool64(key),
        ty: TypeName::Bool64bitKey,
        old: Some(Value::Bool(old)),
        new: Some(Value::Bool(!old)),
        indices: None,
    }
}
