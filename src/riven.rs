//! Mods agrietados (Riven): datos de warframe.market, lectura del texto OCR y comparación con subastas recientes.
use serde::{Deserialize, Serialize};
use serde_json::Value;

const API: &str = "https://api.warframe.market";
const FILE: &str = "riven_data.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Weapon {
    pub slug: String,
    pub en: String,
    pub local: String,
    pub disposition: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Attr {
    pub slug: String,
    pub en: String,
    pub local: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Data {
    pub weapons: Vec<Weapon>,
    pub attrs: Vec<Attr>,
}

#[derive(Debug, Clone)]
pub struct Stat {
    pub name: String,
    pub slug: String,
    pub value: f64,
}

#[derive(Debug, Clone, Default)]
pub struct Riven {
    pub weapon: Option<Weapon>,
    pub stats: Vec<Stat>,
}

#[derive(Debug, Clone)]
pub struct Similar {
    pub price: u64,
    pub shared: usize,
    pub rerolls: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Valuation {
    pub similar: Vec<Similar>,
    pub sample: usize,
}

fn client() -> reqwest::Client {
    reqwest::Client::builder().user_agent("WFInfo-custom/1.0").build().unwrap()
}

fn run_blocking<T: Send + 'static>(f: impl std::future::Future<Output = T> + Send + 'static) -> Option<T> {
    std::thread::spawn(move || {
        tokio::runtime::Builder::new_current_thread().enable_all().build().ok().map(|rt| rt.block_on(f))
    })
    .join()
    .ok()
    .flatten()
}

/// Armas y atributos de riven (cache en riven_data.json; se descarga una vez por idioma).
pub fn load_data(lang: &str) -> Data {
    let file = format!("{lang}_{FILE}");
    let cached: Data = crate::storage::load(&file);
    if !cached.weapons.is_empty() && !cached.attrs.is_empty() {
        return cached;
    }
    let l = lang.to_owned();
    let data = run_blocking(async move {
        let get = |p: &'static str| {
            let l = l.clone();
            async move { client().get(format!("{API}{p}")).header("language", &l).send().await.ok()?.json::<Value>().await.ok() }
        };
        let (w, a) = (get("/v2/riven/weapons").await?, get("/v2/riven/attributes").await?);
        let name = |i: &Value, lg: &str| i["i18n"][lg]["name"].as_str().map(str::to_owned);
        let weapons = w["data"].as_array()?.iter().filter_map(|i| {
            let en = name(i, "en")?;
            Some(Weapon { slug: i["slug"].as_str()?.into(), local: name(i, &l).unwrap_or_else(|| en.clone()), en, disposition: i["disposition"].as_f64().unwrap_or(1.0) })
        });
        let attrs = a["data"].as_array()?.iter().filter_map(|i| {
            let en = name(i, "en")?;
            Some(Attr { slug: i["slug"].as_str()?.into(), local: name(i, &l).unwrap_or_else(|| en.clone()), en })
        });
        Some(Data { weapons: weapons.collect(), attrs: attrs.collect() })
    })
    .flatten()
    .unwrap_or_default();
    if !data.weapons.is_empty() {
        crate::storage::save(&file, &data);
    }
    data
}

/// Número al inicio de un tramo de línea: (valor, resto del texto). Acepta "+120,5%", "-18.9 %", "x1.5".
fn split_number(line: &str) -> Option<(f64, String)> {
    let chars: Vec<char> = line.chars().collect();
    let start = chars.iter().position(|c| c.is_ascii_digit())?;
    let negative = start > 0 && matches!(chars[start - 1], '-' | '−' | '–');
    let mut end = start;
    while end < chars.len() && (chars[end].is_ascii_digit() || matches!(chars[end], '.' | ',')) {
        end += 1;
    }
    let num: String = chars[start..end].iter().map(|c| if *c == ',' { '.' } else { *c }).collect();
    let v: f64 = num.trim_end_matches('.').parse().ok()?;
    let rest: String = chars[end..].iter().collect();
    let rest = rest.trim_start_matches(|c: char| c == '%' || c == 'x' || c.is_whitespace()).to_owned();
    Some((if negative { -v } else { v }, rest))
}

fn clean(s: &str) -> String {
    s.chars().filter(|c| c.is_alphabetic() || c.is_whitespace()).collect::<String>().trim().to_lowercase()
}

/// Lee las líneas OCR de la pantalla: arma conocida + hasta 4 líneas "+valor% atributo".
pub fn parse(lines: &[String], data: &Data) -> Riven {
    // Arma: el nombre más largo contenido en alguna línea (o casi igual a una línea completa).
    let mut weapon: Option<(usize, &Weapon)> = None;
    for line in lines {
        let l = clean(line);
        for w in &data.weapons {
            for n in [&w.local, &w.en] {
                let n = n.to_lowercase();
                let hit = (n.len() >= 4 && l.contains(&n)) || (n.len() >= 5 && l.split_whitespace().next().is_some_and(|f| strsim::levenshtein(f, &n) <= 1) && l.split_whitespace().count() == n.split_whitespace().count());
                if hit && weapon.is_none_or(|(len, _)| n.len() > len) {
                    weapon = Some((n.len(), w));
                }
            }
        }
    }
    // Estadísticas: línea con número + texto parecido a un atributo.
    let mut cands: Vec<(usize, Stat)> = Vec::new();
    for line in lines {
        let Some((value, rest)) = split_number(line) else { continue };
        let q = clean(&rest);
        if q.len() < 3 {
            continue;
        }
        let best = data
            .attrs
            .iter()
            .flat_map(|a| [(&a.local, a), (&a.en, a)])
            .map(|(n, a)| (strsim::levenshtein(&q, &n.to_lowercase()), a))
            .min_by_key(|(d, _)| *d);
        if let Some((d, a)) = best {
            if d <= (q.len() / 4).max(1) {
                cands.push((d, Stat { name: a.local.clone(), slug: a.slug.clone(), value }));
            }
        }
    }
    cands.sort_by_key(|(d, _)| *d);
    let mut stats: Vec<Stat> = Vec::new();
    for (_, s) in cands {
        if stats.len() < 4 && !stats.iter().any(|x| x.slug == s.slug) {
            stats.push(s);
        }
    }
    Riven { weapon: weapon.map(|(_, w)| w.clone()), stats }
}

/// Compara con las 100 subastas más recientes del mismo arma (la búsqueda por arma de la API no responde).
pub fn valuate(r: &Riven, data: &Data) -> Valuation {
    let Some(w) = &r.weapon else { return Valuation::default() };
    let slug = w.slug.clone();
    let mine: Vec<String> = r.stats.iter().map(|s| s.slug.clone()).collect();
    let _ = data;
    let list = run_blocking(async move {
        let v: Value = client()
            .get(format!("{API}/v1/auctions"))
            .header("platform", "pc")
            .header("language", "en")
            .send()
            .await
            .ok()?
            .json()
            .await
            .ok()?;
        Some(v["payload"]["auctions"].as_array()?.clone())
    })
    .flatten()
    .unwrap_or_default();
    let mut v = Valuation::default();
    for a in list.iter().filter(|a| a["item"]["type"] == "riven" && a["item"]["weapon_url_name"] == slug.as_str()) {
        let price = a["buyout_price"].as_u64().or_else(|| a["starting_price"].as_u64()).unwrap_or(0);
        let shared = a["item"]["attributes"]
            .as_array()
            .map(|at| at.iter().filter(|x| x["positive"] == true && x["url_name"].as_str().is_some_and(|u| mine.iter().any(|m| m == u))).count())
            .unwrap_or(0);
        v.similar.push(Similar { price, shared, rerolls: a["item"]["re_rolls"].as_u64().unwrap_or(0) });
    }
    v.sample = v.similar.len();
    v.similar.sort_by(|a, b| b.shared.cmp(&a.shared).then(a.price.cmp(&b.price)));
    v.similar.truncate(3);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> Data {
        Data {
            weapons: vec![Weapon { slug: "boar".into(), en: "Boar".into(), local: "Boar".into(), disposition: 1.0 }],
            attrs: vec![
                Attr { slug: "critical_damage".into(), en: "Critical Damage".into(), local: "Daño crítico".into() },
                Attr { slug: "status_chance".into(), en: "Status Chance".into(), local: "Probabilidad de estado".into() },
            ],
        }
    }

    #[test]
    fn lee_arma_y_stats() {
        let lines: Vec<String> = ["Boar Croni-acridex", "+119,5% Daño crítico", "+12.2% Probabilidad de estad0", "-18.9% basura"].iter().map(|s| s.to_string()).collect();
        let r = parse(&lines, &data());
        assert_eq!(r.weapon.unwrap().slug, "boar");
        assert_eq!(r.stats.len(), 2);
        assert_eq!(r.stats[0].slug, "critical_damage");
        assert!((r.stats[0].value - 119.5).abs() < 1e-9);
    }

    #[test]
    fn numero_negativo() {
        let (v, rest) = split_number("-18.9% Daño de Corte").unwrap();
        assert_eq!(v, -18.9);
        assert_eq!(rest, "Daño de Corte");
    }
}
