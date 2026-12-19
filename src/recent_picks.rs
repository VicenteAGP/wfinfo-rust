//! Últimas 8 recompensas elegidas (recent_picks.json), mismo formato que la versión C#.
use crate::storage;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

const FILE: &str = "recent_picks.json";
const MAX_ITEMS: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    #[serde(rename = "Name")]
    pub name: String,
    #[serde(rename = "When")]
    pub when: DateTime<Local>,
}

pub fn items() -> Vec<Entry> {
    storage::load(FILE)
}

pub fn add(name: &str) {
    let mut v = items();
    v.insert(0, Entry { name: name.to_string(), when: Local::now() });
    v.truncate(MAX_ITEMS);
    storage::save(FILE, &v);
}
