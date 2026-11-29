use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};

use gamedata::detect::{evaluate, key_of, read_value, Rule, State};
use gamedata::parser::{GameDataFile, Value};
use model::tracker::{Age, ItemLogic};
use serde::Deserialize;

use crate::checklist::ChecklistFile;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogicFile {
    pub start: StartRegions,
    pub can_be_adult: String,
    pub items: HashMap<String, Rule>,
    pub numbers: HashMap<String, NumberDef>,
    pub macros: HashMap<String, String>,
    pub region_aliases: HashMap<String, String>,
    pub regions: HashMap<String, Region>,
    pub warps: Vec<Warp>,
    pub locations: HashMap<String, LogicLocation>,
    #[serde(default)]
    pub category_needs: Option<HashMap<String, String>>,
    #[serde(default)]
    pub progressive: Option<HashMap<String, ProgressiveFamily>>,
    #[serde(default)]
    pub labels: Option<HashMap<String, String>>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct StartRegions {
    pub child: String,
    pub adult: String,
}

impl StartRegions {
    fn region(&self, age: Age) -> &str {
        match age {
            Age::Child => &self.child,
            Age::Adult => &self.adult,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct NumberDef {
    pub name: String,
    #[serde(default)]
    pub scale: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Region {
    pub exits: HashMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Warp {
    pub to: String,
    pub needs: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct LogicLocation {
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default)]
    pub age: Option<Age>,
    #[serde(default)]
    pub needs: Option<String>,
    #[serde(default)]
    pub night: Option<bool>,
    #[serde(default)]
    pub unsure: Option<bool>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ProgressiveFamily {
    pub rows: Vec<String>,
    pub have: Vec<String>,
    pub sources: Vec<ProgressiveSource>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ProgressiveSource {
    pub name: String,
    pub region: String,
    #[serde(default)]
    pub age: Option<Age>,
    #[serde(default)]
    pub needs: Option<String>,
    #[serde(default)]
    pub night: Option<bool>,
    #[serde(default)]
    pub unsure: Option<bool>,
    #[serde(default)]
    pub done: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    And(Vec<Expr>),
    Or(Vec<Expr>),
    Atom(String),
    Num { name: String, min: f64 },
    Const(bool),
}

pub fn parse_expr(src: &str) -> Result<Expr, String> {
    let tokens = tokenize(src);
    let mut parser = Parser {
        tokens: &tokens,
        i: 0,
        src,
    };
    let expr = parser.parse_or()?;
    if parser.i != tokens.len() {
        return Err(format!("Unexpected \"{}\" in \"{src}\"", tokens[parser.i]));
    }
    Ok(expr)
}

fn tokenize(src: &str) -> Vec<String> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '(' || c == ')' {
            out.push(c.to_string());
            i += 1;
            continue;
        }
        if is_word_char(c) {
            let start = i;
            while i < chars.len() && is_word_char(chars[i]) {
                i += 1;
            }
            let mut word: String = chars[start..i].iter().collect();
            if i + 1 < chars.len() && chars[i] == '>' && chars[i + 1] == '=' {
                let mut j = i + 2;
                if j < chars.len() && chars[j].is_ascii_digit() {
                    while j < chars.len() && chars[j].is_ascii_digit() {
                        j += 1;
                    }
                    word.extend(&chars[i..j]);
                    i = j;
                }
            }
            out.push(word);
            continue;
        }
        i += 1;
    }
    out
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '\'' || c == '.'
}

struct Parser<'a> {
    tokens: &'a [String],
    i: usize,
    src: &'a str,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&str> {
        self.tokens.get(self.i).map(String::as_str)
    }

    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut args = vec![self.parse_and()?];
        while self.peek().is_some_and(|t| t.eq_ignore_ascii_case("or")) {
            self.i += 1;
            args.push(self.parse_and()?);
        }
        Ok(if args.len() == 1 {
            args.remove(0)
        } else {
            Expr::Or(args)
        })
    }

    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut args = vec![self.parse_atom()?];
        while self.peek().is_some_and(|t| t.eq_ignore_ascii_case("and")) {
            self.i += 1;
            args.push(self.parse_atom()?);
        }
        Ok(if args.len() == 1 {
            args.remove(0)
        } else {
            Expr::And(args)
        })
    }

    fn parse_atom(&mut self) -> Result<Expr, String> {
        let Some(token) = self.tokens.get(self.i).cloned() else {
            self.i += 1;
            return Err(format!("Unexpected end of \"{}\"", self.src));
        };
        self.i += 1;
        if token == "(" {
            let expr = self.parse_or()?;
            let closed = self.tokens.get(self.i).is_some_and(|t| t == ")");
            self.i += 1;
            if !closed {
                return Err(format!("Missing ) in \"{}\"", self.src));
            }
            return Ok(expr);
        }
        if token == "true" {
            return Ok(Expr::Const(true));
        }
        if token == "false" {
            return Ok(Expr::Const(false));
        }
        if let Some((name, min)) = split_num(&token) {
            return Ok(Expr::Num { name, min });
        }
        Ok(Expr::Atom(token))
    }
}

fn split_num(token: &str) -> Option<(String, f64)> {
    let at = token.rfind(">=")?;
    if at == 0 {
        return None;
    }
    let digits = &token[at + 2..];
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let min = digits.parse::<f64>().ok()?;
    Some((token[..at].to_string(), min))
}

pub struct Logic<'a> {
    data: &'a LogicFile,
    save: &'a GameDataFile,
    have_cache: RefCell<HashMap<String, bool>>,
    num_cache: RefCell<HashMap<String, f64>>,
    macro_stack: RefCell<HashSet<String>>,
}

impl<'a> Logic<'a> {
    pub fn new(data: &'a LogicFile, save: &'a GameDataFile) -> Self {
        Self {
            data,
            save,
            have_cache: RefCell::new(HashMap::new()),
            num_cache: RefCell::new(HashMap::new()),
            macro_stack: RefCell::new(HashSet::new()),
        }
    }

    fn have(&self, name: &str) -> Result<bool, String> {
        if let Some(value) = self.have_cache.borrow().get(name) {
            return Ok(*value);
        }
        let Some(rule) = self.data.items.get(name) else {
            return Err(format!("Unknown logic name \"{name}\""));
        };
        let value = matches!(evaluate(rule, self.save), State::Yes);
        self.have_cache.borrow_mut().insert(name.to_string(), value);
        Ok(value)
    }

    fn num(&self, name: &str) -> Result<f64, String> {
        if let Some(value) = self.num_cache.borrow().get(name) {
            return Ok(*value);
        }
        let Some(def) = self.data.numbers.get(name) else {
            return Err(format!("Unknown number \"{name}\""));
        };
        let raw = key_of(Some(&def.name), None).and_then(|key| read_value(self.save, key, None));
        let value = match raw {
            Some(Value::Int(raw)) => *raw as f64,
            Some(Value::UInt(raw)) => *raw as f64,
            Some(Value::Float(raw)) => *raw as f64,
            _ => 0.0,
        } * def.scale.unwrap_or(1.0);
        self.num_cache.borrow_mut().insert(name.to_string(), value);
        Ok(value)
    }

    pub fn test(
        &self,
        src: Option<&str>,
        age: Age,
        mut missing: Option<&mut Vec<String>>,
    ) -> Result<bool, String> {
        let Some(src) = src else {
            return Ok(true);
        };
        if src.is_empty() {
            return Ok(true);
        }
        let expr = parse_expr(src)?;
        self.run(&expr, age, &mut missing)
    }

    fn run(
        &self,
        expr: &Expr,
        age: Age,
        missing: &mut Option<&mut Vec<String>>,
    ) -> Result<bool, String> {
        match expr {
            Expr::Const(value) => Ok(*value),
            Expr::Num { name, min } => {
                let ok = self.num(name)? >= *min;
                if !ok {
                    if let Some(sink) = missing.as_deref_mut() {
                        push_unique(sink, format!("{name} {min}"));
                    }
                }
                Ok(ok)
            }
            Expr::And(args) => {
                let mut ok = true;
                for arg in args {
                    if !self.run(arg, age, missing)? {
                        ok = false;
                    }
                }
                Ok(ok)
            }
            Expr::Or(args) => {
                let mut sub = Vec::new();
                for arg in args {
                    if self.run(arg, age, &mut Some(&mut sub))? {
                        return Ok(true);
                    }
                }
                if let Some(sink) = missing {
                    let mut alts = Vec::new();
                    for arg in args {
                        let mut alt = Vec::new();
                        self.run(arg, age, &mut Some(&mut alt))?;
                        alts.push(alt);
                    }
                    alts.sort_by_key(Vec::len);
                    if let Some(first) = alts.first() {
                        for item in first {
                            push_unique(sink, item.clone());
                        }
                    }
                }
                Ok(false)
            }
            Expr::Atom(name) => {
                if name == "child" || name == "adult" {
                    let ok = name == age_name(age);
                    if !ok {
                        if let Some(sink) = missing {
                            push_unique(sink, name.clone());
                        }
                    }
                    return Ok(ok);
                }
                if let Some(macro_src) = self.data.macros.get(name) {
                    if self.macro_stack.borrow().contains(name) {
                        return Err(format!("Macro loop at \"{name}\""));
                    }
                    self.macro_stack.borrow_mut().insert(name.clone());
                    let result =
                        parse_expr(macro_src).and_then(|expr| self.run(&expr, age, &mut None));
                    self.macro_stack.borrow_mut().remove(name);
                    let ok = result?;
                    if !ok {
                        if let Some(sink) = missing {
                            push_unique(sink, name.clone());
                        }
                    }
                    return Ok(ok);
                }
                let ok = self.have(name)?;
                if !ok {
                    if let Some(sink) = missing {
                        push_unique(sink, name.clone());
                    }
                }
                Ok(ok)
            }
        }
    }

    pub fn can_be_adult(&self) -> Result<bool, String> {
        self.test(Some(&self.data.can_be_adult), Age::Adult, None)
    }

    pub fn reachable(&self, age: Age) -> Result<HashSet<String>, String> {
        let mut seen = HashSet::new();
        if age == Age::Adult && !self.can_be_adult()? {
            return Ok(seen);
        }
        let mut queue: VecDeque<String> = VecDeque::new();
        queue.push_back(self.data.start.region(age).to_string());
        for warp in &self.data.warps {
            if self.test(Some(&warp.needs), age, None)? {
                queue.push_back(warp.to.clone());
            }
        }
        while let Some(region) = queue.pop_front() {
            if !seen.insert(region.clone()) {
                continue;
            }
            let Some(def) = self.data.regions.get(&region) else {
                continue;
            };
            for (to, needs) in &def.exits {
                if !seen.contains(to) && self.test(Some(needs), age, None)? {
                    queue.push_back(to.clone());
                }
            }
        }
        Ok(seen)
    }

    pub fn resolve_region(&self, name: Option<&str>) -> Option<String> {
        let name = name?;
        if name.is_empty() {
            return None;
        }
        if self.data.regions.contains_key(name) {
            return Some(name.to_string());
        }
        self.data.region_aliases.get(name).cloned()
    }
}

fn age_name(age: Age) -> &'static str {
    match age {
        Age::Child => "child",
        Age::Adult => "adult",
    }
}

fn push_unique(items: &mut Vec<String>, value: String) {
    if !items.contains(&value) {
        items.push(value);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RowRef {
    pub id: String,
    pub key: String,
    pub chapter: Option<String>,
}

pub fn row_key(category_id: &str, number: f64) -> String {
    format!("{category_id}#{number}")
}

pub fn rows_of(checklist: &ChecklistFile) -> Vec<RowRef> {
    let mut rows = Vec::new();
    for category in &checklist.categories {
        for item in &category.items {
            rows.push(RowRef {
                id: item.id.clone(),
                key: row_key(&category.id, item.number),
                chapter: item.chapter.clone(),
            });
        }
    }
    rows
}

struct Reach {
    child: HashSet<String>,
    adult: HashSet<String>,
}

impl Reach {
    fn of(&self, age: Age) -> &HashSet<String> {
        match age {
            Age::Child => &self.child,
            Age::Adult => &self.adult,
        }
    }
}

pub fn evaluate_logic(
    data: &LogicFile,
    save: &GameDataFile,
    rows: &[RowRef],
) -> Result<HashMap<String, ItemLogic>, String> {
    let logic = Logic::new(data, save);
    let adult_ok = logic.can_be_adult()?;
    let reach = Reach {
        child: logic.reachable(Age::Child)?,
        adult: logic.reachable(Age::Adult)?,
    };
    let families = progressive_status(data, &logic, &reach, adult_ok)?;
    let mut out = HashMap::new();
    for row in rows {
        if let Some(status) = families.get(&row.key) {
            out.insert(row.id.clone(), status.clone());
            continue;
        }
        let Some(loc) = data.locations.get(&row.key) else {
            continue;
        };
        let own = loc.region.as_deref().or(row.chapter.as_deref());
        let region = logic
            .resolve_region(own)
            .or_else(|| loc.region.clone())
            .or_else(|| row.chapter.clone())
            .unwrap_or_else(|| "?".to_string());
        let mut ages = Vec::new();
        let mut missing = Vec::new();
        let needs = location_needs(data, &row.key);
        for age in [Age::Child, Age::Adult] {
            if loc.age.is_some_and(|only| only != age) {
                continue;
            }
            if age == Age::Adult && !adult_ok {
                push_unique(
                    &mut missing,
                    "Master Sword (to travel to adult)".to_string(),
                );
                continue;
            }
            if !reach.of(age).contains(&region) {
                push_unique(&mut missing, format!("reach {region} as {}", age_name(age)));
                continue;
            }
            let mut unmet = Vec::new();
            if logic.test(needs.as_deref(), age, Some(&mut unmet))? {
                ages.push(age);
            } else {
                for item in unmet {
                    push_unique(&mut missing, item);
                }
            }
        }
        let missing = if ages.is_empty() {
            labelled(data, &missing)
        } else {
            Vec::new()
        };
        out.insert(
            row.id.clone(),
            ItemLogic {
                ages,
                region,
                needs,
                night: loc.night,
                unsure: loc.unsure,
                note: loc.note.clone(),
                missing,
            },
        );
    }
    Ok(out)
}

fn progressive_status(
    data: &LogicFile,
    logic: &Logic,
    reach: &Reach,
    adult_ok: bool,
) -> Result<HashMap<String, ItemLogic>, String> {
    let mut out = HashMap::new();
    let Some(progressive) = &data.progressive else {
        return Ok(out);
    };
    for family in progressive.values() {
        let mut owned = 0usize;
        for have in &family.have {
            if logic.test(Some(have), Age::Child, None)? {
                owned += 1;
            }
        }
        let mut unknown = Vec::new();
        for source in &family.sources {
            let used = known_flag(source.done.as_deref())
                && logic.test(source.done.as_deref(), Age::Child, None)?;
            if !used {
                unknown.push(source);
            }
        }
        let known_sources = family.sources.len() - unknown.len();
        let used_unknown = owned.saturating_sub(known_sources);
        let places = family
            .sources
            .iter()
            .map(|source| source.name.as_str())
            .collect::<Vec<_>>()
            .join(" or ");
        for (tier, key) in family.rows.iter().enumerate() {
            let mut ages = Vec::new();
            let mut missing = Vec::new();
            let mut open: Vec<&ProgressiveSource> = Vec::new();
            if tier > owned {
                push_unique(&mut missing, format!("the {} upgrade", ordinal(tier)));
            } else if tier == owned {
                for age in [Age::Child, Age::Adult] {
                    if age == Age::Adult && !adult_ok {
                        push_unique(
                            &mut missing,
                            "Master Sword (to travel to adult)".to_string(),
                        );
                        continue;
                    }
                    let mut here: Vec<&ProgressiveSource> = Vec::new();
                    for source in &unknown {
                        if source.age.is_some_and(|only| only != age) {
                            continue;
                        }
                        let region = logic
                            .resolve_region(Some(&source.region))
                            .unwrap_or_else(|| source.region.clone());
                        if !reach.of(age).contains(&region) {
                            push_unique(
                                &mut missing,
                                format!("reach {region} as {}", age_name(age)),
                            );
                            continue;
                        }
                        let mut unmet = Vec::new();
                        let needs = location_needs_of(data, key, source.needs.as_deref());
                        if logic.test(needs.as_deref(), age, Some(&mut unmet))? {
                            here.push(source);
                        } else {
                            for item in unmet {
                                push_unique(&mut missing, item);
                            }
                        }
                    }
                    let fresh = here
                        .iter()
                        .filter(|source| !known_flag(source.done.as_deref()))
                        .count();
                    let flagged = here.iter().any(|source| known_flag(source.done.as_deref()));
                    if fresh > used_unknown || flagged {
                        ages.push(age);
                        open.extend(here);
                    }
                }
            }
            let Some(first) = open.first().copied().or_else(|| family.sources.first()) else {
                continue;
            };
            let region = logic
                .resolve_region(Some(&first.region))
                .unwrap_or_else(|| first.region.clone());
            let unsure = family
                .sources
                .iter()
                .any(|source| source.unsure == Some(true))
                .then_some(true);
            let missing = if ages.is_empty() {
                labelled(data, &missing)
            } else {
                Vec::new()
            };
            out.insert(
                key.clone(),
                ItemLogic {
                    ages,
                    region,
                    needs: first.needs.clone(),
                    night: first.night,
                    unsure,
                    note: Some(format!(
                        "Comes from {places}, whichever you do first; the other gives the next one."
                    )),
                    missing,
                },
            );
        }
    }
    Ok(out)
}

fn known_flag(done: Option<&str>) -> bool {
    done.is_some_and(|done| !done.is_empty())
}

fn ordinal(n: usize) -> String {
    match n {
        1 => "first".to_string(),
        2 => "second".to_string(),
        3 => "third".to_string(),
        4 => "fourth".to_string(),
        _ => format!("#{n}"),
    }
}

pub fn location_needs(data: &LogicFile, key: &str) -> Option<String> {
    let own = data.locations.get(key).and_then(|loc| loc.needs.as_deref());
    location_needs_of(data, key, own)
}

fn location_needs_of(data: &LogicFile, key: &str, own: Option<&str>) -> Option<String> {
    let category = key.split('#').next().unwrap_or(key);
    let cat = data
        .category_needs
        .as_ref()
        .and_then(|needs| needs.get(category));
    combine(cat.map(String::as_str), own)
}

fn combine(cat: Option<&str>, own: Option<&str>) -> Option<String> {
    let cat = cat.filter(|value| !value.is_empty());
    let own = own.filter(|value| !value.is_empty());
    match (cat, own) {
        (Some(cat), Some(own)) => Some(format!("({cat}) and ({own})")),
        (Some(cat), None) => Some(cat.to_string()),
        (None, Some(own)) => Some(own.to_string()),
        (None, None) => None,
    }
}

fn labelled(data: &LogicFile, missing: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for item in missing {
        push_unique(&mut out, missing_label(data, item));
    }
    out
}

pub fn missing_label(data: &LogicFile, missing: &str) -> String {
    if let Some(label) = data.labels.as_ref().and_then(|labels| labels.get(missing)) {
        if !label.is_empty() {
            return label.clone();
        }
    }
    if let Some((name, amount)) = split_amount(missing) {
        if let Some(label) = data.labels.as_ref().and_then(|labels| labels.get(&name)) {
            if label.contains("{n}") {
                return label.replacen("{n}", &amount, 1);
            }
        }
    }
    missing.to_string()
}

fn split_amount(missing: &str) -> Option<(String, String)> {
    let (name, amount) = missing.split_once(' ')?;
    if name.is_empty()
        || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        || amount.is_empty()
        || !amount.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    Some((name.to_string(), amount.to_string()))
}

pub fn requirement_labels(data: Option<&LogicFile>, needs: Option<&str>) -> Vec<String> {
    let Some(data) = data else {
        return Vec::new();
    };
    let Some(needs) = needs else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (name, amount) in need_tokens(needs) {
        if matches!(
            name.as_str(),
            "and" | "or" | "not" | "child" | "adult" | "true" | "false"
        ) {
            continue;
        }
        let label = match &amount {
            Some(amount) => Some(missing_label(data, &format!("{name} {amount}"))),
            None => data
                .labels
                .as_ref()
                .and_then(|labels| labels.get(&name))
                .cloned()
                .or_else(|| data.items.contains_key(&name).then(|| spaced(&name))),
        };
        let Some(label) = label else {
            continue;
        };
        if label.is_empty() {
            continue;
        }
        let guard = match &amount {
            Some(amount) => format!("{name} {amount}"),
            None => format!("{name} undefined"),
        };
        if label != guard && !out.contains(&label) {
            out.push(label);
        }
    }
    out
}

fn need_tokens(needs: &str) -> Vec<(String, Option<String>)> {
    let chars: Vec<char> = needs.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !(chars[i].is_ascii_alphabetic() || chars[i] == '_') {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
            i += 1;
        }
        let name: String = chars[start..i].iter().collect();
        let mut j = i;
        while j < chars.len() && chars[j].is_whitespace() {
            j += 1;
        }
        let mut amount = None;
        if j + 1 < chars.len() && chars[j] == '>' && chars[j + 1] == '=' {
            let mut k = j + 2;
            while k < chars.len() && chars[k].is_whitespace() {
                k += 1;
            }
            let digits = k;
            while k < chars.len() && chars[k].is_ascii_digit() {
                k += 1;
            }
            if k > digits {
                amount = Some(chars[digits..k].iter().collect::<String>());
                i = k;
            }
        }
        out.push((name, amount));
    }
    out
}

fn spaced(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (index, c) in chars.iter().enumerate() {
        if c.is_ascii_uppercase() {
            if index > 0 && chars[index - 1].is_ascii_lowercase() {
                out.push(' ');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(*c);
        }
    }
    out
}

pub fn lint_logic(data: &LogicFile, row_keys: &HashSet<String>) -> Vec<String> {
    let mut errs = Vec::new();
    let mut known: HashSet<&str> = HashSet::new();
    for name in data.items.keys().chain(data.macros.keys()) {
        known.insert(name.as_str());
    }
    for name in ["child", "adult", "true", "false"] {
        known.insert(name);
    }
    for (name, src) in &data.macros {
        check(data, &known, Some(src), &format!("macro {name}"), &mut errs);
    }
    check(
        data,
        &known,
        Some(&data.can_be_adult),
        "canBeAdult",
        &mut errs,
    );
    for (region, def) in &data.regions {
        for (to, needs) in &def.exits {
            if !data.regions.contains_key(to) {
                errs.push(format!("region {region}: exit to unknown region \"{to}\""));
            }
            check(
                data,
                &known,
                Some(needs),
                &format!("{region} -> {to}"),
                &mut errs,
            );
        }
    }
    for warp in &data.warps {
        if !data.regions.contains_key(&warp.to) {
            errs.push(format!("warp to unknown region \"{}\"", warp.to));
        }
        check(
            data,
            &known,
            Some(&warp.needs),
            &format!("warp {}", warp.to),
            &mut errs,
        );
    }
    for start in [&data.start.child, &data.start.adult] {
        if !data.regions.contains_key(start) {
            errs.push(format!("start region \"{start}\" unknown"));
        }
    }
    for (key, loc) in &data.locations {
        if !row_keys.contains(key) {
            errs.push(format!("location {key}: no such checklist row"));
        }
        if let Some(region) = &loc.region {
            if !region.is_empty()
                && !data.regions.contains_key(region)
                && !data.region_aliases.contains_key(region)
            {
                errs.push(format!("location {key}: unknown region \"{region}\""));
            }
        }
        check(
            data,
            &known,
            loc.needs.as_deref(),
            &format!("location {key}"),
            &mut errs,
        );
    }
    if let Some(needs) = &data.category_needs {
        for (category, src) in needs {
            check(
                data,
                &known,
                Some(src),
                &format!("categoryNeeds {category}"),
                &mut errs,
            );
        }
    }
    if let Some(progressive) = &data.progressive {
        for (family, def) in progressive {
            if def.rows.len() != def.have.len() {
                errs.push(format!(
                    "progressive {family}: rows and have differ in length"
                ));
            }
            for key in &def.rows {
                if !row_keys.contains(key) {
                    errs.push(format!("progressive {family}: no such checklist row {key}"));
                }
            }
            for have in &def.have {
                check(
                    data,
                    &known,
                    Some(have),
                    &format!("progressive {family} have"),
                    &mut errs,
                );
            }
            for source in &def.sources {
                if !data.regions.contains_key(&source.region)
                    && !data.region_aliases.contains_key(&source.region)
                {
                    errs.push(format!(
                        "progressive {family}: unknown region \"{}\"",
                        source.region
                    ));
                }
                check(
                    data,
                    &known,
                    source.needs.as_deref(),
                    &format!("progressive {family} {}", source.name),
                    &mut errs,
                );
                check(
                    data,
                    &known,
                    source.done.as_deref(),
                    &format!("progressive {family} {} done", source.name),
                    &mut errs,
                );
            }
        }
    }
    for (alias, region) in &data.region_aliases {
        if !data.regions.contains_key(region) {
            errs.push(format!("alias {alias} -> unknown region \"{region}\""));
        }
    }
    if let Some(labels) = &data.labels {
        for name in data
            .items
            .keys()
            .chain(data.numbers.keys())
            .chain(data.macros.keys())
        {
            if !labels.get(name).is_some_and(|label| !label.is_empty()) {
                errs.push(format!("no label for \"{name}\""));
            }
        }
    }
    errs
}

fn check(
    data: &LogicFile,
    known: &HashSet<&str>,
    src: Option<&str>,
    where_: &str,
    errs: &mut Vec<String>,
) {
    let Some(src) = src else {
        return;
    };
    if src.is_empty() {
        return;
    }
    match parse_expr(src) {
        Ok(expr) => walk(data, known, &expr, where_, errs),
        Err(message) => errs.push(format!("{where_}: {message}")),
    }
}

fn walk(
    data: &LogicFile,
    known: &HashSet<&str>,
    expr: &Expr,
    where_: &str,
    errs: &mut Vec<String>,
) {
    match expr {
        Expr::And(args) | Expr::Or(args) => {
            for arg in args {
                walk(data, known, arg, where_, errs);
            }
        }
        Expr::Atom(name) => {
            if !known.contains(name.as_str()) {
                errs.push(format!("{where_}: unknown name \"{name}\""));
            }
        }
        Expr::Num { name, .. } => {
            if !data.numbers.contains_key(name) {
                errs.push(format!("{where_}: unknown number \"{name}\""));
            }
        }
        Expr::Const(_) => {}
    }
}
