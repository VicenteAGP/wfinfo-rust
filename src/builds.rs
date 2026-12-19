//! Planificador de builds: datos de mods/armas/warframes (WFCD warframe-items),
//! cálculo de capacidad con polaridades, Forma y Reactor.
use serde::{Deserialize, Serialize};

const FILE: &str = "builds_data.json";
const BASE: &str = "https://raw.githubusercontent.com/WFCD/warframe-items/master/data/json";

pub const KINDS: [&str; 4] = ["Warframe", "Primaria", "Secundaria", "Cuerpo a cuerpo"];
pub const POLS: [&str; 8] = ["none", "madurai", "vazarin", "naramon", "zenurik", "unairu", "penjaga", "umbra"];

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Item {
    pub name: String,
    pub kind: usize,
    pub sub: String,
    pub pols: Vec<String>,
    pub aura: String,
    pub exilus_pol: String,
    pub stats: Vec<(String, f64)>,
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Arcane {
    pub name: String,
    pub kind: usize,
    pub stats: Vec<String>,
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Mod {
    pub utility: bool,
    pub name: String,
    pub pol: String,
    pub drain: i32,
    pub max_rank: u8,
    pub compat: String,
    pub kind: String,
    pub stats: Vec<String>,
}

/// Equipo que no se usa en builds (Archwing, compañeros, Necramech) pero sí en el seguimiento de equipamiento.
#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Extra {
    pub name: String,
    pub cat: String,
    pub group: String,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Data {
    pub extras: Vec<Extra>,
    pub items: Vec<Item>,
    pub mods: Vec<Mod>,
    pub arcanes: Vec<Arcane>,
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Build {
    pub name: String,
    pub item: String,
    pub kind: usize,
    pub pols: Vec<String>,
    pub slots: Vec<Option<(String, u8)>>,
    pub aura: Option<(String, u8)>,
    pub exilus: Option<(String, u8)>,
    pub exilus_pol: String,
    /// Polaridad del slot de aura ("" = la de fábrica del warframe).
    pub aura_pol: String,
    pub arcanes: Vec<Option<(String, u8)>>,
    pub reactor: bool,
}

/// Polaridad efectiva del slot de aura.
pub fn aura_pol_of(b: &Build, item: &Item) -> String {
    if b.aura_pol.is_empty() { item.aura.clone() } else { b.aura_pol.clone() }
}

/// Set de equipo: nombres de builds guardadas.
#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Set {
    pub name: String,
    pub parts: [String; 4],
}

pub const BUILDS_FILE: &str = "builds_rs.json";
pub const SETS_FILE: &str = "sets_rs.json";

impl Build {
    pub fn new(item: &Item) -> Build {
        let mut pols: Vec<String> = item.pols.clone();
        pols.truncate(8);
        while pols.len() < 8 {
            pols.push("none".into());
        }
        let exilus_pol = if item.exilus_pol.is_empty() { "none".into() } else { item.exilus_pol.clone() };
        let n_arc = if item.kind == 0 { 2 } else { 1 };
        Build { name: String::new(), item: item.name.clone(), kind: item.kind, pols, slots: vec![None; 8], aura: None, exilus: None, aura_pol: String::new(), exilus_pol, arcanes: vec![None; n_arc], reactor: true }
    }

    /// Normaliza builds guardadas con versiones antiguas.
    pub fn fix(&mut self) {
        if self.exilus_pol.is_empty() {
            self.exilus_pol = "none".into();
        }
        let n = if self.kind == 0 { 2 } else { 1 };
        self.arcanes.resize(n, None);
    }
}

fn client() -> reqwest::Client {
    reqwest::Client::builder().user_agent("WFInfo-custom/1.0").build().unwrap()
}

fn run_blocking<T: Send + 'static>(f: impl std::future::Future<Output = T> + Send + 'static) -> Option<T> {
    std::thread::spawn(move || tokio::runtime::Builder::new_current_thread().enable_all().build().ok().map(|rt| rt.block_on(f)))
        .join()
        .ok()
        .flatten()
}

async fn get_json(name: &str) -> Option<Vec<serde_json::Value>> {
    let txt = client().get(format!("{BASE}/{name}.json")).send().await.ok()?.text().await.ok()?;
    serde_json::from_str(&txt).ok()
}

fn pol_of(v: &serde_json::Value) -> String {
    v.as_str().unwrap_or("").to_lowercase()
}

async fn download() -> Data {
    let mut data = Data::default();
    for (kind, file) in [(0usize, "Warframes"), (1, "Primary"), (2, "Secondary"), (3, "Melee")] {
        let Some(list) = get_json(file).await else { continue };
        for v in list {
            let sub = v["type"].as_str().unwrap_or("").to_string();
            if sub.contains("Component") || sub == "Necramech" || v["name"].as_str().is_none() {
                continue;
            }
            if kind == 3 && sub != "Melee" {
                continue;
            }
            let pols = v["polarities"].as_array().map(|a| a.iter().map(pol_of).collect()).unwrap_or_default();
            let keys: &[(&str, &str)] = if kind == 0 {
                &[("health", "Salud"), ("shield", "Escudo"), ("armor", "Armadura"), ("power", "Energía")]
            } else {
                &[("totalDamage", "Daño"), ("criticalChance", "Prob. crítico"), ("criticalMultiplier", "Mult. crítico"), ("procChance", "Prob. estado"), ("fireRate", "Cadencia"), ("multishot", "Multidisparo")]
            };
            let stats = keys.iter().filter_map(|(k, l)| v[*k].as_f64().map(|x| (l.to_string(), x))).collect();
            data.items.push(Item { name: v["name"].as_str().unwrap().to_string(), kind, sub, pols, aura: pol_of(&v["aura"]), exilus_pol: pol_of(&v["exilusPolarity"]), stats });
        }
    }
    for (file, cat) in [("Archwing", "Archwing"), ("Arch-Gun", "Archwing"), ("Arch-Melee", "Archwing"), ("Sentinels", "Compañeros"), ("Pets", "Compañeros"), ("Warframes", "Necramech")] {
        let Some(list) = get_json(file).await else { continue };
        for v in list {
            let (Some(name), sub) = (v["name"].as_str(), v["type"].as_str().unwrap_or("")) else { continue };
            if sub.contains("Component") || (file == "Warframes" && sub != "Necramech") || (file == "Pets" && sub != "Pets") {
                continue;
            }
            let group = match file { "Archwing" => "Archwing", "Arch-Gun" => "Arma de Archwing (arch-gun)", "Arch-Melee" => "Arma de Archwing (cuerpo a cuerpo)", "Sentinels" => "Centinela", "Pets" => "Mascota", _ => "Necramech" };
            data.extras.push(Extra { name: name.to_string(), cat: cat.to_string(), group: group.to_string() });
        }
    }
    if let Some(list) = get_json("Arcanes").await {
        for v in list {
            let kind = match v["type"].as_str().unwrap_or("") {
                "Warframe Arcane" => 0,
                "Primary Arcane" | "Shotgun Arcane" | "Bow Arcane" => 1,
                "Secondary Arcane" => 2,
                "Melee Arcane" => 3,
                _ => continue,
            };
            let Some(name) = v["name"].as_str() else { continue };
            let stats = v["levelStats"]
                .as_array()
                .map(|a| a.iter().map(|l| l["stats"].as_array().and_then(|s| s.first()).and_then(|x| x.as_str()).unwrap_or("").replace("\\n", " ").replace('\n', " ")).collect())
                .unwrap_or_default();
            data.arcanes.push(Arcane { name: name.to_string(), kind, stats });
        }
        data.arcanes.sort_by(|a, b| a.name.cmp(&b.name));
    }
    if let Some(list) = get_json("Mods").await {
        let mut best: std::collections::HashMap<String, Mod> = Default::default();
        for v in list {
            let (Some(name), Some(drain)) = (v["name"].as_str(), v["baseDrain"].as_i64()) else { continue };
            let kind = v["type"].as_str().unwrap_or("").to_string();
            if !["Warframe Mod", "Primary Mod", "Secondary Mod", "Melee Mod", "Shotgun Mod", "Aura Mod"].contains(&kind.as_str()) {
                continue;
            }
            let stats: Vec<String> = v["levelStats"]
                .as_array()
                .map(|a| a.iter().map(|l| l["stats"].as_array().map(|s| s.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" · ")).unwrap_or_default()).collect())
                .unwrap_or_default();
            let max_rank = v["fusionLimit"].as_u64().unwrap_or(0).min(255) as u8;
            let m = Mod { utility: v["isUtility"].as_bool().unwrap_or(false), name: name.to_string(), pol: pol_of(&v["polarity"]), drain: drain as i32, max_rank, compat: v["compatName"].as_str().unwrap_or("").to_string(), kind, stats };
            let key = format!("{}|{}", m.name, m.kind);
            if best.get(&key).is_none_or(|o| o.max_rank < m.max_rank) {
                best.insert(key, m);
            }
        }
        data.mods = best.into_values().collect();
        data.mods.sort_by(|a, b| a.name.cmp(&b.name));
    }
    data
}

/// Carga de caché o descarga (bloqueante: llamar desde un hilo).
pub fn load_data() -> Data {
    let cached: Data = crate::storage::load(FILE);
    if !cached.items.is_empty() && !cached.mods.is_empty() && !cached.arcanes.is_empty() && !cached.extras.is_empty() && cached.items.iter().any(|i| !i.stats.is_empty()) {
        return cached;
    }
    let d = run_blocking(download()).unwrap_or_default();
    if !d.items.is_empty() && !d.mods.is_empty() {
        crate::storage::save(FILE, &d);
    }
    d
}

/// Mods compatibles con un objeto (o con el slot de aura).
pub fn mods_for<'a>(data: &'a Data, item: &Item, aura: bool, exilus: bool) -> Vec<&'a Mod> {
    let name = item.name.to_lowercase();
    data.mods
        .iter()
        .filter(|m| {
            if exilus && !m.utility {
                return false;
            }
            let c = m.compat.to_lowercase();
            if aura {
                return c == "aura";
            }
            match item.kind {
                0 => m.kind == "Warframe Mod" && c == "warframe",
                1 => {
                    let generic: &[&str] = match item.sub.as_str() {
                        "Rifle" => &["rifle", "primary", "assault rifle"],
                        "Sniper" => &["sniper", "primary"],
                        "Bow" => &["bow", "primary"],
                        "Shotgun" => &["shotgun"],
                        _ => &[],
                    };
                    let specific = !c.is_empty() && name.starts_with(&c) && !generic.contains(&c.as_str());
                    (["Primary Mod", "Shotgun Mod"].contains(&m.kind.as_str())) && (generic.contains(&c.as_str()) || specific)
                }
                2 => {
                    let specific = !c.is_empty() && name.starts_with(&c);
                    m.kind == "Secondary Mod" && (["pistol", "secondary"].contains(&c.as_str()) || specific)
                }
                _ => {
                    let specific = !c.is_empty() && name.starts_with(&c);
                    m.kind == "Melee Mod" && (c == "melee" || specific)
                }
            }
        })
        .collect()
}

fn half_up(n: i32) -> i32 {
    (n + 1) / 2
}

/// Coste de un mod en un slot según polaridades.
pub fn drain(m: &Mod, rank: u8, slot_pol: &str) -> i32 {
    let d = m.drain + rank.min(m.max_rank) as i32;
    let slot = if slot_pol == "none" || slot_pol.is_empty() { None } else { Some(slot_pol) };
    match slot {
        None => d,
        Some(p) if p == m.pol => half_up(d),
        Some(_) => d + (d + 3) / 4,
    }
}

pub struct Summary {
    pub used: i32,
    pub cap: i32,
    pub forma: usize,
}

pub fn summary(b: &Build, data: &Data, item: &Item) -> Summary {
    let find = |n: &str| data.mods.iter().find(|m| m.name == n);
    let mut cap = if b.reactor { 60 } else { 30 };
    if let (Some((n, r)), true) = (&b.aura, item.kind == 0) {
        if let Some(m) = find(n) {
            let v = m.drain + (*r).min(m.max_rank) as i32;
            let ap = aura_pol_of(b, item);
            // Coincide: el doble. No coincide: 80 % (redondeo abajo). Sin polaridad: tal cual.
            cap += if ap.is_empty() || ap == "none" { v } else if ap == m.pol { v * 2 } else { v * 8 / 10 };
        }
    }
    let mut used = 0;
    for (i, s) in b.slots.iter().enumerate() {
        if let Some((n, r)) = s {
            if let Some(m) = find(n) {
                used += drain(m, *r, b.pols.get(i).map(|s| s.as_str()).unwrap_or("none"));
            }
        }
    }
    if let Some((n, r)) = &b.exilus {
        if let Some(m) = find(n) {
            used += drain(m, *r, &b.exilus_pol);
        }
    }
    let base = |i: usize| item.pols.get(i).map(|s| s.as_str()).unwrap_or("none");
    let mut forma = b.pols.iter().enumerate().filter(|(i, p)| p.as_str() != base(*i)).count();
    let ex_base = if item.exilus_pol.is_empty() { "none" } else { item.exilus_pol.as_str() };
    if b.exilus_pol != ex_base && !b.exilus_pol.is_empty() {
        forma += 1;
    }
    if !b.aura_pol.is_empty() && b.aura_pol != item.aura && item.kind == 0 {
        forma += 1;
    }
    Summary { used, cap, forma }
}

/// "+120% Daño" -> ("daño", 120.0). Solo líneas con porcentaje.
fn parse_stat(s: &str) -> Option<(String, f64)> {
    let s = s.trim();
    let end = s.find('%')?;
    let num: f64 = s[..end].trim().replace(',', ".").parse().ok()?;
    let name = s[end + 1..].trim().to_lowercase();
    (!name.is_empty()).then_some((name, num))
}

/// Suma de bonos (%) de todos los mods de la build, por nombre de estadística.
pub fn bonuses(b: &Build, data: &Data) -> Vec<(String, f64)> {
    let mut acc: Vec<(String, f64)> = Vec::new();
    let all = b.slots.iter().chain(std::iter::once(&b.aura)).chain(std::iter::once(&b.exilus));
    for (n, r) in all.flatten() {
        let Some(m) = data.mods.iter().find(|m| &m.name == n) else { continue };
        let Some(line) = m.stats.get((*r).min(m.max_rank) as usize) else { continue };
        for part in line.split(" · ") {
            if let Some((k, v)) = parse_stat(part) {
                match acc.iter_mut().find(|(n, _)| *n == k) {
                    Some(e) => e.1 += v,
                    None => acc.push((k, v)),
                }
            }
        }
    }
    acc.sort_by(|a, b| a.0.cmp(&b.0));
    acc
}

/// Estadísticas finales aproximadas (base × (1 + bonos)).
pub fn finals(b: &Build, data: &Data, item: &Item) -> Vec<(String, String)> {
    let bon = bonuses(b, data);
    let get = |keys: &[&str]| -> f64 { bon.iter().filter(|(n, _)| keys.contains(&n.as_str())).map(|(_, v)| v).sum::<f64>() / 100.0 };
    let mut out = Vec::new();
    for (label, base) in &item.stats {
        let (bonus, fmt): (f64, &str) = match label.as_str() {
            "Salud" => (get(&["health"]), "{:.0}"),
            "Escudo" => (get(&["shield capacity"]), "{:.0}"),
            "Armadura" => (get(&["armor"]), "{:.0}"),
            "Energía" => (get(&["energy max"]), "{:.0}"),
            "Daño" => (get(&["damage"]), "{:.1}"),
            "Prob. crítico" => (get(&["critical chance"]), "pct"),
            "Mult. crítico" => (get(&["critical damage"]), "{:.2}x"),
            "Prob. estado" => (get(&["status chance"]), "pct"),
            "Cadencia" => (get(&["fire rate", "attack speed"]), "{:.2}"),
            "Multidisparo" => (get(&["multishot"]), "{:.2}"),
            _ => (0.0, "{:.1}"),
        };
        let base = if label == "Energía" { base * 1.5 } else { *base };
        let v = base * (1.0 + bonus);
        let txt = match fmt {
            "pct" => format!("{:.1}%", v * 100.0),
            "{:.0}" => format!("{v:.0}"),
            "{:.2}x" => format!("{v:.2}x"),
            "{:.2}" => format!("{v:.2}"),
            _ => format!("{v:.1}"),
        };
        out.push((label.clone(), txt));
    }
    if item.kind == 0 {
        for (label, keys) in [("Fuerza", &["ability strength"][..]), ("Duración", &["ability duration"]), ("Eficiencia", &["ability efficiency"]), ("Alcance", &["ability range"])] {
            let mut v = 100.0 + get(keys) * 100.0;
            // Límites del juego: eficiencia máx. 175 %, duración mín. 12,5 %.
            match label {
                "Eficiencia" => v = v.min(175.0),
                "Duración" => v = v.max(12.5),
                _ => v = v.max(0.0),
            }
            out.push((label.to_string(), format!("{v:.0}%")));
        }
    }
    out
}

pub fn arcanes_for<'a>(data: &'a Data, kind: usize) -> Vec<&'a Arcane> {
    data.arcanes.iter().filter(|a| a.kind == kind).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn m(pol: &str, d: i32, max: u8) -> Mod {
        Mod { name: "x".into(), pol: pol.into(), drain: d, max_rank: max, ..Default::default() }
    }
    #[test]
    fn costes() {
        let serration = m("madurai", 2, 10);
        assert_eq!(drain(&serration, 10, "madurai"), 6);
        assert_eq!(drain(&serration, 10, "none"), 12);
        assert_eq!(drain(&serration, 10, "vazarin"), 15);
    }
}

/// Tipo para agrupar en el selector (las armas cuerpo a cuerpo no traen clase en los datos: se deduce por el nombre).
pub fn group_of(it: &Item) -> String {
    if it.kind != 3 {
        return it.sub.clone();
    }
    let n = it.name.to_lowercase();
    const MAP: &[(&str, &str)] = &[
        ("dual daggers", "Dagas dobles"), ("dagger", "Dagas"), ("dual swords", "Espadas dobles"), ("heavy blade", "Hoja pesada"),
        ("nikana", "Nikana"), ("sword", "Espadas"), ("scythe", "Guadañas"), ("hammer", "Martillos"), ("glaive", "Glaives"),
        ("whip", "Látigos"), ("staff", "Bastones"), ("polearm", "Astas"), ("claw", "Garras"), ("fist", "Puños"), ("tonfa", "Tonfas"),
        ("nunchaku", "Nunchakus"), ("machete", "Machetes"), ("rapier", "Estoques"), ("blade", "Hojas"), ("kama", "Hoces"),
        ("sickle", "Hoces"), ("war", "Espadas pesadas"), ("axe", "Hachas"), ("lance", "Lanzas"), ("spear", "Lanzas"), ("sparring", "Sparring"),
    ];
    MAP.iter().find(|(k, _)| n.contains(k)).map(|(_, v)| v.to_string()).unwrap_or_else(|| "Otras cuerpo a cuerpo".into())
}

pub const NP_CATS: [&str; 7] = ["Warframe", "Primaria", "Secundaria", "Cuerpo a cuerpo", "Archwing", "Compañeros", "Necramech"];

/// Equipo no Prime: (índice de NP_CATS, grupo, nombre).
pub fn nonprime(data: &Data) -> Vec<(usize, String, String)> {
    let is_prime = |n: &str| n.split_whitespace().any(|w| w == "Prime");
    let mut all: Vec<(usize, String, String)> = data.items.iter().filter(|i| !is_prime(&i.name)).map(|i| (i.kind, group_of(i), i.name.clone())).collect();
    for e in data.extras.iter().filter(|e| !is_prime(&e.name)) {
        if let Some(c) = NP_CATS.iter().position(|c| *c == e.cat) {
            all.push((c, e.group.clone(), e.name.clone()));
        }
    }
    all.sort();
    all.dedup();
    all
}

/// Puntos de maestría de un item no Prime al rango 30.
pub fn np_xp(cat: usize, group: &str) -> u64 {
    match cat {
        0 | 5 | 6 => 6000,
        4 => if group == "Archwing" { 6000 } else { 3000 },
        _ => 3000,
    }
}
