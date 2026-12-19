//! Carpeta de datos compartida con el WFInfo original: %APPDATA%\WFInfo
use serde::{Serialize, de::DeserializeOwned};
use std::path::PathBuf;

pub fn app_dir() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    let dir = PathBuf::from(base).join("WFInfo");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn load<T: DeserializeOwned + Default>(file: &str) -> T {
    std::fs::read_to_string(app_dir().join(file))
        .ok()
        .and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default()
}

pub fn save<T: Serialize>(file: &str, value: &T) {
    match serde_json::to_string_pretty(value) {
        Ok(json) => {
            if let Err(e) = std::fs::write(app_dir().join(file), json) {
                eprintln!("no se pudo guardar {file}: {e}");
            }
        }
        Err(e) => eprintln!("no se pudo serializar {file}: {e}"),
    }
}
