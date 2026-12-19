//! Ajustes de la app (settings.json en %APPDATA%\WFInfo).
use crate::storage;
use serde::{Deserialize, Serialize};

const FILE: &str = "settings_rs.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Segundos que el overlay permanece visible tras detectar recompensas.
    pub overlay_seconds: u64,
    /// Guarda la recompensa elegida al hacer clic sobre ella.
    pub track_picks: bool,
    /// Escribe debug.log con el texto OCR crudo y el ítem elegido.
    pub debug: bool,
    /// Tecla global para escanear: F6..F12 o Pausa (Impr Pant queda libre para los recortes).
    pub scan_key: String,
    /// Idioma del juego ("en", "es"…). Por defecto el Locale de la app C# si existe.
    pub language: String,
    /// Tecla global para escanear un mod agrietado (Riven).
    pub riven_key: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self { overlay_seconds: 14, track_picks: true, debug: false, scan_key: "F8".into(), language: game_language(), riven_key: "F7".into() }
    }
}

fn game_language() -> String {
    let f = storage::app_dir().join("settings.json"); // config de la app C# (solo lectura)
    std::fs::read_to_string(f)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v["Locale"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "en".into())
}

pub const SCAN_KEYS: [&str; 8] = ["F6", "F7", "F8", "F9", "F10", "F11", "F12", "Pausa"];

/// Código de tecla virtual de Windows para el nombre guardado.
pub fn scan_vk(name: &str) -> i32 {
    match name {
        "Pausa" => 0x13,
        n if n.starts_with('F') => n[1..].parse::<i32>().map_or(0x77, |f| 0x6F + f),
        _ => 0x77,
    }
}

pub fn load() -> Settings {
    storage::load(FILE)
}

pub fn save(s: &Settings) {
    storage::save(FILE, s);
}

/// Añade una línea a debug.log (solo si `enabled`).
pub fn debug_log(enabled: bool, line: &str) {
    if !enabled {
        return;
    }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(storage::app_dir().join("debug.log")) {
        let _ = writeln!(f, "{} {line}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
    }
}

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

pub fn autostart_enabled() -> bool {
    std::process::Command::new("reg").args(["query", RUN_KEY, "/v", "WFInfoRust"]).output().is_ok_and(|o| o.status.success())
}

const BACKUP_FILES: &[&str] = &["settings_rs.json", "catalog_owned.json", "nonprime_rs.json", "mastery_rank.json", "mastery_other.json", "riven_history.json", "builds_rs.json", "sets_rs.json", "recent_picks.json"];

fn backup_path() -> std::path::PathBuf {
    let home = std::env::var_os("USERPROFILE").map(std::path::PathBuf::from).unwrap_or_default();
    let desk = home.join("Desktop");
    let desk = if desk.exists() { desk } else { home.join("Escritorio") };
    desk.join("WFInfoRust_backup.zip")
}

fn ps(script: &str) -> bool {
    std::process::Command::new("powershell").args(["-NoProfile", "-Command", script]).output().is_ok_and(|o| o.status.success())
}

/// Exporta tus datos (sin la sesión de WFMarket) a un zip en el Escritorio.
pub fn export_backup() -> String {
    let dir = storage::app_dir();
    let files: Vec<String> = BACKUP_FILES.iter().map(|f| dir.join(f)).filter(|p| p.exists()).map(|p| format!("'{}'", p.display())).collect();
    if files.is_empty() {
        return "No hay datos que exportar".into();
    }
    let dst = backup_path();
    if ps(&format!("Compress-Archive -Force -Path {} -DestinationPath '{}'", files.join(","), dst.display())) {
        format!("Copia guardada en {}", dst.display())
    } else {
        "No se pudo crear la copia".into()
    }
}

/// Restaura los datos desde el zip del Escritorio (reinicia la app para verlos).
pub fn import_backup() -> String {
    let src = backup_path();
    if !src.exists() {
        return format!("No existe {}", src.display());
    }
    if ps(&format!("Expand-Archive -Force -Path '{}' -DestinationPath '{}'", src.display(), storage::app_dir().display())) {
        "Datos restaurados. Reinicia la app para aplicarlos".into()
    } else {
        "No se pudo restaurar".into()
    }
}

/// Ruta fija de instalación: %LOCALAPPDATA%\WFInfoRust\wfinfo.exe
pub fn installed_exe() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    Some(std::path::PathBuf::from(base).join("WFInfoRust").join("wfinfo.exe"))
}

/// Exe al que deben apuntar el acceso directo y el autoarranque: el instalado si existe, si no el actual.
fn target_exe() -> Option<std::path::PathBuf> {
    installed_exe().filter(|p| p.exists()).or_else(|| std::env::current_exe().ok())
}

/// Copia el exe actual a la carpeta fija. Devuelve un mensaje para mostrar.
pub fn install() -> String {
    let (Some(dst), Ok(cur)) = (installed_exe(), std::env::current_exe()) else { return "No se pudo determinar la ruta".into() };
    if cur == dst {
        return "Ya estás ejecutando la copia instalada".into();
    }
    if let Some(dir) = dst.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    match std::fs::copy(&cur, &dst) {
        Ok(_) => {
            // Si ya estaban activados, repuntar a la copia instalada.
            if autostart_enabled() {
                set_autostart(true);
            }
            format!("Instalado en {}", dst.display())
        }
        Err(e) => format!("No se pudo copiar ({e}). Cierra la copia instalada si está abierta."),
    }
}

/// Crea un acceso directo "WFInfo Rust.lnk" en el Escritorio apuntando al exe instalado (o al actual).
pub fn create_desktop_shortcut() -> bool {
    let Some(exe) = target_exe() else { return false };
    let script = format!(
        "$d=[Environment]::GetFolderPath('Desktop');$s=(New-Object -ComObject WScript.Shell).CreateShortcut(\"$d\\WFInfo Rust.lnk\");$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.Save()",
        exe.display(),
        exe.parent().map(|p| p.display().to_string()).unwrap_or_default()
    );
    std::process::Command::new("powershell").args(["-NoProfile", "-Command", &script]).output().is_ok_and(|o| o.status.success())
}

/// Activa o quita el arranque del overlay con Windows (solo clave del usuario actual).
pub fn set_autostart(on: bool) {
    let mut c = std::process::Command::new("reg");
    if on {
        let Some(exe) = target_exe() else { return };
        c.args(["add", RUN_KEY, "/v", "WFInfoRust", "/t", "REG_SZ", "/d", &format!("\"{}\" overlay", exe.display()), "/f"]);
    } else {
        c.args(["delete", RUN_KEY, "/v", "WFInfoRust", "/f"]);
    }
    let _ = c.output();
}
