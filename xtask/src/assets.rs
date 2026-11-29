use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use image::codecs::webp::WebPEncoder;
use image::imageops::FilterType;
use image::{ExtendedColorType, ImageFormat};
use regex::Regex;

const ATLAS_SOURCE: &str =
    "https://raw.githubusercontent.com/antonioalvromero/Ocarina-Atlas/main/public/content/";
const WIKI_SOURCE: &str = "https://cdn.wikimg.net/en/zeldawiki/images/";
const REFERENCE_ORIGIN: &str = "https://zelda.mtwildwood.net";
const ICON_EDGE: u32 = 128;
const REFERENCE_LIMIT: usize = 2 * 1024 * 1024;

const AREAS: [&str; 3] = ["atlas", "items", "reference"];

static FETCH_INDEX: AtomicUsize = AtomicUsize::new(0);

const PALETTE: [(&str, &str); 10] = [
    ("#0d1f2e", "#e9d9a6"),
    ("#17344a", "#dcc98f"),
    ("#1f5577", "#d8be6c"),
    ("#8fd0ee", "#8c3f22"),
    ("#3f93c4", "#6e9fa6"),
    ("#e8f6ff", "#5b2a14"),
    ("#4f6475", "#8a7a5c"),
    ("#2f6b4f", "#6f8f3a"),
    ("#a14f3a", "#a14f3a"),
    ("#08131c", "#3b2412"),
];

const ITEMS: [(&str, &[&str]); 118] = [
    ("heart", &["Heart Icon"]),
    ("heart_piece", &["Piece of Heart Icon"]),
    ("heart_container", &["Piece of Heart Full Icon"]),
    ("gold_skulltula", &["Token Icon"]),
    ("chest", &["Treasure Chest Model"]),
    ("rupee", &["Green Rupee Icon"]),
    ("blue_rupee", &["Blue Rupee Icon"]),
    ("red_rupee", &["Red Rupee Icon"]),
    ("purple_rupee", &["Purple Rupee Icon"]),
    ("gold_rupee", &["Gold Rupee Icon"]),
    ("kokiri_sword", &["Kokiri Sword Icon"]),
    ("master_sword", &["Master Sword Icon"]),
    ("giants_knife", &["Giant's Knife Icon"]),
    ("biggorons_sword", &["Biggoron Sword Icon"]),
    ("deku_shield", &["Deku Shield Icon"]),
    ("hylian_shield", &["Hylian Shield Icon"]),
    ("mirror_shield", &["Mirror Shield Icon"]),
    ("kokiri_tunic_heros_clothes", &["Hero's Clothes Icon"]),
    ("goron_tunic", &["Goron Tunic Icon"]),
    ("zora_tunic", &["Zora Tunic Icon"]),
    ("iron_boots", &["Iron Boots Icon"]),
    ("hover_boots", &["Hover Boots Icon"]),
    ("fairy_slingshot", &["Fairy Slingshot Icon"]),
    ("fairy_bow", &["Fairy Bow Icon"]),
    ("fire_arrow", &["Fire Arrow Item Menu Icon"]),
    ("ice_arrow", &["Ice Arrow Item Menu Icon"]),
    ("light_arrow", &["Light Arrow Item Menu Icon"]),
    ("boomerang", &["Boomerang Icon"]),
    ("hookshot", &["Hookshot Icon"]),
    ("longshot", &["Longshot Icon"]),
    ("megaton_hammer", &["Megaton Hammer Item Menu Icon"]),
    ("gorons_bracelet", &["Goron Bracelet Icon"]),
    ("silver_gauntlets", &["Silver Gauntlets Icon"]),
    ("golden_gauntlets", &["Golden Gauntlets Icon"]),
    ("bomb_bag", &["Bomb Bag Icon"]),
    ("bombchus", &["Bombchu Icon"]),
    ("bomb", &["Bomb Icon"]),
    ("deku_sticks", &["Deku Stick Icon"]),
    ("deku_nuts", &["Deku Nut Icon"]),
    ("dins_fire", &["Din's Fire Icon"]),
    ("farores_wind", &["Farore's Wind Icon"]),
    ("nayrus_love", &["Nayru's Love Icon"]),
    ("double_magic", &["Gift of Doubled Magic Icon"]),
    ("lenses_of_truth", &["Lenses of Truth Icon"]),
    ("silver_scale", &["Silver Scale Icon"]),
    ("golden_scale", &["Golden Scale Icon"]),
    ("echo_gem", &["Echo Gem Icon"]),
    ("fairy_ocarina", &["Fairy Ocarina Icon"]),
    ("ocarina_of_time", &["Ocarina of Time Icon"]),
    ("magic_bean", &["Magic Beans Icon"]),
    ("gerudo_membership_card", &["Gerudo Pass Icon"]),
    ("business_scrub_seed", &["Business Scrub Seed Icon"]),
    ("keaton_mask", &["Keaton Mask Icon"]),
    ("skull_mask", &["Skull Mask Icon"]),
    ("spooky_mask", &["Spooky Mask Icon"]),
    ("bunny_hood", &["Bunny Hood Icon"]),
    ("mask_of_truth", &["Mask of Truth Icon"]),
    ("goron_mask", &["Goron Mask Icon"]),
    ("gerudo_mask", &["Gerudo Mask Icon"]),
    ("zora_mask", &["Zora Mask Icon"]),
    (
        "young_link",
        &["https://zelda.mtwildwood.net/img/items/fairy-kid-mask.png"],
    ),
    (
        "young_zelda",
        &["https://zelda.mtwildwood.net/img/items/princess-mask.png"],
    ),
    ("bottle", &["Empty Bottle Icon", "Bottle Icon"]),
    ("lon_lon_milk", &["Lon Lon Milk Icon"]),
    ("big_poe", &["Big Poe Icon"]),
    ("kokiri_wallet", &["Kokiri Wallet Icon"]),
    ("adults_wallet", &["Adult's Wallet Icon"]),
    ("giants_wallet", &["Giant's Wallet Icon"]),
    ("bigger_bomb_bag", &["Bigger Bomb Bag Icon"]),
    ("biggest_bomb_bag", &["Biggest Bomb Bag Icon"]),
    ("bigger_deku_seed_bag", &["Bigger Deku-Seed Bag Icon"]),
    ("biggest_deku_seed_bag", &["Biggest Deku-Seed Bag Icon"]),
    ("bigger_quiver", &["Bigger Quiver Icon"]),
    ("biggest_quiver", &["Biggest Quiver Icon"]),
    ("deku_stick_capacity_20", &["Bigger Deku-Stick Bag Icon"]),
    ("deku_stick_capacity_30", &["Biggest Deku-Stick Bag Icon"]),
    ("deku_nut_capacity_30", &["Bigger Deku-Nut Bag Icon"]),
    ("deku_nut_capacity_40", &["Biggest Deku-Nut Bag Icon"]),
    ("kokiris_emerald", &["Kokiri Emerald Icon"]),
    ("gorons_ruby", &["Goron Ruby Icon"]),
    ("zoras_sapphire", &["Zora Sapphire Icon"]),
    ("light_medallion", &["Light Medallion Icon"]),
    ("forest_medallion", &["Forest Medallion Icon"]),
    ("fire_medallion", &["Fire Medallion Icon"]),
    ("water_medallion", &["Water Medallion Icon"]),
    ("shadow_medallion", &["Shadow Medallion Icon"]),
    ("spirit_medallion", &["Spirit Medallion Icon"]),
    ("weird_egg", &["Weird Egg Icon"]),
    (
        "wake_up_cucco",
        &["https://zelda.mtwildwood.net/img/items/wake-up-cucco.png"],
    ),
    ("zeldas_letter", &["Zelda's Letter Icon"]),
    (
        "pocket_egg",
        &["https://zelda.mtwildwood.net/img/items/pocket-egg.png"],
    ),
    ("pocket_cucco", &["Pocket Cucco Icon"]),
    ("cojiro", &["Cojiro Icon"]),
    ("odd_mushroom", &["Odd Mushroom Icon"]),
    ("odd_potion", &["Odd Poultice Icon"]),
    ("poachers_saw", &["Poacher's Saw Icon"]),
    ("broken_gorons_sword", &["Broken Goron Sword Icon"]),
    ("prescription", &["Prescription Icon"]),
    ("eyeball_frog", &["Eyeball Frog Icon"]),
    ("worlds_finest_eye_drops", &["Specialty Eye Drops Icon"]),
    ("claim_check", &["Biggoron Receipt Icon"]),
    ("zeldas_lullaby", &["Zelda's Lullaby Icon"]),
    ("suns_song", &["Sun's Song Icon"]),
    ("eponas_song", &["Epona's Song Icon"]),
    ("sarias_song", &["Saria's Song Icon"]),
    ("song_of_time", &["Song of Time Icon"]),
    ("song_of_storms", &["Song of Storms Icon"]),
    ("minuet_of_forest", &["Minuet of the Forest Icon"]),
    ("prelude_of_light", &["Prelude of Light Icon"]),
    ("bolero_of_fire", &["Bolero of Fire Icon"]),
    ("serenade_of_water", &["Serenade of Water Icon"]),
    ("nocturne_of_shadow", &["Nocturne of Shadow Icon"]),
    ("requiem_of_spirit", &["Requiem of Spirit Icon"]),
    (
        "scarecrows_song",
        &["Scarecrow Song Icon", "Scarecrow's Song Icon"],
    ),
    ("dungeon_map", &["Dungeon Map Icon"]),
    ("compass", &["Compass Icon"]),
    ("boss_key", &["Boss Key Icon"]),
    ("small_key", &["Small Key Icon"]),
];

pub fn run(root: &Path, areas: &[String]) -> Result<(), String> {
    let wanted: Vec<&str> = match areas.is_empty() {
        true => AREAS.to_vec(),
        false => areas.iter().map(String::as_str).collect(),
    };
    for area in wanted {
        match area {
            "atlas" => atlas(root)?,
            "items" => items(root)?,
            "reference" => reference(root)?,
            other => return Err(format!("unknown area {other}")),
        }
    }
    Ok(())
}

fn atlas(root: &Path) -> Result<(), String> {
    let text = read(&root.join("data/atlas.json"))?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|err| format!("data/atlas.json: {err}"))?;
    let mut files = Vec::new();
    node_images(&value["map"], &mut files);
    for place in value["places"].as_array().into_iter().flatten() {
        for map in place["maps"].as_array().into_iter().flatten() {
            node_images(map, &mut files);
        }
    }
    for item in value["items"].as_array().into_iter().flatten() {
        for image in item["images"].as_array().into_iter().flatten() {
            if let Some(path) = image.as_str() {
                files.push(path.to_string());
            }
        }
    }
    let name = Regex::new(r"^[a-z0-9.-]+\.(webp|svg)$").expect("atlas image name");
    let mut seen = BTreeSet::new();
    let mut pending = Vec::new();
    for rel in files {
        if !seen.insert(rel.clone()) {
            continue;
        }
        if !rel.starts_with("images/atlas/") {
            return Err(format!("atlas image outside images/atlas: {rel}"));
        }
        let file = rel.rsplit('/').next().unwrap_or(rel.as_str()).to_string();
        if !name.is_match(&file) {
            return Err(format!("unexpected atlas image {rel}"));
        }
        let dest = root.join("assets").join(&rel);
        if present(&dest) {
            continue;
        }
        pending.push((rel, file, dest));
    }
    let missing = Mutex::new(Vec::new());
    pool(pending.len(), 12, |index| {
        let (rel, file, dest) = &pending[index];
        let bytes = match download(file)? {
            Some(bytes) => bytes,
            None => {
                if let Ok(mut list) = missing.lock() {
                    list.push(rel.clone());
                }
                return Ok(());
            }
        };
        let body = match file.ends_with(".svg") {
            true => restyle(&svg(file, &bytes)?).into_bytes(),
            false => {
                webp(file, &bytes)?;
                bytes
            }
        };
        write(dest, &body)
    })?;
    let missing = missing.into_inner().map_err(|_| "atlas lock".to_string())?;
    if !missing.is_empty() {
        eprintln!("referenced in data/atlas.json, missing in Ocarina Atlas:");
        for rel in &missing {
            eprintln!("  {rel}");
        }
        return Err(format!("{} atlas images missing", missing.len()));
    }
    println!("atlas {} images, {} fetched", seen.len(), pending.len());
    Ok(())
}

fn items(root: &Path) -> Result<(), String> {
    let dir = root.join("assets/images/items");
    fs::create_dir_all(&dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    let manifest = Mutex::new(BTreeMap::<String, (String, String)>::new());
    let missing = Mutex::new(Vec::new());
    pool(ITEMS.len(), 8, |index| {
        let (id, candidates) = ITEMS[index];
        for name in candidates {
            let file = format!("OoTNS2_{}.png", name.replace(' ', "_"));
            let hash = format!("{:x}", md5::compute(file.as_bytes()));
            let source = match name.starts_with("https://") {
                true => (*name).to_string(),
                false => format!("{WIKI_SOURCE}{}/{}/{file}", &hash[0..1], &hash[0..2]),
            };
            let dest = dir.join(format!("{id}.webp"));
            if present(&dest) {
                record(&manifest, id, format!("images/items/{id}.webp"), source);
                return Ok(());
            }
            let fetched = match fetch(&source, true) {
                Ok(fetched) => fetched,
                Err(err) => {
                    eprintln!("skip {id}: {err}");
                    continue;
                }
            };
            if fetched.status == 404 {
                continue;
            }
            if !(200..300).contains(&fetched.status) {
                eprintln!("skip {id}: {} {source}", fetched.status);
                continue;
            }
            let png = fetched.body;
            if png.len() < 8 || png[..8] != [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a] {
                return Err(format!("expected PNG at {source}"));
            }
            write(
                &dest,
                &icon(&png).map_err(|err| format!("{source}: {err}"))?,
            )?;
            record(&manifest, id, format!("images/items/{id}.webp"), source);
            return Ok(());
        }
        if let Ok(mut list) = missing.lock() {
            list.push(id.to_string());
        }
        Ok(())
    })?;
    let entries = manifest.into_inner().map_err(|_| "item lock".to_string())?;
    let rows = entries
        .iter()
        .map(|(id, (file, source))| {
            (
                id.clone(),
                vec![
                    ("file".to_string(), file.clone()),
                    ("source".to_string(), source.clone()),
                ],
            )
        })
        .collect::<Vec<_>>();
    write_manifest(&root.join("assets/item-images.json"), &rows)?;
    let missing = missing.into_inner().map_err(|_| "item lock".to_string())?;
    if !missing.is_empty() {
        eprintln!("no icon for {}", missing.join(" "));
    }
    println!("items {} icons, {} missing", entries.len(), missing.len());
    Ok(())
}

struct Card {
    group: &'static str,
    slug: String,
    name: String,
    image: String,
    detail: String,
}

fn reference(root: &Path) -> Result<(), String> {
    let dir = root.join("assets/images/reference");
    fs::create_dir_all(&dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    let mut cards = Vec::new();
    for group in ["enemies", "bosses", "places", "dungeons"] {
        let url = format!("{REFERENCE_ORIGIN}/en-gb/{group}/");
        let html = text(&url)?;
        let found = parse_cards(&html, group);
        println!("reference {group} {} cards", found.len());
        cards.extend(found);
    }
    let manifest = Mutex::new(BTreeMap::<String, (String, String, String)>::new());
    pool(cards.len(), 6, |index| {
        let card = &cards[index];
        let source = format!("{REFERENCE_ORIGIN}{}", card.image);
        let fetched = match fetch(&source, false) {
            Ok(fetched) => fetched,
            Err(err) => {
                eprintln!("skip {}: {err}", card.slug);
                return Ok(());
            }
        };
        if !(200..300).contains(&fetched.status) {
            eprintln!("skip {}: {} {source}", card.slug, fetched.status);
            return Ok(());
        }
        let bytes = fetched.body;
        if bytes.len() > REFERENCE_LIMIT {
            eprintln!("skip {}: larger than 2 MB", card.slug);
            return Ok(());
        }
        if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
            eprintln!("skip {}: not webp", card.slug);
            return Ok(());
        }
        let file = format!("images/reference/{}-{}.webp", card.group, card.slug);
        write(&root.join("assets").join(&file), &bytes)?;
        if let Ok(mut map) = manifest.lock() {
            map.insert(
                format!("{}:{}", card.group, card.slug),
                (
                    file,
                    card.name.clone(),
                    format!("{REFERENCE_ORIGIN}{}", card.detail),
                ),
            );
        }
        Ok(())
    })?;
    let entries = manifest
        .into_inner()
        .map_err(|_| "reference lock".to_string())?;
    let rows = entries
        .iter()
        .map(|(key, (file, name, source))| {
            (
                key.clone(),
                vec![
                    ("file".to_string(), file.clone()),
                    ("name".to_string(), name.clone()),
                    ("source".to_string(), source.clone()),
                ],
            )
        })
        .collect::<Vec<_>>();
    write_manifest(&root.join("assets/reference-images.json"), &rows)?;
    println!("reference {} images", entries.len());
    Ok(())
}

fn parse_cards(html: &str, group: &'static str) -> Vec<Card> {
    let card = Regex::new(
        r#"(?s)<a class="card"[^>]*href="([^"]+)"[^>]*>.*?<img src="([^"]+)" alt="([^"]+)"[^>]*>.*?</a>"#,
    )
    .expect("card pattern");
    let prefix = format!("/en-gb/{group}/");
    let mut out = Vec::new();
    for caps in card.captures_iter(html) {
        let (detail, image, name) = (&caps[1], &caps[2], &caps[3]);
        if !detail.starts_with(prefix.as_str()) || !image.starts_with("/img/") {
            continue;
        }
        let slug = detail
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default();
        if slug.is_empty() {
            continue;
        }
        out.push(Card {
            group,
            slug: slug.to_string(),
            name: name.to_string(),
            image: image.to_string(),
            detail: detail.to_string(),
        });
    }
    out
}

fn node_images(node: &serde_json::Value, out: &mut Vec<String>) {
    if let Some(path) = node["image"].as_str() {
        out.push(path.to_string());
    }
}

fn pool<F>(count: usize, workers: usize, f: F) -> Result<(), String>
where
    F: Fn(usize) -> Result<(), String> + Sync,
{
    let next = AtomicUsize::new(0);
    let error = Mutex::new(None::<String>);
    std::thread::scope(|scope| {
        for _ in 0..workers.min(count.max(1)) {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::SeqCst);
                if index >= count || error.lock().map(|slot| slot.is_some()).unwrap_or(true) {
                    break;
                }
                if let Err(message) = f(index) {
                    if let Ok(mut slot) = error.lock() {
                        slot.get_or_insert(message);
                    }
                    break;
                }
            });
        }
    });
    error
        .into_inner()
        .map_err(|_| "worker panicked".to_string())?
        .map_or(Ok(()), Err)
}

struct Fetched {
    status: u16,
    body: Vec<u8>,
}

fn fetch(url: &str, follow: bool) -> Result<Fetched, String> {
    let index = FETCH_INDEX.fetch_add(1, Ordering::SeqCst);
    let temp =
        std::env::temp_dir().join(format!("hyrule-xtask-{}-{index}.part", std::process::id()));
    let mut command = Command::new("curl");
    command
        .arg("-sS")
        .arg("--max-time")
        .arg("60")
        .arg("-o")
        .arg(&temp)
        .arg("-w")
        .arg("%{http_code}");
    if follow {
        command.arg("-L");
    }
    let output = command
        .arg(url)
        .output()
        .map_err(|err| format!("curl: {err}, install curl or add it to PATH"))?;
    let body = fs::read(&temp).unwrap_or_default();
    let _ = fs::remove_file(&temp);
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(match message.is_empty() {
            true => format!("curl {} for {url}", output.status.code().unwrap_or(-1)),
            false => format!("{url}: {message}"),
        });
    }
    let status = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .unwrap_or(0);
    Ok(Fetched { status, body })
}

fn download(file: &str) -> Result<Option<Vec<u8>>, String> {
    for folder in ["maps", "media"] {
        let url = format!("{ATLAS_SOURCE}{folder}/{file}");
        let fetched = fetch(&url, true)?;
        if fetched.status == 404 {
            continue;
        }
        if !(200..300).contains(&fetched.status) {
            return Err(format!("{} {url}", fetched.status));
        }
        return Ok(Some(fetched.body));
    }
    Ok(None)
}

fn text(url: &str) -> Result<String, String> {
    let fetched = fetch(url, true)?;
    if !(200..300).contains(&fetched.status) {
        return Err(format!("{} {url}", fetched.status));
    }
    String::from_utf8(fetched.body).map_err(|_| format!("{url} is not UTF-8"))
}

fn svg(file: &str, bytes: &[u8]) -> Result<String, String> {
    let source = String::from_utf8(bytes.to_vec()).map_err(|_| format!("{file} is not UTF-8"))?;
    let declaration = Regex::new(r"^<\?xml[^>]*\?>\s*").expect("xml declaration");
    let markup = declaration.replace(&source, "").into_owned();
    let unsafe_markup = Regex::new(r#"(?i)<script|<foreignObject|\son[a-z]+=|href="(https?:|//)"#)
        .expect("svg guard");
    if !markup.starts_with("<svg") || unsafe_markup.is_match(&markup) {
        return Err(format!("unsupported SVG {file}"));
    }
    Ok(markup)
}

fn restyle(markup: &str) -> String {
    let color = Regex::new(r"(?i)#[0-9a-f]{6}\b").expect("color pattern");
    color
        .replace_all(markup, |caps: &regex::Captures| {
            let hex = caps[0].to_lowercase();
            PALETTE
                .iter()
                .find(|(from, _)| *from == hex.as_str())
                .map(|(_, to)| (*to).to_string())
                .unwrap_or(hex)
        })
        .into_owned()
}

fn webp(file: &str, bytes: &[u8]) -> Result<(), String> {
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return Err(format!("unsupported image {file}"));
    }
    Ok(())
}

fn icon(png: &[u8]) -> Result<Vec<u8>, String> {
    let image = image::load_from_memory_with_format(png, ImageFormat::Png)
        .map_err(|err| err.to_string())?;
    let image = match image.width() > ICON_EDGE || image.height() > ICON_EDGE {
        true => image.resize(ICON_EDGE, ICON_EDGE, FilterType::CatmullRom),
        false => image,
    };
    let rgba = image.to_rgba8();
    let mut out = Vec::new();
    WebPEncoder::new_lossless(&mut out)
        .encode(
            rgba.as_raw(),
            rgba.width(),
            rgba.height(),
            ExtendedColorType::Rgba8,
        )
        .map_err(|err| err.to_string())?;
    Ok(out)
}

fn record(
    manifest: &Mutex<BTreeMap<String, (String, String)>>,
    id: &str,
    file: String,
    source: String,
) {
    if let Ok(mut map) = manifest.lock() {
        map.insert(id.to_string(), (file, source));
    }
}

fn write_manifest(path: &Path, rows: &[(String, Vec<(String, String)>)]) -> Result<(), String> {
    if rows.is_empty() {
        return write(path, b"{}\n");
    }
    let mut out = String::from("{\n");
    for (index, (key, fields)) in rows.iter().enumerate() {
        if index > 0 {
            out.push_str(",\n");
        }
        out.push_str(&format!("  {}: {{\n", quote(key)));
        for (position, (name, value)) in fields.iter().enumerate() {
            let comma = match position + 1 == fields.len() {
                true => "",
                false => ",",
            };
            out.push_str(&format!("    {}: {}{comma}\n", quote(name), quote(value)));
        }
        out.push_str("  }");
    }
    out.push_str("\n}\n");
    write(path, out.as_bytes())
}

fn quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

fn present(path: &Path) -> bool {
    fs::metadata(path)
        .map(|meta| meta.is_file() && meta.len() > 0)
        .unwrap_or(false)
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| format!("{}: {err}", parent.display()))?;
    }
    fs::write(path, bytes).map_err(|err| format!("{}: {err}", path.display()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn restyle_recolors_known_colors_and_keeps_others() {
        let markup = r##"<svg fill="#0D1F2E"><rect fill="#123456"/></svg>"##;
        assert_eq!(
            super::restyle(markup),
            r##"<svg fill="#e9d9a6"><rect fill="#123456"/></svg>"##
        );
    }

    #[test]
    fn quote_escapes_quotes_and_backslashes() {
        assert_eq!(super::quote(r#"a"b\c"#), r#""a\"b\\c""#);
    }

    #[test]
    fn parse_cards_keeps_only_own_group_links_with_images() {
        let html = concat!(
            r#"<a class="card" href="/en-gb/enemies/deku-baba/"><img src="/img/enemies/deku-baba.webp" alt="Deku Baba"></a>"#,
            r#"<a class="card" href="/en-gb/bosses/king-dodongo/"><img src="/img/bosses/king-dodongo.webp" alt="King Dodongo"></a>"#,
            r#"<a class="card" href="/en-gb/enemies/no-image/"><span>No image</span></a>"#,
        );
        let found = super::parse_cards(html, "enemies");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].slug, "deku-baba");
        assert_eq!(found[0].name, "Deku Baba");
        assert_eq!(found[0].image, "/img/enemies/deku-baba.webp");
        assert_eq!(found[0].detail, "/en-gb/enemies/deku-baba/");
    }

    #[test]
    fn icon_fits_inside_the_edge_and_keeps_small_icons() {
        let source = image::RgbaImage::from_pixel(400, 200, image::Rgba([1, 2, 3, 4]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(source)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .expect("png");
        let out = super::icon(&png).expect("icon");
        let decoded =
            image::load_from_memory_with_format(&out, image::ImageFormat::WebP).expect("webp");
        assert!(decoded.width() <= super::ICON_EDGE && decoded.height() <= super::ICON_EDGE);
        assert_eq!((decoded.width(), decoded.height()), (128, 64));
    }

    #[test]
    fn webp_rejects_non_riff_bytes() {
        assert!(super::webp("floor.webp", b"<svg></svg>").is_err());
        assert!(super::webp("floor.webp", b"RIFF1234WEBP").is_ok());
    }
}
