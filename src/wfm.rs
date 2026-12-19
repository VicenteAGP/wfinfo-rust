//! Cliente de warframe.market: login (JWT), perfil y listados activos.
//! Solo se guarda el token en wfm_session.json; la contraseña nunca se escribe a disco.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;

const API: &str = "https://api.warframe.market";
const SESSION_FILE: &str = "wfm_session.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub jwt: String,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct Order {
    pub item: String,
    pub kind: String,
    pub platinum: u64,
    pub quantity: u64,
    pub visible: bool,
}

#[derive(Debug, Clone)]
pub struct Profile {
    pub name: String,
    pub mastery_rank: Option<u32>,
}

pub fn load_session() -> Session {
    crate::storage::load(SESSION_FILE)
}

pub fn save_session(s: &Session) {
    crate::storage::save(SESSION_FILE, s);
}

fn client() -> reqwest::Client {
    reqwest::Client::builder().user_agent("WFInfo-custom/1.0").build().unwrap()
}

/// Inicia sesión y devuelve el JWT (cabecera Authorization de la respuesta).
pub async fn login(email: &str, password: &str) -> Result<String, String> {
    let resp = client()
        .post(format!("{API}/v1/auth/signin"))
        .header("Authorization", "JWT")
        .header("language", "en")
        .header("accept", "application/json")
        .header("platform", "pc")
        .json(&json!({ "email": email, "password": password, "device_id": "wfinfo", "auth_type": "header" }))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        let code = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("login rechazado ({code}): {}", body.chars().take(200).collect::<String>()));
    }
    let auth = resp
        .headers()
        .iter()
        .find(|(k, _)| k.as_str().eq_ignore_ascii_case("authorization"))
        .and_then(|(_, v)| v.to_str().ok())
        .map(str::to_owned)
        .ok_or("la respuesta no trae token")?;
    auth.split(' ').nth(1).map(str::to_owned).ok_or_else(|| "token con formato inesperado".into())
}

async fn get_json(jwt: &str, path: &str) -> Result<Value, String> {
    let resp = client()
        .get(format!("{API}{path}"))
        .header("Authorization", format!("Bearer {jwt}"))
        .header("language", "en")
        .header("accept", "application/json")
        .header("platform", "pc")
        .header("auth_type", "header")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("{path}: HTTP {}", resp.status()));
    }
    resp.json().await.map_err(|e| e.to_string())
}

/// Perfil del usuario (también sirve para comprobar que el token sigue vigente).
pub async fn me(jwt: &str) -> Result<Profile, String> {
    let v = get_json(jwt, "/v2/me").await?;
    let d = &v["data"];
    let name = d["ingameName"].as_str().or(d["slug"].as_str()).unwrap_or("?").to_owned();
    let mastery_rank = ["masteryLevel", "masteryRank", "mastery_level"]
        .iter()
        .find_map(|k| d[*k].as_u64())
        .map(|r| r as u32);
    Ok(Profile { name, mastery_rank })
}

/// Nombre localizado → nombre en inglés (vacío para "en"). Se cachea en names_<idioma>.json.
pub fn localized_names(lang: &str) -> HashMap<String, String> {
    if lang.is_empty() || lang == "en" {
        return HashMap::new();
    }
    let file = format!("names_{lang}.json");
    let cached: HashMap<String, String> = crate::storage::load(&file);
    if !cached.is_empty() {
        return cached;
    }
    let lang = lang.to_owned();
    let map = std::thread::spawn(move || {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return HashMap::new() };
        rt.block_on(async {
            let Ok(r) = client().get(format!("{API}/v2/items")).header("language", &lang).send().await else { return HashMap::new() };
            let Ok(v) = r.json::<Value>().await else { return HashMap::new() };
            v["data"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|i| Some((i["i18n"][&lang]["name"].as_str()?.to_owned(), i["i18n"]["en"]["name"].as_str()?.to_owned())))
                        .collect()
                })
                .unwrap_or_default()
        })
    })
    .join()
    .unwrap_or_default();
    if !map.is_empty() {
        crate::storage::save(&file, &map);
    }
    map
}

/// itemId → nombre en inglés.
async fn item_names() -> HashMap<String, String> {
    let Ok(v) = client().get(format!("{API}/v2/items")).header("language", "en").send().await else { return HashMap::new() };
    let Ok(v) = v.json::<Value>().await else { return HashMap::new() };
    v["data"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|i| Some((i["id"].as_str()?.to_owned(), i["i18n"]["en"]["name"].as_str()?.to_owned())))
                .collect()
        })
        .unwrap_or_default()
}

/// Órdenes propias (venta y compra) con el nombre del ítem resuelto.
pub async fn my_orders(jwt: &str) -> Result<Vec<Order>, String> {
    let v = get_json(jwt, "/v2/orders/my").await?;
    let names = item_names().await;
    let arr = v["data"].as_array().ok_or("respuesta sin 'data'")?;
    Ok(arr
        .iter()
        .map(|o| {
            let id = o["itemId"].as_str().unwrap_or("");
            Order {
                item: names.get(id).cloned().unwrap_or_else(|| id.to_owned()),
                kind: o["type"].as_str().unwrap_or("").to_owned(),
                platinum: o["platinum"].as_u64().unwrap_or(0),
                quantity: o["quantity"].as_u64().unwrap_or(1),
                visible: o["visible"].as_bool().unwrap_or(true),
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    #[ignore = "usa la red"]
    async fn bad_login_and_items() {
        assert!(super::login("nadie@example.invalid", "x").await.is_err());
        assert!(!super::item_names().await.is_empty());
    }
}
