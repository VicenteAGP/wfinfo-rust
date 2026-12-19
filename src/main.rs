mod capture;
mod builds;
mod riven;
mod catalog;
mod equipment;
mod gui;
mod log;
mod mastery;
mod matcher;
mod ocr;
mod overlay;
mod ownership;
mod prices;
mod recent_picks;
mod settings;
mod storage;
mod wfm;
mod wiki;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        // wfinfo capture [ruta.png]
        Some("capture") => {
            let path = args.get(1).map(String::as_str).unwrap_or("captura.png");
            capture::screenshot(path)?;
            println!("Captura guardada en {path}");
        }
        // wfinfo ocr <imagen-absoluta>
        Some("ocr") => {
            let path = args.get(1).ok_or("uso: wfinfo ocr <ruta-absoluta-imagen>")?;
            let prices = prices::fetch_prices().await?;
            for line in ocr::read_lines(path)? {
                match matcher::best_match(&line, prices.keys(), 4) {
                    Some(name) => {
                        let p = &prices[name];
                        println!("{line:?} -> {name}: {:.1} plat (vol {})", p.platinum, p.volume);
                    }
                    None => println!("{line:?} -> sin coincidencia"),
                }
            }
        }
        // wfinfo reward <captura.png>   (prueba offline sobre una captura)
        // wfinfo watch                  (espera la pantalla de recompensas en EE.log)
        Some(cmd @ ("reward" | "watch")) => {
            let prices = prices::fetch_prices().await?;
            if cmd == "reward" {
                let path = args.get(1).ok_or("uso: wfinfo reward <captura.png>")?;
                let img = xcap::image::open(path)?.to_rgba8();
                reward_scan(&img, &prices)?;
            } else {
                println!("Vigilando {} ...", log::ee_log_path().display());
                log::watch(|| {
                    std::thread::sleep(std::time::Duration::from_millis(1200)); // deja que cargue la UI
                    let shot = capture::screenshot_image().and_then(|i| reward_scan(&i, &prices));
                    if let Err(e) = shot {
                        eprintln!("error: {e}");
                    }
                })?;
            }
        }
        // wfinfo overlay [--demo]
        Some("overlay") => {
            hide_console();
            let prices = prices::fetch_prices().await?;
            let demo = args.iter().any(|a| a == "--demo");
            overlay::run(prices, demo)?;
        }
        // Doble clic (sin argumentos): overlay en segundo plano + ventana principal.
        None => {
            hide_console();
            if let Ok(exe) = std::env::current_exe() {
                use std::process::Stdio;
                let _ = std::process::Command::new(exe).arg("gui").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
            }
            let prices = prices::fetch_prices().await?;
            overlay::run(prices, false)?;
        }
        // wfinfo riven <captura.png>  (prueba del lector de rivens sobre una imagen)
        Some("builds") => {
            let d = builds::load_data();
            println!("items {} mods {}", d.items.len(), d.mods.len());
            for n in ["Excalibur", "Soma Prime", "Lex Prime", "Gram Prime", "Boar Prime"] {
                if let Some(i) = d.items.iter().find(|i| i.name == n) {
                    println!("{n}: pols {:?} aura {:?} mods {}", i.pols, i.aura, builds::mods_for(&d, i, false, false).len());
                }
            }
            let ex = d.items.iter().find(|i| i.name == "Excalibur").unwrap();
            println!("auras {}", builds::mods_for(&d, ex, true, false).len());
        }
        Some("riven") => {
            let path = args.get(1).ok_or("uso: wfinfo riven <ruta-absoluta-imagen>")?;
            let data = riven::load_data(&settings::load().language);
            let lines = ocr::read_lines(path)?;
            let r = riven::parse(&lines, &data);
            println!("arma: {:?}", r.weapon.as_ref().map(|w| (&w.local, w.disposition)));
            for s in &r.stats {
                println!("  {:+.1} {}", s.value, s.name);
            }
            let v = riven::valuate(&r, &data);
            println!("subastas del arma entre las recientes: {}", v.sample);
            for s in &v.similar {
                println!("  {}p ({} stats iguales, {} rerolls)", s.price, s.shared, s.rerolls);
            }
        }
        // wfinfo gui
        Some("gui") => {
            hide_console();
            gui::run().map_err(|e| e.to_string())?
        }
        // wfinfo catalog [Warframes|Primary|Secondary|Melee|Archwing|Arch-Gun|Arch-Melee|Pets|Sentinels|SentinelWeapons] [texto]
        Some("catalog") => {
            let cat = args.get(1).map(String::as_str).filter(|c| catalog::SOURCES.contains(c));
            let term = args.iter().skip(if cat.is_some() { 2 } else { 1 }).cloned().collect::<Vec<_>>().join(" ").to_lowercase();
            let items = catalog::get_items(false).await;
            let shown: Vec<_> = items
                .iter()
                .filter(|i| cat.is_none_or(|c| i.category == c) && i.name.to_lowercase().contains(&term))
                .collect();
            for i in &shown {
                let mark = if ownership::is_owned(&i.name) { "[x]" } else { "[ ]" };
                println!("{mark} {} ({})", i.name, i.category);
            }
            println!("{} de {} ítems", shown.len(), items.len());
        }
        // wfinfo own <nombre exacto> | wfinfo unown <nombre exacto>
        Some(cmd @ ("own" | "unown")) => {
            let name = args[1..].join(" ");
            if name.is_empty() {
                return Err("uso: wfinfo own <nombre>".into());
            }
            ownership::set_owned(&name, cmd == "own");
            println!("{name}: {}", if cmd == "own" { "poseído" } else { "no poseído" });
        }
        // wfinfo recent [add <nombre>]
        Some("recent") => {
            if args.get(1).map(String::as_str) == Some("add") {
                recent_picks::add(&args[2..].join(" "));
            }
            for e in recent_picks::items() {
                println!("{}  {}", e.when.format("%Y-%m-%d %H:%M"), e.name);
            }
        }
        // wfinfo "<texto>"  (prueba manual del matcher)
        _ => {
            let prices = prices::fetch_prices().await?;
            let text = args.first().cloned().unwrap_or_else(|| "Wyrm Prirne Blueprint".into());
            match matcher::best_match(&text, prices.keys(), 4) {
                Some(name) => println!("{name}: {:.1} plat", prices[name].platinum),
                None => println!("Sin coincidencia para '{text}'"),
            }
        }
    }
    Ok(())
}

fn reward_scan(
    img: &xcap::image::RgbaImage,
    prices: &std::collections::HashMap<String, prices::Price>,
) -> Result<(), Box<dyn std::error::Error>> {
    let tmp = std::env::temp_dir().join("wfinfo_col.png");
    for (i, col) in capture::reward_columns(img, 4).iter().enumerate() {
        col.save(&tmp)?;
        let text = ocr::read_lines(&tmp.to_string_lossy())?.join(" ");
        if text.trim().is_empty() {
            continue;
        }
        match matcher::best_match(&text, prices.keys(), 6) {
            Some(name) => {
                let p = &prices[name];
                println!("[{i}] {text:?} -> {name}: {:.1} plat (vol {})", p.platinum, p.volume);
            }
            None => println!("[{i}] {text:?} -> sin coincidencia"),
        }
    }
    Ok(())
}

/// En release, el overlay y la GUI sueltan la consola para no dejar una ventana negra abierta.
fn hide_console() {
    #[cfg(not(debug_assertions))]
    unsafe {
        let _ = windows::Win32::System::Console::FreeConsole();
    }
}
