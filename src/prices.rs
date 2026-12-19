use serde::Deserialize;
use std::collections::HashMap;

const PRICES_URL: &str = "https://api.warframestat.us/wfinfo/prices";

#[derive(Debug, Clone, Deserialize)]
pub struct RawPrice {
    pub name: String,
    pub yesterday_vol: String,
    pub today_vol: String,
    pub custom_avg: String,
}

#[derive(Debug, Clone)]
pub struct Price {
    pub platinum: f64,
    pub volume: u32,
}

/// Descarga la tabla de precios de WFInfo (plat promedio + volumen).
pub async fn fetch_prices() -> Result<HashMap<String, Price>, reqwest::Error> {
    let raw: Vec<RawPrice> = reqwest::get(PRICES_URL).await?.json().await?;
    Ok(raw
        .into_iter()
        .map(|r| {
            let price = Price {
                platinum: r.custom_avg.parse().unwrap_or(0.0),
                volume: r.today_vol.parse().unwrap_or(0),
            };
            (r.name, price)
        })
        .collect())
}

/// Busca el precio de una parte: primero el nombre tal cual y luego con " Blueprint"
/// (el mercado llama así a Systems/Neuroptics/Chassis/Harness/Wings).
pub fn price_of<'a>(prices: &'a HashMap<String, Price>, part: &str) -> Option<&'a Price> {
    prices.get(part).or_else(|| prices.get(&format!("{part} Blueprint")))
}
