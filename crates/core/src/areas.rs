const ALIASES: &[(&str, &[&str])] = &[
    ("market", &["Hyrule Castle Town"]),
    ("timetemple", &["Hyrule Castle Town"]),
    (
        "hyrulecastle",
        &["Hyrule Castle", "Hyrule Castle (outside Ganon's Castle)"],
    ),
    ("hrlcastle", &["Hyrule Castle"]),
    (
        "hyrulefield",
        &["Hyrule Field", "Hyrule Field (near Gerudo Valley)"],
    ),
    (
        "hrlfield",
        &["Hyrule Field", "Hyrule Field (near Gerudo Valley)"],
    ),
    ("lostwood", &["Lost Woods"]),
    ("graveyard", &["Graveyard"]),
    ("deathmountain", &["Death Mountain Trail"]),
    ("mountaintrail", &["Death Mountain Trail"]),
    ("deathmountaincrater", &["Death Mountain Crater"]),
    ("deathmtcrater", &["Death Mountain Crater"]),
    (
        "lakehrl",
        &["Lake Hylia", "Lake Hylia (Lakeside Laboratory)"],
    ),
    (
        "lakehylia",
        &["Lake Hylia", "Lake Hylia (Lakeside Laboratory)"],
    ),
    ("zorariver", &["Zora's River"]),
    ("zoradomain", &["Zora's Domain"]),
    ("zorafountain", &["Zora's Fountain"]),
    ("hountedwasteland", &["Haunted Wasteland (Mirage Desert)"]),
    ("hauntedwasteland", &["Haunted Wasteland (Mirage Desert)"]),
    ("insidethedekutree", &["Great Deku Tree"]),
    ("insidejabujabubelly", &["Lord Jabu-Jabu's Belly"]),
    ("insideganoncastle", &["Ganon's Castle"]),
    ("ganoncastle", &["Ganon's Castle"]),
    ("dodongocavern", &["Dodongo's Cavern"]),
];

fn norm(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .filter(char::is_ascii_lowercase)
        .collect()
}

fn strip_age(s: &str) -> &str {
    ["_adult", "_child"]
        .iter()
        .find_map(|suffix| {
            let tail = s.get(s.len().checked_sub(suffix.len())?..)?;
            tail.eq_ignore_ascii_case(suffix)
                .then(|| &s[..s.len() - suffix.len()])
        })
        .unwrap_or(s)
}

fn strip_parens(s: &str) -> String {
    match (s.find('('), s.rfind(')')) {
        (Some(open), Some(close)) if close > open => {
            format!("{}{}", &s[..open], &s[close + 1..])
        }
        _ => s.to_string(),
    }
}

pub fn regions_for_area(area: Option<&str>, all_regions: &[String]) -> Vec<String> {
    let Some(area) = area else {
        return Vec::new();
    };
    let base = area.rsplit('/').next().unwrap_or(area);
    let key = norm(strip_age(base));
    if key.is_empty() {
        return Vec::new();
    }
    if let Some((_, regions)) = ALIASES.iter().find(|(name, _)| *name == key) {
        return regions.iter().map(|region| (*region).to_string()).collect();
    }
    all_regions
        .iter()
        .filter(|region| {
            let name = norm(&strip_parens(region));
            name == key || name.starts_with(&key) || key.starts_with(&name)
        })
        .cloned()
        .collect()
}

pub fn pretty_area(s: &str) -> String {
    let (base, suffix) = ["_Adult", "_Child"]
        .iter()
        .find_map(|suffix| {
            s.strip_suffix(suffix)
                .map(|base| (base, suffix.get(1..).unwrap_or_default()))
        })
        .unwrap_or((s, ""));
    let mut out = String::with_capacity(base.len() + 8);
    let mut previous: Option<char> = None;
    for ch in base.chars() {
        if previous.is_some_and(|p| p.is_ascii_lowercase()) && ch.is_ascii_uppercase() {
            out.push(' ');
        }
        out.push(if ch == '_' { ' ' } else { ch });
        previous = Some(ch);
    }
    let base = out.trim();
    if suffix.is_empty() {
        base.to_string()
    } else {
        format!("{base} ({})", suffix.to_lowercase())
    }
}

pub fn area_from(stage: &str, list: &[String]) -> String {
    let mut inner = list
        .iter()
        .skip(1)
        .filter(|entry| !entry.is_empty() && !entry.starts_with("\\0"));
    match inner.next_back() {
        Some(place) => format!("{stage}/{place}"),
        None => stage.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{area_from, pretty_area, regions_for_area};

    fn regions(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_string()).collect()
    }

    #[test]
    fn an_alias_area_maps_to_the_checklist_regions_that_cover_it() {
        let all = regions(&["Hyrule Castle Town", "Lake Hylia"]);
        assert_eq!(
            regions_for_area(Some("Market/Market_Child"), &all),
            ["Hyrule Castle Town"]
        );
        assert_eq!(
            regions_for_area(Some("HyruleField_Adult/LakeHylia"), &all),
            ["Lake Hylia", "Lake Hylia (Lakeside Laboratory)"]
        );
    }

    #[test]
    fn an_unlisted_area_matches_regions_by_prefix() {
        let all = regions(&["Zora's Fountain", "Zora's Domain"]);
        assert_eq!(
            regions_for_area(Some("ZoraFountain/ZoraFountain_Child"), &all),
            ["Zora's Fountain"]
        );
        let all = regions(&["Kakariko", "Kakariko Village"]);
        assert_eq!(
            regions_for_area(Some("Kakariko"), &all),
            ["Kakariko", "Kakariko Village"]
        );
        let all = regions(&["Hyrule Castle (outside Ganon's Castle)"]);
        assert_eq!(regions_for_area(Some("HrlCastle"), &all), ["Hyrule Castle"]);
    }

    #[test]
    fn nothing_left_after_normalizing_matches_no_region() {
        let all = regions(&["Hyrule Castle Town"]);
        assert!(regions_for_area(Some("_Child"), &all).is_empty());
        assert!(regions_for_area(None, &all).is_empty());
    }

    #[test]
    fn a_prettied_area_splits_camel_case_and_carries_the_age() {
        assert_eq!(pretty_area("Market_Child"), "Market (child)");
        assert_eq!(pretty_area("HyruleField"), "Hyrule Field");
        assert_eq!(pretty_area("LakeHylia_Adult"), "Lake Hylia (adult)");
    }

    #[test]
    fn the_location_list_names_the_place_inside_the_stage() {
        let list = regions(&["ignored", "\\0cleared", "Kakariko", "LakeHylia"]);
        assert_eq!(
            area_from("HyruleField_Adult", &list),
            "HyruleField_Adult/LakeHylia"
        );
        assert_eq!(area_from("HyruleField_Adult", &[]), "HyruleField_Adult");
        assert_eq!(
            area_from("Market", &regions(&["Market", "\\0cleared"])),
            "Market"
        );
    }
}
