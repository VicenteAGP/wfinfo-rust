//! Ítems del catálogo no-Prime marcados manualmente como "poseídos" (catalog_owned.json).
use crate::storage;
use std::collections::BTreeSet;

const FILE: &str = "catalog_owned.json";

pub fn is_owned(name: &str) -> bool {
    storage::load::<BTreeSet<String>>(FILE).contains(name)
}

pub fn set_owned(name: &str, owned: bool) {
    let mut set: BTreeSet<String> = storage::load(FILE);
    if owned {
        set.insert(name.to_string());
    } else {
        set.remove(name);
    }
    storage::save(FILE, &set);
}
