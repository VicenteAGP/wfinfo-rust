//! Catálogo de Warframes/armas no-Prime (WFCD/warframe-items), con caché de 7 días.
use crate::storage;
use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime};

const CACHE_FILE: &str = "non_prime_catalog.json";
const CACHE_LIFETIME: Duration = Duration::from_secs(7 * 24 * 3600);
pub const SOURCES: [&str; 10] = ["Warframes", "Primary", "Secondary", "Melee", "Archwing", "Arch-Gun", "Arch-Melee", "Pets", "Sentinels", "SentinelWeapons"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogItem {
    #[serde(rename = "Name")]
    pub name: String,
    #[serde(rename = "Category")]
    pub category: String,
    #[serde(rename = "Tradable")]
    pub tradable: bool,
}

fn cache_is_fresh() -> bool {
    std::fs::metadata(storage::app_dir().join(CACHE_FILE))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < CACHE_LIFETIME)
}

pub async fn get_items(force_refresh: bool) -> Vec<CatalogItem> {
    if !force_refresh && cache_is_fresh() {
        let cached: Vec<CatalogItem> = storage::load(CACHE_FILE);
        // Una caché anterior a las categorías extra se vuelve a descargar.
        if cached.iter().any(|i| i.category == "Pets") {
            return cached;
        }
    }
    let client = reqwest::Client::builder().user_agent("WFInfo-custom/1.0").build().unwrap();
    let mut result = Vec::new();
    for source in SOURCES {
        let url = format!("https://raw.githubusercontent.com/WFCD/warframe-items/master/data/json/{source}.json");
        let items: Vec<serde_json::Value> = match client.get(&url).send().await.and_then(|r| r.error_for_status()) {
            Ok(r) => r.json().await.unwrap_or_default(),
            Err(e) => {
                eprintln!("catálogo: falló {source}: {e}");
                continue;
            }
        };
        for item in items {
            let Some(name) = item["name"].as_str().filter(|n| !n.is_empty()) else { continue };
            if name.contains("Prime") {
                continue; // los Prime viven en Equipment
            }
            result.push(CatalogItem {
                name: name.to_string(),
                category: source.to_string(),
                tradable: item["tradable"].as_bool().unwrap_or(false),
            });
        }
    }
    result.sort_by(|a, b| a.name.cmp(&b.name));
    if !result.is_empty() {
        storage::save(CACHE_FILE, &result);
    }
    result
}
