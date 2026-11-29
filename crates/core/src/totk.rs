use std::collections::{BTreeMap, HashMap};

use gamedata::crc32::crc32_str;
use gamedata::murmur3::murmur3_str;
use gamedata::parser::{GameDataFile, TypeName, Value};
use model::totk::{
    BotwProgress, HashKey, IslandData, IslandMark, IslandObjective, IslandRule, TotkProgress,
    WorldItem, WorldLayer, WorldPlayer, WorldProgress,
};

const NOT_TOTK_PROGRESS: &str = "Not a Tears of the Kingdom progress save";
const INCOMPLETE_TOTK: &str = "Incomplete or unsupported Tears of the Kingdom save";
const INVALID_BOTW: &str = "Invalid Breath of the Wild save";
const INVALID_BOTW_HEADER: &str = "Invalid Breath of the Wild save header";
const UNKNOWN_BOTW_HEADER: &str = "Unknown Breath of the Wild save header";
const NOT_GAME_DATA: &str = "This is not game_data.sav";

const TESTED_TOTK_VERSION: u32 = 0x0047_e0f4;
const SHRINE_STATES: [&str; 5] = ["Hidden", "Appear", "Open", "Enter", "Clear"];
const OPEN_SHRINE_STATES: [&str; 2] = ["Open", "Enter"];
const CLOSED_QUEST_STATES: [&str; 2] = ["NotReady", "Ready"];
const QUEST_CATEGORIES: [&str; 5] = [
    "main-quest",
    "adventure",
    "shrine-quest",
    "quest",
    "dlc-quest",
];

const WORLD_BOUNDS: [f64; 4] = [-5500.0, 5500.0, -4250.0, 4250.0];

const FIRST_STEPS: [(&str, &[&str]); 10] = [
    (
        "HyruleCastleIncident",
        &[
            "ToLand",
            "EventLightSpot",
            "EventLightSpot2",
            "EventLightSpot3",
            "EventLightSpot4",
            "EventLightSpot5",
            "UnderSurveyOfFourVillages",
            "ResearchCastle",
            "DefeatBlackZelda",
            "ReturnBCAfterBlackZelda",
            "UnderFindTheFifthSage",
        ],
    ),
    (
        "SageOfWind",
        &[
            "GoToHebra",
            "GoDungeon",
            "CheckTerminal",
            "DungeonStart",
            "BossBattle",
            "DefeatBoss",
            "TouchSecretStone",
            "Finish",
        ],
    ),
    (
        "SageOfFire",
        &[
            "GoEntranceDungeon",
            "GoDungeon",
            "Dungeon",
            "StartBossBattle",
            "DefeatBoss",
            "TouchSecretStone",
            "Finale",
        ],
    ),
    (
        "SageOfZora",
        &[
            "GoToDungeonStart",
            "TryOneTank",
            "GoToBossArea",
            "DefeatBoss",
            "TouchSecretStone",
            "Finish",
        ],
    ),
    (
        "SageOfGerudo",
        &[
            "DefenseEnd",
            "DungeonSearch",
            "DungeonFind",
            "DungeonStart",
            "DungeonBossDead",
            "DungeonEnd",
        ],
    ),
    ("GetCamera", &["TakePicture", "ReturnBaseCamp"]),
    ("DeepHoleSurvey2", &["Report", "Buield"]),
    (
        "SageOfSoul",
        &[
            "CarryHead_CheckPoint04",
            "Collected_AllParts",
            "GolemAppearance",
            "LightSpotOn",
            "Dungeon_DuringDungeonCapture",
            "Dungeon_Entrance",
            "Dungeon_BeforeBossBattle",
            "Dungeon_DefeatedBoss",
        ],
    ),
    (
        "DefeatGanondorf",
        &[
            "DefeatMonsterArmy",
            "DefeatGanon1",
            "DefeatGanon2",
            "DefeatBlackDragon",
        ],
    ),
    ("ZonauReliefSearch", &["Step1"]),
];

const BOTW_FIRST_STEPS: [&str; 6] = [
    "FirstTower",
    "Find_Impa",
    "Water_Relic",
    "Fire_Relic",
    "Wind_Relic",
    "Electric_Relic",
];

const BOTW_VERSIONS: [u32; 11] = [
    0x24e2, 0x24ee, 0x2588, 0x29c0, 0x2a46, 0x3ef8, 0x3ef9, 0x471a, 0x471b, 0x471e, 0x4730,
];

fn any_hash(states: &[&str], value: u32) -> bool {
    states.iter().any(|state| murmur3_str(state) == value)
}

fn key_hash(key: &HashKey) -> u32 {
    match key {
        HashKey::Hash(value) => *value,
        HashKey::Name(name) => murmur3_str(name),
    }
}

fn rule_matches(data: &GameDataFile, rule: &IslandRule) -> Option<bool> {
    let field = data.entry(key_hash(&rule.key))?;
    if let Some(values) = &rule.values {
        return match (&field.ty, &field.value) {
            (TypeName::Enum, Value::UInt(value)) => {
                Some(values.iter().any(|name| murmur3_str(name) == *value))
            }
            _ => None,
        };
    }
    match (&field.ty, &field.value) {
        (TypeName::Bool, Value::Bool(value)) => Some(*value),
        _ => None,
    }
}

fn shrine_format_ok(data: &GameDataFile, shrine: &IslandObjective) -> bool {
    let (Some(rule), Some(found)) = (&shrine.rule, &shrine.found) else {
        return false;
    };
    let state_ok = matches!(data.entry(key_hash(&rule.key)), Some(entry) if entry.ty == TypeName::Enum
        && matches!(&entry.value, Value::UInt(value) if any_hash(&SHRINE_STATES, *value)));
    let found_ok =
        matches!(data.entry(key_hash(&found.key)), Some(entry) if entry.ty == TypeName::Bool);
    state_ok && found_ok
}

fn island_map_point(point: [f64; 2], bounds: &model::totk::IslandBounds) -> [f64; 2] {
    [
        (point[0] - bounds.west) / (bounds.east - bounds.west) * 100.0,
        (point[1] - bounds.north) / (bounds.south - bounds.north) * 100.0,
    ]
}

pub fn read_totk_island(data: &GameDataFile, island: &IslandData) -> Result<TotkProgress, String> {
    let beginning_ok = matches!(
        data.entry(murmur3_str("IsVisitLocation.BeginningIsland")),
        Some(entry) if entry.ty == TypeName::Bool
    );
    if !beginning_ok
        || !island
            .shrines
            .iter()
            .all(|shrine| shrine_format_ok(data, shrine))
    {
        return Err(NOT_TOTK_PROGRESS.to_string());
    }
    if data
        .warnings
        .iter()
        .any(|warning| !warning.starts_with("Unknown format version"))
    {
        return Err(INCOMPLETE_TOTK.to_string());
    }

    let mut marks = HashMap::new();
    for objective in &island.objectives {
        let Some(rule) = &objective.rule else {
            continue;
        };
        let done = rule_matches(data, rule);
        let shrine_value = objective
            .found
            .as_ref()
            .and_then(|_| data.entry(key_hash(&rule.key)))
            .map(|entry| &entry.value);
        let found = objective.found.as_ref().is_some_and(|found_rule| {
            rule_matches(data, found_rule) == Some(true)
                || matches!(shrine_value, Some(Value::UInt(value)) if any_hash(&OPEN_SHRINE_STATES, *value))
        });
        let mark = if done == Some(true) {
            IslandMark::Done
        } else if found {
            IslandMark::Found
        } else if done == Some(false) {
            IslandMark::Pending
        } else {
            IslandMark::Unknown
        };
        marks.insert(objective.id.clone(), mark);
    }
    for step in &island.guide {
        let Some(rule) = &step.rule else {
            continue;
        };
        let done = rule_matches(data, rule);
        let mark = if done == Some(true) {
            IslandMark::Done
        } else if done == Some(false) {
            IslandMark::Pending
        } else {
            IslandMark::Unknown
        };
        marks.insert(step.id.clone(), mark);
    }

    let mut position = None;
    if let Some(entry) = data.entry(murmur3_str("PlayerStatus.SavePos")) {
        if let Value::Vector3([x, y, z]) = entry.value {
            let [map_x, map_y] = island_map_point([f64::from(x), f64::from(z)], &island.bounds);
            if (1300.0..2600.0).contains(&y)
                && map_x > 0.0
                && map_x < 100.0
                && map_y > 0.0
                && map_y < 100.0
            {
                position = Some([f64::from(x), f64::from(z)]);
            }
        }
    }

    Ok(TotkProgress {
        marks,
        position,
        unverified_format: data.version != TESTED_TOTK_VERSION,
    })
}

enum WorldKey {
    Hash(u32),
    Flag(u64),
}

fn world_key(key: &HashKey) -> WorldKey {
    match key {
        HashKey::Hash(value) => WorldKey::Hash(*value),
        HashKey::Name(name) => match name.strip_prefix("guid:") {
            Some(rest) => rest
                .parse()
                .map(WorldKey::Flag)
                .unwrap_or_else(|_| WorldKey::Hash(murmur3_str(name))),
            None => WorldKey::Hash(murmur3_str(name)),
        },
    }
}

fn world_map_point(point: [f64; 2]) -> [f64; 2] {
    [
        (point[0] - WORLD_BOUNDS[0]) / (WORLD_BOUNDS[1] - WORLD_BOUNDS[0]) * 100.0,
        (point[1] - WORLD_BOUNDS[2]) / (WORLD_BOUNDS[3] - WORLD_BOUNDS[2]) * 100.0,
    ]
}

pub fn is_world_location(item: &WorldItem) -> bool {
    item.tracking.as_deref() == Some("location") || item.category == "lynel"
}

pub fn is_world_manual(item: &WorldItem) -> bool {
    item.key.is_none() && !is_world_location(item)
}

pub fn world_totals(
    marks: &HashMap<String, IslandMark>,
    items: &[WorldItem],
) -> BTreeMap<String, f64> {
    let mut totals: BTreeMap<String, f64> = BTreeMap::new();
    for item in items {
        if item.key.is_some() && marks.get(&item.id) == Some(&IslandMark::Done) {
            *totals.entry(item.category.clone()).or_insert(0.0) += 1.0;
        }
    }
    totals
}

pub fn layer_from_height(height: f64) -> WorldLayer {
    if height < -100.0 {
        WorldLayer::Depths
    } else if height >= 750.0 {
        WorldLayer::Sky
    } else {
        WorldLayer::Surface
    }
}

fn world_status(
    data: &GameDataFile,
    item: &WorldItem,
    key: &WorldKey,
    found: Option<u32>,
    values: Option<&[u32]>,
) -> IslandMark {
    if item.category == "lynel" {
        return IslandMark::Unknown;
    }
    let flag = match key {
        WorldKey::Flag(flag) => *flag,
        WorldKey::Hash(hash) => {
            let discovered = found.is_some_and(|found| {
                matches!(
                    data.entry(found).map(|entry| &entry.value),
                    Some(Value::Bool(true))
                )
            });
            let Some(entry) = data.entry(*hash) else {
                return if discovered {
                    IslandMark::Found
                } else {
                    IslandMark::Unknown
                };
            };
            if let Some(values) = values {
                if !values.is_empty() {
                    if let Value::UInt(value) = entry.value {
                        if values.contains(&value) {
                            return IslandMark::Done;
                        }
                        if QUEST_CATEGORIES.contains(&item.category.as_str()) {
                            return if any_hash(&CLOSED_QUEST_STATES, value) {
                                IslandMark::Pending
                            } else {
                                IslandMark::Found
                            };
                        }
                        let open_shrine =
                            item.category == "shrine" && any_hash(&OPEN_SHRINE_STATES, value);
                        return if discovered || open_shrine {
                            IslandMark::Found
                        } else {
                            IslandMark::Pending
                        };
                    }
                }
            }
            if values.is_none() && entry.ty == TypeName::Bool {
                return match entry.value {
                    Value::Bool(true) => IslandMark::Done,
                    _ if discovered => IslandMark::Found,
                    _ => IslandMark::Pending,
                };
            }
            return IslandMark::Unknown;
        }
    };
    match data.bool64_hash {
        None => IslandMark::Unknown,
        Some(_) if data.bool64.contains(&flag) => IslandMark::Done,
        Some(_) => IslandMark::Pending,
    }
}

pub fn read_totk_world(data: &GameDataFile, items: &[WorldItem]) -> WorldProgress {
    let mut marks = HashMap::new();
    for item in items {
        let Some(key) = &item.key else {
            continue;
        };
        let found = item.found.as_ref().map(key_hash);
        let values = item.values.as_ref().map(|values| {
            values
                .iter()
                .map(|name| murmur3_str(name))
                .collect::<Vec<_>>()
        });
        marks.insert(
            item.id.clone(),
            world_status(data, item, &world_key(key), found, values.as_deref()),
        );
    }
    if matches!(
        data.entry(murmur3_str("IsGameClear"))
            .map(|entry| &entry.value),
        Some(Value::Bool(true))
    ) {
        marks.insert("quest:DefeatGanondorf".to_string(), IslandMark::Done);
        marks.insert("quest:MainChallenge".to_string(), IslandMark::Done);
    }

    let mut first_steps = Vec::new();
    for (quest, states) in FIRST_STEPS {
        let step = data.entry(murmur3_str(&format!("Step_{quest}")));
        if let Some(entry) = step {
            if entry.ty == TypeName::Enum {
                if let Value::UInt(value) = entry.value {
                    if any_hash(states, value) {
                        first_steps.push(quest.to_string());
                    }
                }
            }
        }
    }

    let mut player = None;
    if let Some(entry) = data.entry(murmur3_str("PlayerStatus.SavePos")) {
        if let Value::Vector3([x, y, z]) = entry.value {
            if y.is_finite() {
                let [left, top] = world_map_point([f64::from(x), f64::from(z)]);
                if (0.0..=100.0).contains(&left) && (0.0..=100.0).contains(&top) {
                    player = Some(WorldPlayer {
                        at: [f64::from(x), f64::from(z)],
                        layer: layer_from_height(f64::from(y)),
                    });
                }
            }
        }
    }

    WorldProgress {
        marks,
        first_steps,
        player,
    }
}

pub fn read_botw_progress(buffer: &[u8], items: &[WorldItem]) -> Result<BotwProgress, String> {
    if buffer.len() < 24 || !(buffer.len() - 16).is_multiple_of(8) {
        return Err(INVALID_BOTW.to_string());
    }
    let last = buffer.len() - 4;
    let le = |offset: usize| -> Option<u32> {
        buffer
            .get(offset..offset + 4)
            .map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    };
    let be = |offset: usize| -> Option<u32> {
        buffer
            .get(offset..offset + 4)
            .map(|bytes| u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    };
    if le(4) != Some(0xffff_ffff) || le(last) != Some(0xffff_ffff) {
        return Err(INVALID_BOTW.to_string());
    }
    let little = le(8) == Some(1);
    if !little && be(8) != Some(1) {
        return Err(INVALID_BOTW_HEADER.to_string());
    }
    let word = |offset: usize| -> Option<u32> {
        if little {
            le(offset)
        } else {
            be(offset)
        }
    };
    let float = |offset: usize| -> Option<f32> { word(offset).map(f32::from_bits) };
    let version = word(0).unwrap_or_default();
    if !(0x2000..=0xffff).contains(&version) {
        return Err(UNKNOWN_BOTW_HEADER.to_string());
    }

    let mut offsets: HashMap<u32, usize> = HashMap::new();
    let mut offset = 12;
    while offset < last {
        if let Some(key) = word(offset) {
            offsets.entry(key).or_insert(offset + 4);
        }
        offset += 8;
    }
    let position_key = crc32_str("PlayerSavePos");
    let map_key = crc32_str("PlayerSavePosMapType");
    if !offsets.contains_key(&crc32_str("CurrentRupee")) || !offsets.contains_key(&position_key) {
        return Err(NOT_GAME_DATA.to_string());
    }
    let value = |hash: Option<u32>| -> Option<u32> {
        hash.and_then(|hash| offsets.get(&hash).copied())
            .and_then(word)
    };

    let mut marks = HashMap::new();
    for item in items {
        let done = match &item.key {
            Some(HashKey::Name(name)) => Some(crc32_str(name)),
            _ => None,
        };
        let found = match &item.found {
            Some(HashKey::Name(name)) => Some(crc32_str(name)),
            _ => None,
        };
        let done = value(done);
        let found = value(found);
        let mark = if done.is_some_and(|value| value > 0) {
            Some(IslandMark::Done)
        } else if found.is_some_and(|value| value > 0) {
            Some(IslandMark::Found)
        } else if done.is_some() || found.is_some() {
            Some(IslandMark::Pending)
        } else {
            None
        };
        if let Some(mark) = mark {
            marks.insert(item.id.clone(), mark);
        }
    }

    let mut first_steps = Vec::new();
    for id in BOTW_FIRST_STEPS {
        if value(Some(crc32_str(&format!("{id}_Activated")))) == Some(1) {
            first_steps.push(id.to_string());
        }
    }

    let map_type = offsets.get(&map_key).map(|base| {
        let mut bytes = Vec::new();
        for index in 0..8 {
            let offset = base + index * 8;
            if offset < last && word(offset - 4) == Some(map_key) {
                bytes.extend_from_slice(&buffer[offset..offset + 4]);
            }
        }
        String::from_utf8_lossy(&bytes)
            .split('\0')
            .next()
            .unwrap_or_default()
            .to_string()
    });
    let map_ok = match &map_type {
        None => true,
        Some(text) => text.is_empty() || text == "MainField",
    };

    let mut player = None;
    if let Some(pos) = offsets.get(&position_key).copied() {
        let x = float(pos).unwrap_or(f32::NAN);
        let z = if pos + 16 < last && word(pos + 12) == Some(position_key) {
            float(pos + 16).unwrap_or(f32::NAN)
        } else {
            f32::NAN
        };
        if map_ok && x.abs() <= 6000.0 && z.abs() <= 5000.0 && (x != 0.0 || z != 0.0) {
            player = Some(WorldPlayer {
                at: [f64::from(x), f64::from(z)],
                layer: WorldLayer::Surface,
            });
        }
    }

    Ok(BotwProgress {
        world: WorldProgress {
            marks,
            first_steps,
            player,
        },
        unverified_format: !BOTW_VERSIONS.contains(&version),
    })
}
