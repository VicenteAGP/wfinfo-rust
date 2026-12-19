//! Maestría: port de Mastery.xaml.cs. Lista los Primes completos y sin dominar
//! y calcula cuánta XP aportarían para el siguiente rango de maestría.
use crate::equipment::{Equipment, display_type};
use crate::storage;

const XP_WARFRAME: u64 = 6000;
const XP_WEAPON: u64 = 3000;
const RANK_FILE: &str = "mastery_rank.json";
const OTHER_FILE: &str = "mastery_other.json";
/// Puntos totales de MR30 (2500 · 30²).
pub const MAX_XP: u64 = 2_250_000;

pub fn load_other() -> u64 {
    storage::load(OTHER_FILE)
}

pub fn save_other(v: u64) {
    storage::save(OTHER_FILE, &v);
}

/// Puntos de maestría de un Prime según su categoría.
pub fn prime_xp(category: &str, name: &str) -> u64 {
    match category {
        "Warframes" | "Companion" => XP_WARFRAME,
        "Archwing" if name.starts_with("Odonata") => XP_WARFRAME,
        _ => XP_WEAPON,
    }
}

/// Puntos totales necesarios para tener `rank` (2500 · rango²).
pub fn xp_for_rank(rank: u32) -> u64 {
    2500 * (rank as u64) * (rank as u64)
}

/// Rango alcanzado con `xp` puntos totales.
pub fn rank_for(xp: u64) -> u32 {
    let mut r = ((xp / 2500) as f64).sqrt() as u32;
    while xp_for_rank(r + 1) <= xp {
        r += 1;
    }
    while r > 0 && xp_for_rank(r) > xp {
        r -= 1;
    }
    r
}

pub struct Candidate {
    pub name: String,
    pub category: String,
    pub xp: u64,
}

pub struct Summary {
    pub xp_to_next: u64,
    pub available: u64,
    pub items: Vec<Candidate>,
}

pub fn load_rank() -> u32 {
    storage::load(RANK_FILE)
}

pub fn save_rank(rank: u32) {
    storage::save(RANK_FILE, &rank);
}

/// XP necesaria para pasar de `rank` a `rank + 1` (2500 · rango²).
pub fn xp_to_next(rank: u32) -> u64 {
    let r = rank as u64;
    2500 * (r + 1) * (r + 1) - 2500 * r * r
}

pub fn summarize(eq: &Equipment, rank: u32) -> Summary {
    let mut items = Vec::new();
    for (name, prime) in eq {
        let count: u32 = prime.parts.values().map(|p| p.count).sum();
        let owned: u32 = prime.parts.values().map(|p| p.owned.min(p.count)).sum();
        if prime.mastered || count == 0 || owned < count {
            continue;
        }
        let category = display_type(&prime.kind);
        let xp = prime_xp(&category, name);
        items.push(Candidate { name: name.clone(), category, xp });
    }
    let available = items.iter().map(|c| c.xp).sum();
    Summary { xp_to_next: xp_to_next(rank), available, items }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::equipment::{Part, Prime};

    #[test]
    fn xp_and_filtering() {
        assert_eq!(xp_to_next(0), 2500);
        assert_eq!(xp_to_next(10), 52_500);
        assert_eq!(rank_for(0), 0);
        assert_eq!(rank_for(2500), 1);
        assert_eq!(rank_for(9999), 1);
        assert_eq!(rank_for(10_000), 2);
        assert_eq!(rank_for(MAX_XP), 30);
        let part = |owned| Part { owned, count: 1, ..Default::default() };
        let mut eq = Equipment::new();
        let mk = |kind: &str, mastered, owned| {
            let mut p = Prime { kind: kind.into(), mastered, ..Default::default() };
            p.parts.insert("a".into(), part(owned));
            p
        };
        eq.insert("A Prime".into(), mk("Warframes", false, 1));
        eq.insert("B Prime".into(), mk("Primary", false, 1));
        eq.insert("C Prime".into(), mk("Primary", true, 1));
        eq.insert("D Prime".into(), mk("Primary", false, 0));
        let s = summarize(&eq, 0);
        assert_eq!(s.items.len(), 2);
        assert_eq!(s.available, 9000);
    }
}
