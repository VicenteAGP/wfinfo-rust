//! Vigila EE.log de Warframe y avisa cuando aparece la pantalla de recompensas.
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
    time::Duration,
};

const TRIGGERS: [&str; 2] = ["Pause countdown done", "Got rewards"];

pub fn ee_log_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_default();
    PathBuf::from(base).join("Warframe").join("EE.log")
}

/// Bloquea el hilo y llama a `on_reward` cada vez que sale la pantalla de recompensas.
pub fn watch(mut on_reward: impl FnMut()) -> std::io::Result<()> {
    let path = ee_log_path();
    let mut pos = std::fs::metadata(&path)?.len();
    loop {
        std::thread::sleep(Duration::from_millis(300));
        let len = match std::fs::metadata(&path) {
            Ok(m) => m.len(),
            Err(_) => continue,
        };
        if len < pos {
            pos = 0; // el juego reinició el log
        }
        if len == pos {
            continue;
        }
        let mut f = File::open(&path)?;
        f.seek(SeekFrom::Start(pos))?;
        let mut buf = Vec::new();
        f.take(len - pos).read_to_end(&mut buf)?;
        pos = len;
        let text = String::from_utf8_lossy(&buf);
        if text.lines().any(|l| TRIGGERS.iter().any(|t| l.contains(t))) {
            on_reward();
        }
    }
}
