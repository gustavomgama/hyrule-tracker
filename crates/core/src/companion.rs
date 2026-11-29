use gamedata::detect::{key_of, AllRule, AnyRule, EqValue, LeafRule, Rule};
use gamedata::murmur3::murmur3_str;
use gamedata::parser::{GameDataFile, Value};
use model::companion::{
    ChapterProgress, ChestPlacement, CompanionProgress, RematchProgress, StageProgress,
    TrialProgress,
};
use model::tracker::{CategoryKind, Confidence, Part};
use serde::Deserialize;

use crate::checklist::{ChecklistCategory, ChecklistFile, ChecklistItem};
use crate::mapping::{MapEntry, MappingFile};
use crate::tracker::js_to_uint32;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Statue {
    pub actor: String,
    #[serde(default)]
    pub key: Option<f64>,
    #[serde(default)]
    pub requires: Vec<f64>,
    #[serde(default)]
    pub boss: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeKey {
    pub field: f64,
    pub key: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rematch {
    pub id: f64,
    #[serde(default)]
    pub actor: Option<String>,
    #[serde(default)]
    pub completed: Option<f64>,
    #[serde(default)]
    pub time_keys: Vec<TimeKey>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanionData {
    pub enemy_counters: Vec<f64>,
    pub statues: Vec<Statue>,
    pub rematches: Vec<Rematch>,
    pub chests: Vec<ChestPlacement>,
    pub notes: Vec<ChestPlacement>,
    pub scarecrows: Vec<ChestPlacement>,
    pub grottos: Vec<ChestPlacement>,
}

pub struct Chapter {
    pub id: &'static str,
    pub title: &'static str,
    pub stages: &'static [(&'static str, &'static str)],
}

pub const CHAPTERS: &[Chapter] = &[
    Chapter {
        id: "deku",
        title: "A Grande Árvore Deku",
        stages: &[
            ("Meet_DekuTree", "Acorde na floresta Kokiri"),
            ("Get_StoneOfForest", "Conquiste a Pedra da Floresta"),
        ],
    },
    Chapter {
        id: "zelda",
        title: "A princesa de Hyrule",
        stages: &[("Goto_HyruleCastle", "Encontre Zelda no Castelo de Hyrule")],
    },
    Chapter {
        id: "stones",
        title: "As três pedras espirituais",
        stages: &[
            ("Get_StoneOfFire", "Conquiste a Pedra do Fogo"),
            ("Get_StoneOfWater", "Conquiste a Pedra da Água"),
            ("DoorOfTime", "Abra a Porta do Tempo"),
        ],
    },
    Chapter {
        id: "sages",
        title: "O despertar dos cinco sábios",
        stages: &[
            ("AllSage", "Reúna os cinco sábios"),
            ("SageOfForest", "Desperte a Sábia da Floresta"),
            ("SageOfFire", "Desperte o Sábio do Fogo"),
            ("SageOfWater", "Desperte a Sábia da Água"),
            ("SageOfShadow", "Desperte a Sábia das Sombras"),
            ("SageOfSpirit", "Desperte a Sábia dos Espíritos"),
        ],
    },
    Chapter {
        id: "ganon",
        title: "Luz e escuridão",
        stages: &[("Defeat_Ganon", "Derrote Ganon")],
    },
];

pub struct Trial {
    pub id: &'static str,
    pub label: &'static str,
    pub result: &'static str,
    pub time: &'static str,
}

pub const TRIALS: &[Trial] = &[
    Trial {
        id: "child",
        label: "Provação das Pedras Espirituais",
        result: "DreamBossStage_HaveRecordedTime_BossRush",
        time: "DreamWorld_BossRushBestTime",
    },
    Trial {
        id: "adult",
        label: "Provação dos Cinco Sábios",
        result: "DreamBossStage_HaveRecordedTime_BossRush_01",
        time: "DreamWorld_BossrushBestTime_01",
    },
    Trial {
        id: "hero",
        label: "Provação do Herói do Tempo",
        result: "DreamBossStage_HaveRecordedTime_BossRush_02",
        time: "DreamWorld_BossrushBestTime_02",
    },
];

pub const LOCAL_NAMES: &[(&str, &str)] = &[
    ("BottomOfTheWell", "Fundo do Poço"),
    ("DeathMountainCrater", "Cratera da Montanha da Morte"),
    ("DeathMountainTrail", "Trilha da Montanha da Morte"),
    ("DesertColossus", "Colosso do Deserto"),
    ("DodongoCavern", "Caverna dos Dodongos"),
    ("FireTemple", "Templo do Fogo"),
    ("ForestTemple", "Templo da Floresta"),
    ("GerudoFortress", "Fortaleza Gerudo"),
    ("GerudoTrainingGround", "Campo de Treinamento Gerudo"),
    ("GerudoValley", "Vale Gerudo"),
    ("GoronCity", "Cidade Goron"),
    ("Graveyard", "Cemitério"),
    ("HountedWasteland", "Deserto Assombrado"),
    ("HyruleCastle", "Castelo de Hyrule"),
    ("HyruleField", "Campo de Hyrule"),
    ("IceCavern", "Caverna de Gelo"),
    ("InsideGanonCastle", "Castelo de Ganon"),
    ("GanonCastle", "Castelo de Ganon"),
    ("InsideJabuJabuBelly", "Barriga de Jabu-Jabu"),
    ("InsideTheDekuTree", "Grande Árvore Deku"),
    ("KakarikoVillage", "Vila Kakariko"),
    ("KokiriForest", "Floresta Kokiri"),
    ("LakeHylia", "Lago Hylia"),
    ("LonLonRanch", "Rancho Lon Lon"),
    ("LostWood", "Bosque Perdido"),
    ("Market", "Mercado"),
    ("SacredForestMeadow", "Clareira Sagrada"),
    ("ShadowTemple", "Templo das Sombras"),
    ("SpiritTemple", "Templo dos Espíritos"),
    ("TimeTemple", "Templo do Tempo"),
    ("WaterTemple", "Templo da Água"),
    ("ZoraDomain", "Domínio Zora"),
    ("ZoraFountain", "Fonte Zora"),
    ("ZoraRiver", "Rio Zora"),
];

pub const GOSSIP_STONE_GROUPS: &[(&str, &str, usize)] = &[
    ("GORON_CITY", "GoronCity", 2),
    ("HYRULE_FIELD", "HyruleField", 4),
    ("KAKARIKO_VILLAGE", "KakarikoVillage", 1),
    ("HYRULE_CASTLE", "HyruleCastle", 3),
    ("KOKIRI_FOREST", "KokiriForest", 4),
    ("LOST_WOOD", "LostWood", 2),
    ("LAKE_HYLIA", "LakeHylia", 3),
    ("ZORA_RIVER", "ZoraRiver", 3),
    ("ZORA_FOUNTAIN", "ZoraFountain", 2),
    ("HYRULE_MARKET", "Market", 4),
    ("GERUDO_VALLEY", "GerudoValley", 1),
    ("SACRED_FOREST_MEADOW", "SacredForestMeadow", 3),
    ("DEATH_MOUNTAIN_CRATER", "DeathMountainCrater", 2),
    ("DESERT_COLOSSUS", "DesertColossus", 1),
    ("DEATH_MOUNTAIN_TRAIL", "DeathMountainTrail", 2),
    ("DODONGO_CAVERN", "DodongoCavern", 1),
    ("ZORA_DOMAIN", "ZoraDomain", 1),
    ("GRAVEYARD", "Graveyard", 1),
];

pub fn gossip_stone_flags() -> Vec<String> {
    GOSSIP_STONE_GROUPS
        .iter()
        .flat_map(|(flag, _, count)| {
            (1..=*count)
                .map(move |index| format!("BlewOcarinaByGossipStone.GOSSIP_{flag}_{index:02}"))
        })
        .collect()
}

pub fn local_name(stage: &str) -> Option<&'static str> {
    LOCAL_NAMES
        .iter()
        .find(|(key, _)| *key == stage)
        .map(|(_, name)| *name)
}

pub fn canonical_stage(raw: Option<&str>) -> Option<String> {
    let raw = raw?;
    if raw.is_empty() {
        return None;
    }
    let last = raw.rsplit('/').next().unwrap_or(raw);
    let lower = last.to_ascii_lowercase();
    let value = if lower.ends_with("_child") || lower.ends_with("_adult") {
        &last[..last.len() - 6]
    } else {
        last
    };
    if local_name(value).is_some() {
        return Some(value.to_string());
    }
    let alias = match value {
        "DodongoCave" => "DodongoCavern",
        "InsideJabu_Jabu" => "InsideJabuJabuBelly",
        "TempleOfTime" | "TempleOfTimeExterior" => "TimeTemple",
        "LostWoods" => "LostWood",
        "HauntedWasteland" => "HountedWasteland",
        "MarketEntrance" | "BackAlley" => "Market",
        "InsideDekuTree" => "InsideTheDekuTree",
        _ => return None,
    };
    Some(alias.to_string())
}

fn leaf(
    name: Option<&str>,
    key: Option<&str>,
    gte: Option<f64>,
    lte: Option<f64>,
    eq: Option<EqValue>,
) -> Rule {
    Rule::Leaf(LeafRule {
        name: name.map(str::to_string),
        key: key.map(str::to_string),
        gte,
        lte,
        eq,
        ..Default::default()
    })
}

fn found(name: &str) -> Rule {
    leaf(
        Some(name),
        None,
        None,
        None,
        Some(EqValue::Str(String::from("Complete"))),
    )
}

fn done(name: &str) -> Rule {
    leaf(Some(name), None, None, None, Some(EqValue::Bool(true)))
}

fn keyed(key: String, eq: Option<EqValue>, gte: Option<f64>) -> Rule {
    leaf(None, Some(&key), gte, None, eq)
}

fn item_text(item: &str) -> String {
    let stripped = item
        .strip_prefix("Obj_")
        .or_else(|| item.strip_prefix("Item_"))
        .or_else(|| item.strip_prefix("Armor_"))
        .or_else(|| item.strip_prefix("Weapon_"))
        .or_else(|| item.strip_prefix("TBox_"))
        .unwrap_or(item);
    let mut out = String::new();
    let mut previous = None;
    for character in stripped.replace('_', " ").chars() {
        if previous.is_some_and(|p: char| p.is_ascii_lowercase()) && character.is_ascii_uppercase()
        {
            out.push(' ');
        }
        out.push(character);
        previous = Some(character);
    }
    out
}

fn hex(number: f64) -> String {
    format!("0x{:x}", number as u64)
}

pub fn enemy_name(actor: &str) -> String {
    const KNOWN: &[(&str, &str)] = &[
        ("Enemy_DungeonBoss_Dodongo", "King Dodongo"),
        ("Enemy_Bubble_Green_Big", "Giant Green Bubble"),
        ("Enemy_MiddleBoss_Poe_Meg", "Meg"),
        ("Enemy_Stalfos_Weak", "Stalfos (Forest Temple)"),
        ("Enemy_Stalfos_ShadowTemple", "Stalfos (Shadow Temple)"),
        ("Enemy_Moblin_Club", "Great Moblin"),
        ("Enemy_Scrub_Business", "Business Scrub"),
        ("Enemy_Scrub_Deku", "Deku Scrub"),
        ("Enemy_Scrub_Mad", "Mad Scrub"),
        ("Enemy_Amos", "Armos"),
        ("Enemy_Dekubaba", "Deku Baba"),
        ("Enemy_Poe_Big", "Big Poe"),
        ("Enemy_IronKnuckle_Silver", "Iron Knuckle (silver)"),
        ("Enemy_IronKnuckle_Black", "Iron Knuckle (black)"),
        (
            "Enemy_MiddleBoss_IronKnuckle_Nabooru",
            "Iron Knuckle (Nabooru)",
        ),
        ("Enemy_MiddleBoss_GerudoThief", "Gerudo Thief"),
        ("EnemyTeam_IronKnuckle", "Iron Knuckle (team)"),
        ("EnemyTeam_Twinrova", "Twinrova"),
    ];
    if let Some((_, name)) = KNOWN.iter().find(|(key, _)| *key == actor) {
        return (*name).to_string();
    }
    let stripped = actor
        .strip_prefix("Enemy_DungeonBoss_")
        .or_else(|| actor.strip_prefix("Enemy_MiddleBoss_"))
        .or_else(|| actor.strip_prefix("Enemy_"))
        .unwrap_or(actor);
    item_text(stripped)
}

fn rematch_name(id: f64, actor: Option<&str>) -> String {
    if let Some(actor) = actor {
        return enemy_name(actor);
    }
    match id as u32 {
        0x695a_031e => String::from("Revanche 1"),
        0x9c44_144a => String::from("Revanche 2"),
        _ => String::from("Revanche"),
    }
}

const BEST_SHOT: &[(&str, &str)] = &[
    ("shooting_child", "MiniGame_HitTarget_BestScore"),
    ("shooting_adult", "MiniGame_HitTarget_Kakariko_BestScore"),
    ("archery_750", "MiniGame_HorsebackArchery_BestScore"),
];

const BIG_POE_HINT: &str = "Como adulto, com uma garrafa vazia, derrote o Big Poe no Campo de Hyrule com o Arco das Fadas e capture-o na garrafa. Venda-o ao Coletor de Poes nas ruínas do Mercado. Veja o ponto exato no mapa.";
const GOSSIP_STONE_HINT: &str =
    "Fique ao lado da pedra falante e toque a ocarina. Veja o ponto exato no mapa.";

type Row = (String, String, Option<Rule>, Option<String>);
type Hint = fn(&str) -> Option<String>;

fn row(suffix: &str, name: &str, detect: Option<Rule>, chapter: Option<&str>) -> Row {
    (
        suffix.to_string(),
        name.to_string(),
        detect,
        chapter.map(str::to_string),
    )
}

fn minigames() -> Vec<Row> {
    vec![
        row(
            "shooting_child",
            "Tiro ao alvo no Mercado",
            Some(done("MiniGame_HitTarget_HrlCity_FirstTimeClear")),
            Some("Mercado"),
        ),
        row(
            "shooting_child_upgrade",
            "Bolsa de sementes do tiro ao alvo",
            Some(done("MiniGame_HitTarget_HrlCity_Get_BulletBag")),
            Some("Mercado"),
        ),
        row(
            "shooting_adult",
            "Tiro ao alvo em Kakariko",
            Some(done("MiniGame_HitTarget_Kakariko_FirstTimeClear")),
            Some("Vila Kakariko"),
        ),
        row(
            "shooting_adult_upgrade",
            "Aljava do tiro ao alvo",
            Some(done("MiniGame_HitTarget_Kakariko_Get_Quiver")),
            Some("Vila Kakariko"),
        ),
        row(
            "bowling_first",
            "Boliche de Bombchu: primeira vitória",
            Some(done("MiniGame_BombchuBowling_ClearFirstTime")),
            Some("Mercado"),
        ),
        row(
            "bowling_second",
            "Boliche de Bombchu: segunda vitória",
            Some(done("MiniGame_BombchuBowling_ClearSecondTime")),
            Some("Mercado"),
        ),
        row(
            "bowling_third",
            "Boliche de Bombchu: terceira vitória",
            Some(done("MiniGame_BombchuBowling_ClearThirdTime")),
            Some("Mercado"),
        ),
        row(
            "chest_game",
            "Jogo dos baús",
            Some(found("Step_MiniGame_SequentialChoiceTreasure")),
            Some("Mercado"),
        ),
        row(
            "fishing_child",
            "Pesca: pedaço de coração",
            Some(done("MiniGame_Fishing_GetHeartPiece")),
            Some("Lago Hylia"),
        ),
        row(
            "fishing_adult",
            "Pesca: Escala Dourada",
            Some(done("MiniGame_Fishing_GetGoldScale")),
            Some("Lago Hylia"),
        ),
        row(
            "archery_750",
            "Tiro a cavalo: 750 pontos",
            Some(Rule::Any(AnyRule {
                any: vec![
                    done("MiniGame_HorsebackArchery_GotaHeart"),
                    leaf(
                        Some("MiniGame_HorsebackArchery_BestScore"),
                        None,
                        Some(750.0),
                        None,
                        None,
                    ),
                ],
            })),
            Some("Fortaleza Gerudo"),
        ),
        row(
            "archery_1400",
            "Tiro a cavalo: 1.400 pontos",
            Some(Rule::Any(AnyRule {
                any: vec![
                    done("MiniGame_HorseBackArchery_Get_Quiver"),
                    leaf(
                        Some("MiniGame_HorsebackArchery_BestScore"),
                        None,
                        Some(1400.0),
                        None,
                        None,
                    ),
                ],
            })),
            Some("Fortaleza Gerudo"),
        ),
        row(
            "dampe_dig",
            "Escavação de Dampé",
            Some(done("GraveYard_DiggingHoleTour_Drop_HeartPiece")),
            Some("Cemitério"),
        ),
        row(
            "dampe_race",
            "Corrida de Dampé: pedaço de coração",
            Some(done("UnderTheGrave_DampeRace_HeartGeted")),
            Some("Cemitério"),
        ),
        row(
            "diving",
            "Mergulho: Escala Prateada",
            Some(done("MiniGame_Diving_ShilverScale_First")),
            Some("Domínio Zora"),
        ),
        row(
            "frogs_storm",
            "Sapos: Canção das Tempestades",
            Some(done("MiniGame_FrogTenors_StormSong")),
            Some("Rio Zora"),
        ),
        row(
            "frogs_song",
            "Sapos: sequência musical",
            Some(done("MiniGame_FrogTenors_InsectRepellent_ClearAfter")),
            Some("Rio Zora"),
        ),
        row(
            "ingo_race",
            "Corrida de Ingo",
            Some(Rule::Any(AnyRule {
                any: vec![
                    found("Step_Get_Epona"),
                    found("Step_MiniGame_GambleRace"),
                    done("LonLonRanch_AfterWonGambleRace"),
                ],
            })),
            Some("Rancho Lon Lon"),
        ),
        row(
            "obstacle_course",
            "Pista com obstáculos do Rancho Lon Lon",
            Some(Rule::Any(AnyRule {
                any: vec![
                    Rule::All(AllRule {
                        all: vec![
                            leaf(
                                Some("MiniGame_HorseRace_BestTime_Minutes"),
                                None,
                                None,
                                None,
                                Some(EqValue::Num(0.0)),
                            ),
                            leaf(
                                Some("MiniGame_HorseRace_BestTime_Second"),
                                None,
                                Some(1.0),
                                Some(39.0),
                                None,
                            ),
                        ],
                    }),
                    done("HavePlayedEvent.Animal_Cow_LinkHouse_GiveMilk"),
                ],
            })),
            Some("Rancho Lon Lon"),
        ),
        row(
            "lost_woods_target",
            "Alvo do Bosque Perdido",
            Some(done("LostWood_HitTargetOfDekuScrub_FirstClear")),
            Some("Bosque Perdido"),
        ),
        row(
            "theater_skull",
            "Teatro Deku: Máscara de Caveira",
            None,
            Some("Bosque Perdido"),
        ),
        row(
            "theater_truth",
            "Teatro Deku: Máscara da Verdade",
            None,
            Some("Bosque Perdido"),
        ),
        row(
            "super_cucco",
            "Encontre o Super Cucco",
            Some(done("IsClear_Minigame_FindOutCucco")),
            Some("Rancho Lon Lon"),
        ),
        row(
            "cucco_lady",
            "Reúna os Cuccos de Kakariko",
            Some(done("MiniGame_CatchCucco_IsCompleted")),
            Some("Vila Kakariko"),
        ),
        row(
            "skull_kid",
            "Sessão musical dos Skull Kids",
            Some(done("Minigame_SkullKidSession_IsGetHeartPiece")),
            Some("Bosque Perdido"),
        ),
        row(
            "running_man",
            "Complete a corrida com o corredor",
            Some(done("Subevent_RunningRace_HaveFinished")),
            Some("Vale Gerudo"),
        ),
        row(
            "dampe_race_win",
            "Corrida de Dampé: primeira vitória",
            Some(Rule::Any(AnyRule {
                any: vec![
                    leaf(
                        Some("MiniGame_DampeRace_ClearCount"),
                        None,
                        Some(1.0),
                        None,
                        None,
                    ),
                    done("UnderTheGrave_DampeRace_HeartGeted"),
                ],
            })),
            Some("Cemitério"),
        ),
        row(
            "shooting_child_expert",
            "Modo especialista no Mercado",
            None,
            Some("Mercado"),
        ),
        row(
            "shooting_adult_expert",
            "Modo especialista em Kakariko",
            None,
            Some("Vila Kakariko"),
        ),
    ]
}

fn side_events() -> Vec<Row> {
    vec![
        row(
            "light",
            "O Sábio da Luz",
            Some(found("Step_SageOfLight")),
            Some("Templo do Tempo"),
        ),
        row(
            "escape",
            "Fuga do Castelo de Ganon",
            Some(found("Step_EscapeFromCrumblingGanonCastle")),
            Some("Castelo de Ganon"),
        ),
        row(
            "richard",
            "Encontre Richard",
            Some(found("Step_SubEvent_FindRichard")),
            Some("Mercado"),
        ),
        row(
            "bottle_tutorial",
            "Aprenda a usar uma garrafa",
            Some(found("Step_Market_Item_Bottle_TutorialEvent")),
            Some("Mercado"),
        ),
        row(
            "fire_arrow",
            "Conquiste as Flechas de Fogo",
            Some(found("Step_SubEvent_GetFireArrow")),
            Some("Lago Hylia"),
        ),
        row(
            "truth",
            "Encontre a Lente da Verdade",
            Some(found("Step_SubEvent_GetGlassTruth")),
            Some("Fundo do Poço"),
        ),
        row(
            "ice_arrow",
            "Conquiste as Flechas de Gelo",
            Some(found("Step_SubEvent_GetIceArrow")),
            Some("Campo de Treinamento Gerudo"),
        ),
        row(
            "poes",
            "Colecionador de fantasmas",
            Some(found("Step_SubEvent_GhostShop")),
            Some("Mercado"),
        ),
        row(
            "skull_rewards",
            "Libere a Casa das Skulltulas",
            Some(found("Step_GatheringTokenGold")),
            Some("Vila Kakariko"),
        ),
        row(
            "all_bosses",
            "Complete os combates do Salão",
            Some(found("Step_SubEvent_AllBossBattle")),
            None,
        ),
    ]
}

#[allow(clippy::too_many_arguments)]
fn add(
    checklist: &mut ChecklistFile,
    mapping: &mut MappingFile,
    id: &str,
    label: &str,
    entries: Vec<Row>,
    part: Part,
    icon_id: &str,
    how: Option<Hint>,
) {
    let mut items = Vec::with_capacity(entries.len());
    for (index, (suffix, name, detect, chapter)) in entries.into_iter().enumerate() {
        let item_id = format!("{id}.{suffix}");
        let evidence = if detect.is_some() {
            "Campo do progresso do remake."
        } else {
            "Confirmação manual no tracker."
        };
        mapping.entries.insert(
            item_id.clone(),
            MapEntry {
                label: name.clone(),
                detect,
                confidence: Confidence::Confirmed,
                evidence: Some(String::from(evidence)),
            },
        );
        items.push(ChecklistItem {
            id: item_id,
            number: index as f64 + 1.0,
            name,
            chapter,
            icon_id: icon_id.to_string(),
            where_: how.and_then(|hint| hint(&suffix)),
            region: None,
            requirement: None,
            details: None,
            new_in_remake: None,
        });
    }
    checklist.categories.push(ChecklistCategory {
        id: id.to_string(),
        label: label.to_string(),
        part,
        counts_toward100: part == Part::A,
        kind: CategoryKind::List,
        max: None,
        note: None,
        items,
    });
}

pub fn extend_checklist(
    checklist: &mut ChecklistFile,
    mapping: &mut MappingFile,
    data: &CompanionData,
) {
    let chapters = CHAPTERS
        .iter()
        .map(|chapter| {
            let all = chapter
                .stages
                .iter()
                .map(|(key, _)| found(&format!("Step_{key}")))
                .collect();
            row(
                chapter.id,
                chapter.title,
                Some(Rule::All(AllRule { all })),
                None,
            )
        })
        .collect();
    add(
        checklist,
        mapping,
        "main_quests",
        "Missões principais",
        chapters,
        Part::A,
        "side_quest",
        None,
    );

    let side = checklist
        .categories
        .iter_mut()
        .find(|category| category.id == "side_quests")
        .expect("side_quests category");
    side.items.push(ChecklistItem {
        id: String::from("side_quests.royal_family_song"),
        number: 7.0,
        name: String::from("A Song of the Royal Family"),
        icon_id: String::from("side_quest"),
        where_: Some(String::from(
            "In Kakariko Graveyard, play Zelda's Lullaby at the Royal Family's Tomb to open it. Read the inscription at the back of the tomb to learn the Sun's Song.",
        )),
        chapter: None,
        region: None,
        requirement: None,
        details: None,
        new_in_remake: None,
    });

    let fairy_rules: Vec<Rule> = checklist
        .categories
        .iter()
        .find(|category| category.id == "great_fairies")
        .map(|category| {
            category
                .items
                .iter()
                .filter_map(|item| {
                    mapping
                        .entries
                        .get(&item.id)
                        .and_then(|entry| entry.detect.clone())
                })
                .collect()
        })
        .unwrap_or_default();
    if !fairy_rules.is_empty() {
        if let Some(entry) = mapping.entries.get_mut("side_quests.to_the_great_fairy") {
            entry.detect = Some(Rule::All(AllRule { all: fairy_rules }));
            entry.evidence = Some(String::from(
                "Concluída quando as 6 fontes das Grandes Fadas foram visitadas (categoria Grandes Fadas).",
            ));
        }
    }
    mapping.entries.insert(
        String::from("side_quests.royal_family_song"),
        MapEntry {
            label: String::from("A Song of the Royal Family"),
            detect: Some(found("Step_SubEvent_GetMelodySun")),
            confidence: Confidence::Confirmed,
            evidence: Some(String::from("Etapa de conclusão da Canção do Sol.")),
        },
    );

    let masks = checklist
        .categories
        .iter_mut()
        .find(|category| category.id == "masks")
        .expect("masks category");
    for (key, label) in [
        ("Goron", "Goron Mask"),
        ("Zora", "Zora Mask"),
        ("Gerudo", "Gerudo Mask"),
    ] {
        let item_id = format!("masks.{}_mask", key.to_lowercase());
        let number = masks.items.len() as f64 + 1.0;
        masks.items.push(ChecklistItem {
            id: item_id.clone(),
            number,
            name: String::from(label),
            icon_id: String::from("masks"),
            chapter: None,
            region: None,
            requirement: None,
            details: None,
            new_in_remake: None,
            where_: None,
        });
        mapping.entries.insert(
            item_id,
            MapEntry {
                label: String::from(label),
                detect: Some(done(&format!("IsGet.Armor_Child_Mask_{key}"))),
                confidence: Confidence::Confirmed,
                evidence: Some(String::from("Flag de aquisição da máscara do remake.")),
            },
        );
    }

    let statues = data
        .statues
        .iter()
        .map(|statue| {
            let mut all = vec![match statue.key.filter(|key| *key != 0.0) {
                Some(key) => keyed(hex(key), None, Some(1.0)),
                None => leaf(
                    Some("DefeatedEnemyNum.Enemy_Stalfos"),
                    None,
                    Some(1.0),
                    None,
                    None,
                ),
            }];
            all.extend(
                statue
                    .requires
                    .iter()
                    .map(|key| keyed(hex(*key), Some(EqValue::Bool(true)), None)),
            );
            row(
                &statue.actor,
                &enemy_name(&statue.actor),
                Some(Rule::All(AllRule { all })),
                None,
            )
        })
        .collect();
    add(
        checklist,
        mapping,
        "statues",
        "Estátuas de monstros",
        statues,
        Part::A,
        "boss",
        None,
    );

    let trials = TRIALS
        .iter()
        .map(|trial| {
            row(
                trial.id,
                trial.label,
                Some(leaf(Some(trial.result), None, None, None, None)),
                None,
            )
        })
        .collect();
    add(
        checklist,
        mapping,
        "trials",
        "Provações do Salão",
        trials,
        Part::A,
        "boss",
        None,
    );

    let rematches = data
        .rematches
        .iter()
        .map(|rematch| {
            let detect = rematch
                .completed
                .filter(|completed| *completed != 0.0)
                .map(|completed| leaf(None, Some(&hex(completed)), None, None, None));
            row(
                &rematch.actor.clone().unwrap_or_else(|| hex(rematch.id)),
                &rematch_name(rematch.id, rematch.actor.as_deref()),
                detect,
                None,
            )
        })
        .collect();
    add(
        checklist,
        mapping,
        "rematches",
        "Revanche dos chefes",
        rematches,
        Part::A,
        "boss",
        None,
    );

    let chest_prize = mapping
        .entries
        .get("heart_pieces.029")
        .and_then(|entry| entry.detect.clone());
    let mut minigame_rows = minigames();
    for entry in &mut minigame_rows {
        if entry.0 != "chest_game" {
            continue;
        }
        if let (Some(prize), Some(own)) = (chest_prize.clone(), entry.2.clone()) {
            entry.2 = Some(Rule::Any(AnyRule {
                any: vec![prize, own],
            }));
        }
    }
    add(
        checklist,
        mapping,
        "minigames",
        "Minijogos",
        minigame_rows,
        Part::B,
        "key_items",
        None,
    );

    add(
        checklist,
        mapping,
        "side_events",
        "Eventos e descobertas",
        side_events(),
        Part::B,
        "side_quest",
        None,
    );

    let beans = [
        ("KokiriForest", "Floresta Kokiri"),
        ("LostWood01", "Bosque Perdido"),
        ("LostWood02", "Bosque Perdido"),
        ("Graveyard", "Cemitério"),
        ("ZoraRiver", "Rio Zora"),
        ("LakeHylia", "Lago Hylia"),
        ("DeathMountainTrail", "Trilha da Montanha da Morte"),
        ("DeathMountainCrater", "Cratera da Montanha da Morte"),
        ("GerudoValley", "Vale Gerudo"),
        ("DesertColossus", "Colosso do Deserto"),
    ]
    .iter()
    .map(|(key, region)| {
        row(
            key,
            region,
            Some(done(&format!("Gimmick_MagicBeanSoil_{key}"))),
            Some(region),
        )
    })
    .collect();
    add(
        checklist,
        mapping,
        "bean_spots",
        "Locais de feijão mágico",
        beans,
        Part::B,
        "key_items",
        None,
    );

    let poes = (1..=10)
        .map(|index| {
            let number = format!("{index:02}");
            row(
                &number,
                &format!("Big Poe {number}"),
                Some(Rule::Any(AnyRule {
                    any: vec![
                        done(&format!("HyruleField_Defeat_BigPoe_{number}")),
                        leaf(Some("GhostShop_CouponNum"), None, Some(1000.0), None, None),
                    ],
                })),
                local_name("HyruleField"),
            )
        })
        .collect();
    add(
        checklist,
        mapping,
        "big_poe_spots",
        "Big Poes do Campo de Hyrule",
        poes,
        Part::B,
        "boss",
        Some(|_: &str| Some(String::from(BIG_POE_HINT))),
    );

    let stones = GOSSIP_STONE_GROUPS
        .iter()
        .flat_map(|(flag, region, count)| {
            (1..=*count).map(move |index| {
                let id = format!("{flag}_{index:02}");
                row(
                    &id,
                    &format!("Pedra falante {index}"),
                    Some(done(&format!("BlewOcarinaByGossipStone.GOSSIP_{id}"))),
                    local_name(region),
                )
            })
        })
        .collect();
    add(
        checklist,
        mapping,
        "gossip_stones",
        "Pedras falantes",
        stones,
        Part::B,
        "key_items",
        Some(|_: &str| Some(String::from(GOSSIP_STONE_HINT))),
    );

    let mut rooms: Vec<(String, &str, String)> = vec![
        (
            String::from("IceCavern_Room06_SilverRupeeGet"),
            "IceCavern",
            String::from("06"),
        ),
        (
            String::from("BottomOfTheWell_Level_Room_09_A_SilverRupee_GetAll"),
            "BottomOfTheWell",
            String::from("09"),
        ),
    ];
    for room in ["02", "06", "09"] {
        rooms.push((
            format!("GerudoTrainingGround_Dungeon_Room{room}_SilverRupee"),
            "GerudoTrainingGround",
            String::from(room),
        ));
    }
    for room in ["03", "10", "14", "16"] {
        rooms.push((
            format!("InsideGanonCastle_Dungeon_Room{room}_SilverRupee"),
            "InsideGanonCastle",
            String::from(room),
        ));
    }
    let silver = rooms
        .iter()
        .map(|(flag, region, room)| {
            row(
                flag,
                &format!("Rupees prateadas {room}"),
                Some(done(flag)),
                local_name(region),
            )
        })
        .collect();
    add(
        checklist,
        mapping,
        "silver_rupees",
        "Desafios das rupees prateadas",
        silver,
        Part::B,
        "key_items",
        None,
    );

    let cows = vec![
        row(
            "house",
            "Vaca para a casa de Link",
            Some(done("HavePlayedEvent.Animal_Cow_LinkHouse_GiveMilk")),
            local_name("KokiriForest"),
        ),
        row(
            "milk",
            "Toque para uma vaca e ganhe leite",
            Some(done("HavePlayedEvent.Animal_Cow_GiveMilk")),
            None,
        ),
    ];
    add(
        checklist,
        mapping,
        "cow_rewards",
        "Vacas e leite",
        cows,
        Part::B,
        "key_items",
        Some(|suffix: &str| {
            Some(String::from(if suffix == "house" {
                "Toque a Canção de Epona ao lado da vaca na casa de Link, na Floresta Kokiri, e pegue o leite."
            } else {
                "Toque a Canção de Epona ao lado de qualquer vaca para ganhar leite."
            }))
        }),
    );

    let chests = data
        .chests
        .iter()
        .map(|chest| {
            let chapter = chest
                .stage
                .as_deref()
                .filter(|stage| !stage.is_empty())
                .map(|stage| {
                    local_name(stage)
                        .map(str::to_string)
                        .unwrap_or_else(|| item_text(stage))
                });
            row(
                &hex(chest.hash),
                &chest
                    .item
                    .as_deref()
                    .filter(|item| !item.is_empty())
                    .map(item_text)
                    .unwrap_or_else(|| String::from("Baú do tesouro")),
                Some(keyed(hex(chest.hash), None, None)),
                chapter.as_deref(),
            )
        })
        .collect();
    add(
        checklist,
        mapping,
        "chests",
        "Baús",
        chests,
        Part::B,
        "key_items",
        Some(|_: &str| Some(String::from("Abra o baú indicado no mapa da região."))),
    );

    for (id, label, rows, kind, automatic) in [
        (
            "fairy_thoughts",
            "Pensamentos de fada",
            &data.notes,
            "Pensamento de fada",
            true,
        ),
        (
            "scarecrow_spots",
            "Chamadas de Pierre",
            &data.scarecrows,
            "Chamado de Pierre",
            true,
        ),
        (
            "grottos",
            "Entradas de grutas",
            &data.grottos,
            "Entrada de gruta",
            false,
        ),
    ] {
        let entries = rows
            .iter()
            .enumerate()
            .map(|(index, placement)| {
                let chapter = placement
                    .stage
                    .as_deref()
                    .filter(|stage| !stage.is_empty())
                    .map(|stage| {
                        local_name(stage)
                            .map(str::to_string)
                            .unwrap_or_else(|| item_text(stage))
                    });
                row(
                    &hex(placement.hash),
                    &format!(
                        "{kind} {}",
                        placement
                            .item
                            .as_deref()
                            .map(str::to_string)
                            .unwrap_or_else(|| (index + 1).to_string())
                    ),
                    automatic.then(|| keyed(hex(placement.hash), None, None)),
                    chapter.as_deref(),
                )
            })
            .collect();
        add(
            checklist,
            mapping,
            id,
            label,
            entries,
            Part::B,
            "key_items",
            if automatic {
                None
            } else {
                Some(|_: &str| {
                    Some(String::from(
                        "Entre na gruta indicada no mapa da região e marque como concluída aqui.",
                    ))
                })
            },
        );
    }
}

fn js_number(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Int(value) => Some(*value as f64),
        Value::UInt(value) => Some(*value as f64),
        Value::Float(value) => Some(*value as f64),
        _ => None,
    }
}

fn numeric(value: Option<&Value>) -> Option<f64> {
    js_number(value).filter(|number| number.is_finite())
}

fn int64(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Int64(value) if (0..=9_007_199_254_740_991).contains(value) => Some(*value as f64),
        Value::UInt64(value) if *value <= 9_007_199_254_740_991 => Some(*value as f64),
        _ => None,
    }
}

const MASK_STEPS: &[&[&str]] = &[
    &["NotReady", "Ready", "Step01", "Step01_Hint"],
    &["Step02", "Step03", "Step03_Hint"],
    &["Step04", "Step05", "Step05_Hint"],
    &["Step06", "Step07", "Step07_Hint"],
    &["Step08", "Complete"],
];

pub const MASK_SALE_NAMES: [&str; 4] = ["Keaton Mask", "Skull Mask", "Spooky Mask", "Bunny Hood"];

fn mask_sales<'a>(get: &dyn Fn(&str) -> Option<&'a Value>) -> Option<f64> {
    let sold_by_step = match js_number(get("Step_SubEvent_MaskSalesman")) {
        Some(step) => MASK_STEPS
            .iter()
            .position(|steps| {
                steps
                    .iter()
                    .any(|name| murmur3_str(name) == js_to_uint32(step))
            })
            .map(|index| index as f64)
            .unwrap_or(-1.0),
        None => -1.0,
    };
    let evidence = [
        get("IsGet.Armor_Child_Mask_Skull") == Some(&Value::Bool(true)),
        get("IsGet.Armor_Child_Mask_Spooky") == Some(&Value::Bool(true)),
        get("IsGet.Armor_Child_Mask_Bunny") == Some(&Value::Bool(true)),
        get("IsAfterSell_Mask_Bunny") == Some(&Value::Bool(true))
            || get("IsGet.Armor_Child_Mask_Truth") == Some(&Value::Bool(true)),
    ];
    let sold_by_evidence = evidence
        .iter()
        .rposition(|sold| *sold)
        .map(|index| index as f64 + 1.0)
        .unwrap_or(0.0);
    if sold_by_step < 0.0 && sold_by_evidence == 0.0 {
        return None;
    }
    Some(sold_by_step.max(sold_by_evidence))
}

pub fn rupees_key() -> u32 {
    murmur3_str("PlayerStatus.CurrentRupee")
}

pub const PLAY_TIME: u32 = 0xe573_f564;

pub struct ActionTotals {
    pub jumps: u32,
    pub rolls: u32,
    pub swings: u32,
}

pub const ACTION_TOTALS: ActionTotals = ActionTotals {
    jumps: 0xa645_4431,
    rolls: 0x4ac3_ff5d,
    swings: 0x2a24_450a,
};

pub fn companion_progress(data: &CompanionData, save: &GameDataFile) -> CompanionProgress {
    let get = |name: &str| -> Option<&Value> {
        key_of(Some(name), None)
            .and_then(|key| save.entry(key))
            .map(|entry| &entry.value)
    };
    let get_key = |key: u32| numeric(save.entry(key).map(|entry| &entry.value));
    let counters: Vec<f64> = data
        .enemy_counters
        .iter()
        .filter_map(|key| get_key(js_to_uint32(*key)))
        .collect();
    let complete = murmur3_str("Complete") as f64;
    let not_ready = murmur3_str("NotReady") as f64;
    CompanionProgress {
        rupees: get_key(rupees_key()),
        play_seconds: get_key(PLAY_TIME),
        jumps: int64(save.entry(ACTION_TOTALS.jumps).map(|entry| &entry.value)),
        rolls: int64(save.entry(ACTION_TOTALS.rolls).map(|entry| &entry.value)),
        swings: int64(save.entry(ACTION_TOTALS.swings).map(|entry| &entry.value)),
        enemies: (!counters.is_empty()).then(|| counters.iter().sum()),
        visited: LOCAL_NAMES
            .iter()
            .filter(|(stage, _)| {
                get(&format!("IsVisitLocation.{stage}")) == Some(&Value::Bool(true))
            })
            .map(|(stage, _)| (*stage).to_string())
            .collect(),
        mask_sales: mask_sales(&get),
        minigame_scores: BEST_SHOT
            .iter()
            .map(|(id, name)| ((*id).to_string(), numeric(get(name))))
            .collect(),
        trials: TRIALS
            .iter()
            .map(|trial| TrialProgress {
                id: trial.id.to_string(),
                label: trial.label.to_string(),
                done: get(trial.result) == Some(&Value::Bool(true)),
                frames: numeric(get(trial.time)),
            })
            .collect(),
        rematches: data
            .rematches
            .iter()
            .map(|rematch| {
                let key = rematch
                    .time_keys
                    .iter()
                    .find(|time| time.field == murmur3_str("BestTimeFrame") as f64)
                    .map(|time| time.key);
                RematchProgress {
                    id: format!(
                        "rematches.{}",
                        rematch.actor.clone().unwrap_or_else(|| hex(rematch.id))
                    ),
                    frames: key.and_then(|key| get_key(js_to_uint32(key))),
                }
            })
            .collect(),
        chapters: CHAPTERS
            .iter()
            .map(|chapter| ChapterProgress {
                id: chapter.id.to_string(),
                title: chapter.title.to_string(),
                stages: chapter
                    .stages
                    .iter()
                    .map(|(name, label)| {
                        let value = js_number(get(&format!("Step_{name}")));
                        StageProgress {
                            label: (*label).to_string(),
                            done: value == Some(complete),
                            started: value.is_some_and(|number| number != not_ready),
                        }
                    })
                    .collect(),
            })
            .collect(),
    }
}
