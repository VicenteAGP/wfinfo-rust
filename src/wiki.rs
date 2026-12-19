//! Wiki: búsqueda en wiki.warframe.com (port de Wiki.xaml.cs).
use serde_json::Value;
use std::collections::HashMap;

const API: &str = "https://wiki.warframe.com/api.php";

#[derive(Debug, Clone)]
pub struct Hit {
    pub title: String,
    pub snippet: String,
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent("WFInfo/1.0 (Personal companion app for Warframe)")
        .build()
        .unwrap_or_default()
}

async fn get(params: &[(&str, &str)]) -> Result<Value, reqwest::Error> {
    client().get(API).query(params).send().await?.error_for_status()?.json().await
}

pub fn page_url(title: &str) -> String {
    format!("https://wiki.warframe.com/w/{}", title.replace(' ', "_"))
}

/// Sugerencias mientras se escribe (opensearch).
pub async fn suggest(term: &str) -> Result<Vec<String>, reqwest::Error> {
    let v = get(&[("action", "opensearch"), ("search", term), ("limit", "8"), ("namespace", "0"), ("format", "json")]).await?;
    Ok(v.get(1)
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect())
        .unwrap_or_default())
}

/// Quita las etiquetas HTML del fragmento que devuelve la API.
fn strip_tags(s: &str) -> String {
    let (mut out, mut in_tag) = (String::new(), false);
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&quot;", "\"").replace("&amp;", "&").replace("&#039;", "'")
}

/// Busca hasta 50 páginas y, si hay categorías elegidas, deja solo las que
/// pertenecen a alguna (todas las categorías se piden en una sola llamada).
pub async fn search(term: &str, categories: &[&str]) -> Result<Vec<Hit>, reqwest::Error> {
    let v = get(&[("action", "query"), ("list", "search"), ("srsearch", term), ("format", "json"), ("srlimit", "50")]).await?;
    let hits: Vec<Hit> = v["query"]["search"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|h| Hit {
                    title: h["title"].as_str().unwrap_or_default().to_string(),
                    snippet: strip_tags(h["snippet"].as_str().unwrap_or_default()),
                })
                .collect()
        })
        .unwrap_or_default();
    if categories.is_empty() || hits.is_empty() {
        return Ok(hits);
    }
    let titles = hits.iter().map(|h| h.title.as_str()).collect::<Vec<_>>().join("|");
    let c = get(&[("action", "query"), ("prop", "categories"), ("titles", &titles), ("format", "json"), ("cllimit", "max")]).await?;
    let mut cats: HashMap<String, Vec<String>> = HashMap::new();
    if let Some(pages) = c["query"]["pages"].as_object() {
        for page in pages.values() {
            let title = page["title"].as_str().unwrap_or_default().to_string();
            let list = page["categories"]
                .as_array()
                .map(|a| a.iter().filter_map(|x| x["title"].as_str().map(|s| s.to_lowercase())).collect())
                .unwrap_or_default();
            cats.insert(title, list);
        }
    }
    Ok(hits
        .into_iter()
        .filter(|h| {
            cats.get(&h.title)
                .is_some_and(|l| l.iter().any(|c| categories.iter().any(|s| c.contains(&s.to_lowercase()))))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_html() {
        assert_eq!(strip_tags("a <span class=\"x\">b</span> &quot;c&quot;"), "a b \"c\"");
        assert_eq!(page_url("Ash Prime"), "https://wiki.warframe.com/w/Ash_Prime");
    }
}

#[cfg(test)]
mod net_tests {
    #[tokio::test]
    #[ignore = "usa la red"]
    async fn live_search() {
        let hits = super::search("Ash Prime", &["Warframes"]).await.unwrap();
        println!("{:?}", hits.iter().map(|h| &h.title).collect::<Vec<_>>());
        assert!(hits.iter().any(|h| h.title.contains("Ash")));
    }
}
