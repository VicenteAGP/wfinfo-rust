//! Equipment (Primes y partes) y reliquias. Usa los mismos archivos que WFInfo C#:
//! eqmt_data.json (con tu progreso) y relic_data.json.
use crate::storage;
use chrono::{DateTime, Duration, Local};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

const EQMT_FILE: &str = "eqmt_data.json";
const RELIC_FILE: &str = "relic_data.json";
const FILTERED_URL: &str = "https://api.warframestat.us/wfinfo/filtered_items";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Part {
    #[serde(default)]
    pub owned: u32,
    #[serde(default)]
    pub vaulted: bool,
    #[serde(default)]
    pub count: u32,
    #[serde(default)]
    pub ducats: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Prime {
    #[serde(default)]
    pub vaulted: bool,
    #[serde(default, rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub mastered: bool,
    #[serde(default)]
    pub parts: BTreeMap<String, Part>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Relic {
    #[serde(default)]
    pub vaulted: bool,
    pub rare1: Option<String>,
    pub uncommon1: Option<String>,
    pub uncommon2: Option<String>,
    pub common1: Option<String>,
    pub common2: Option<String>,
    pub common3: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rarity {
    Common,
    Uncommon,
    Rare,
}

impl Relic {
    /// Premios con su rareza.
    pub fn drops(&self) -> Vec<(Rarity, &str)> {
        let slots = [
            (Rarity::Rare, &self.rare1),
            (Rarity::Uncommon, &self.uncommon1),
            (Rarity::Uncommon, &self.uncommon2),
            (Rarity::Common, &self.common1),
            (Rarity::Common, &self.common2),
            (Rarity::Common, &self.common3),
        ];
        slots.into_iter().filter_map(|(r, n)| n.as_deref().map(|n| (r, n))).collect()
    }
}

/// Probabilidad de cada premio según el refinamiento (Intact o Radiant).
pub fn chance(rarity: Rarity, radiant: bool) -> f64 {
    match (rarity, radiant) {
        (Rarity::Common, false) => 0.2533,
        (Rarity::Uncommon, false) => 0.11,
        (Rarity::Rare, false) => 0.02,
        (Rarity::Common, true) => 0.1667,
        (Rarity::Uncommon, true) => 0.20,
        (Rarity::Rare, true) => 0.10,
    }
}

pub type Equipment = BTreeMap<String, Prime>;
/// era -> nombre de reliquia -> reliquia
pub type Relics = BTreeMap<String, BTreeMap<String, Relic>>;

fn read_map(file: &str) -> Option<Map<String, Value>> {
    let text = std::fs::read_to_string(storage::app_dir().join(file)).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

fn timestamp_of(map: &Map<String, Value>) -> Option<DateTime<Local>> {
    map.get("timestamp")?.as_str()?.parse().ok()
}

pub fn load_local() -> (Equipment, Relics, bool) {
    let mut eq = Equipment::new();
    let mut fresh = false;
    if let Some(mut map) = read_map(EQMT_FILE) {
        fresh = timestamp_of(&map).is_some_and(|t| Local::now() - t < Duration::hours(12));
        map.remove("timestamp");
        for (k, v) in map {
            if let Ok(p) = serde_json::from_value(v) {
                eq.insert(k, p);
            }
        }
    }
    let mut relics = Relics::new();
    if let Some(mut map) = read_map(RELIC_FILE) {
        map.remove("timestamp");
        for (era, v) in map {
            if let Ok(r) = serde_json::from_value(v) {
                relics.insert(era, r);
            }
        }
    }
    let fresh = fresh && !relics.is_empty();
    (eq, relics, fresh)
}

pub fn save_equipment(eq: &Equipment) {
    let mut map = Map::new();
    for (k, v) in eq {
        map.insert(k.clone(), serde_json::to_value(v).unwrap());
    }
    map.insert("timestamp".into(), Value::String(Local::now().to_rfc3339()));
    storage::save(EQMT_FILE, &map);
}

/// Descarga filtered_items y fusiona sin pisar `owned` ni `mastered`.
pub async fn refresh(mut eq: Equipment) -> Result<(Equipment, Relics), reqwest::Error> {
    let all: Value = reqwest::get(FILTERED_URL).await?.json().await?;

    let mut relics = Relics::new();
    if let Some(eras) = all["relics"].as_object() {
        for (era, list) in eras {
            if let Ok(r) = serde_json::from_value(list.clone()) {
                relics.insert(era.clone(), r);
            }
        }
    }

    if let Some(items) = all["eqmt"].as_object() {
        for (key, item) in items {
            let name = key.find("Prime").map_or(key.as_str(), |i| &key[..i + 5]).to_string();
            let prime = eq.entry(name).or_default();
            prime.vaulted = item["vaulted"].as_bool().unwrap_or(false);
            prime.kind = item["type"].as_str().unwrap_or_default().to_string();
            if let Some(parts) = item["parts"].as_object() {
                for (pname, p) in parts {
                    let part = prime.parts.entry(pname.clone()).or_default();
                    part.vaulted = p["vaulted"].as_bool().unwrap_or(false);
                    part.count = p["count"].as_u64().unwrap_or(1) as u32;
                    part.ducats = p["ducats"].as_u64().unwrap_or(0) as u32;
                }
            }
        }
    }

    save_equipment(&eq);
    let mut rmap = Map::new();
    for (era, list) in &relics {
        rmap.insert(era.clone(), serde_json::to_value(list).unwrap());
    }
    rmap.insert("timestamp".into(), Value::String(Local::now().to_rfc3339()));
    storage::save(RELIC_FILE, &rmap);
    Ok((eq, relics))
}

/// Tipo mostrado en la UI (Centinelas y skins -> Companion, Arch* -> Archwing).
pub fn display_type(kind: &str) -> String {
    if kind.contains("Sentinel") || kind.contains("Skin") {
        "Companion".into()
    } else if kind.contains("Arch") {
        "Archwing".into()
    } else {
        kind.to_string()
    }
}
