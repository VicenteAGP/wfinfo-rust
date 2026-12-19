//! Overlay transparente y click-through que muestra precios sobre las recompensas.
use crate::{capture, equipment, log, matcher, ocr, prices::{self, Price}};
use eframe::egui::{self, Color32, RichText};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}},
    time::{Duration, Instant},
};

const GOLD: Color32 = Color32::from_rgb(0xD4, 0xAF, 0x37);

#[derive(Clone)]
pub struct Reward {
    pub name: String,
    pub plat: f64,
    pub volume: u32,
    pub ducats: u32,
}

/// Resultado de escanear un mod agrietado, listo para dibujar.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct RivenView {
    pub title: String,
    pub stats: Vec<(String, f64)>,
    pub footer: Vec<String>,
    pub at: String,
}

pub const RIVEN_HISTORY: &str = "riven_history.json";

fn save_history(v: &RivenView) {
    let mut h: Vec<RivenView> = crate::storage::load(RIVEN_HISTORY);
    h.insert(0, v.clone());
    h.truncate(50);
    crate::storage::save(RIVEN_HISTORY, &h);
}

#[derive(Default)]
struct State {
    rewards: Vec<Option<Reward>>,
    shown_at: Option<Instant>,
    riven: Option<(RivenView, Instant)>,
}

/// Lee un riven de la pantalla y lo compara con subastas recientes.
fn scan_riven(data: &crate::riven::Data, debug: bool) -> Option<RivenView> {
    let img = capture::screenshot_image().ok()?;
    let tmp = std::env::temp_dir().join("wfinfo_riven.png");
    img.save(&tmp).ok()?;
    let lines = ocr::read_lines(&tmp.to_string_lossy()).ok()?;
    crate::settings::debug_log(debug, &format!("riven OCR: {}", lines.join(" | ")));
    let r = crate::riven::parse(&lines, data);
    if r.weapon.is_none() && r.stats.len() < 2 {
        return Some(RivenView { title: "Riven no detectado".into(), footer: vec!["Abre el riven a pantalla completa y vuelve a pulsar la tecla.".into()], ..Default::default() });
    }
    let v = crate::riven::valuate(&r, data);
    let title = match &r.weapon {
        Some(w) => format!("{} · disposición {:.2}", w.local, w.disposition),
        None => "Arma no reconocida".into(),
    };
    let mut footer = Vec::new();
    if v.similar.is_empty() {
        footer.push(format!("Sin subastas recientes de esta arma ({} revisadas)", v.sample));
    } else {
        let mut ps: Vec<u64> = v.similar.iter().map(|s| s.price).collect();
        ps.sort_unstable();
        let med = ps[ps.len() / 2];
        let verdict = if med >= 100 { "VENDER" } else if med >= 30 { "Listar (precio medio)" } else { "Poco valor: conservar o descartar" };
        footer.push(format!("Veredicto: {verdict} · mediana {med} p"));
        footer.push("Subastas recientes parecidas:".into());
        for s in &v.similar {
            footer.push(format!("{} p · {} stats iguales · {} rerolls", s.price, s.shared, s.rerolls));
        }
    }
    let view = RivenView { title, stats: r.stats.iter().map(|s| (s.name.clone(), s.value)).collect(), footer, at: chrono::Local::now().format("%d/%m %H:%M").to_string() };
    save_history(&view);
    Some(view)
}

/// Ducados por parte, leídos de eqmt_data.json.
fn ducat_map() -> HashMap<String, u32> {
    let (eq, _, _) = equipment::load_local();
    eq.values().flat_map(|p| p.parts.iter().map(|(n, part)| (n.clone(), part.ducats))).collect()
}

fn scan(img: &xcap::image::RgbaImage, prices: &HashMap<String, Price>, ducats: &HashMap<String, u32>, loc: &HashMap<String, String>, debug: bool) -> Vec<Option<Reward>> {
    let names: Vec<&String> = prices.keys().chain(loc.keys()).collect();
    let tmp = std::env::temp_dir().join("wfinfo_overlay_col.png");
    capture::reward_columns(img, 4)
        .iter()
        .enumerate()
        .map(|(i, col)| {
            col.save(&tmp).ok()?;
            let text = ocr::read_lines(&tmp.to_string_lossy()).ok()?.join(" ");
            if text.trim().is_empty() {
                return None;
            }
            let top = matcher::best_two(&text, names.iter().copied());
            crate::settings::debug_log(debug, &format!(
                "col {i}: OCR \"{}\" -> {}",
                text.trim(),
                top.iter().map(|(d, n)| format!("\"{n}\" (dist {d})")).collect::<Vec<_>>().join(", ")
            ));
            if text.to_lowercase().contains("forma") {
                let name = if loc.is_empty() { "Forma Blueprint" } else { "Plano de Forma" };
                return Some(Reward { name: name.into(), plat: 0.0, volume: 0, ducats: 0 });
            }
            let found = matcher::best_match(&text, names.iter().copied(), 6)?;
            let name = loc.get(found).unwrap_or(found).clone();
            let d = ducats.get(&name).or_else(|| ducats.get(name.trim_end_matches(" Blueprint"))).copied().unwrap_or(0);
            // Sin precio en el mercado (p. ej. Forma): se muestra igual, solo con el nombre.
            let (plat, volume) = prices.get(&name).map_or((0.0, 0), |p| (p.platinum, p.volume));
            Some(Reward { name, plat, volume, ducats: d })
        })
        .collect()
}

/// Detecta clics izquierdos sobre la franja de recompensas mientras el overlay
/// está visible y guarda la recompensa elegida en las recientes.
fn watch_clicks(state: Arc<Mutex<State>>, screen: (u32, u32), record: bool, show_for: Duration, scan_now: Arc<AtomicBool>, scan_vk: i32, riven_now: Arc<AtomicBool>, riven_vk: i32) {
    use windows::Win32::{
        Foundation::POINT,
        UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON},
        UI::WindowsAndMessaging::GetCursorPos,
    };
    let s = screen.1 as f32 / 1080.0;
    let (left, width) = (screen.0 as f32 / 2.0 - 484.0 * s, 968.0 * s);
    let (top, bottom) = (screen.1 as f32 / 2.0 - 129.0 * s, screen.1 as f32 / 2.0 - 40.5 * s);
    let mut was_down = false;
    let mut key_was_down = false;
    let mut riven_was_down = false;
    loop {
        std::thread::sleep(Duration::from_millis(40));
        // Atajo global configurable: fuerza un escaneo de la pantalla.
        let key_down = unsafe { GetAsyncKeyState(scan_vk) } as u16 & 0x8000 != 0;
        if key_down && !key_was_down {
            scan_now.store(true, Ordering::SeqCst);
        }
        key_was_down = key_down;
        let rk = unsafe { GetAsyncKeyState(riven_vk) } as u16 & 0x8000 != 0;
        if rk && !riven_was_down {
            riven_now.store(true, Ordering::SeqCst);
        }
        riven_was_down = rk;
        let down = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } as u16 & 0x8000 != 0;
        if down && !was_down {
            let mut p = POINT::default();
            if unsafe { GetCursorPos(&mut p) }.is_ok() {
                let (x, y) = (p.x as f32, p.y as f32);
                let mut st = state.lock().unwrap();
                let visible = st.shown_at.is_some_and(|t| t.elapsed() < show_for);
                if visible && x >= left && x < left + width && y >= top && y < bottom {
                    let col = (((x - left) / (width / 4.0)) as usize).min(3);
                    if let Some(Some(r)) = st.rewards.get(col) {
                        println!("Elegida: {}", r.name);
                        if record {
                            crate::recent_picks::add(&r.name);
                        }
                        st.shown_at = None; // ya elegida: oculta el overlay
                    }
                }
            }
        }
        was_down = down;
    }
}

/// Hace la ventana "click-through", sin icono en la barra de tareas y sin robar el foco.
/// Tamaño (base 1080p) de la tarjeta de riven.
const RIVEN_W: f32 = 430.0;
const RIVEN_H: f32 = 240.0;

/// Región de la ventana: 4 tarjetas redondeadas (recompensas) o una sola (riven).
/// Lo que queda fuera es transparente de verdad.
fn set_region(s: f32, riven: bool) -> bool {
    use windows::{Win32::Graphics::Gdi::*, Win32::UI::WindowsAndMessaging::*, core::w};
    unsafe {
        let Ok(hwnd) = FindWindowW(None, w!("WFInfo overlay")) else { return false };
        let r = (6.0 * s) as i32;
        let rgn = CreateRectRgn(0, 0, 0, 0);
        let mut rects = Vec::new();
        if riven {
            rects.push((0, (RIVEN_W * s) as i32, (RIVEN_H * s) as i32));
        } else {
            let (h, g) = ((90.0 * s) as i32, (14.0 * s) as i32);
            let cw = ((968.0 * s) as i32 - 3 * g) / 4;
            rects.extend((0..4).map(|i| (i * (cw + g), cw, h)));
        }
        for (x0, w, h) in rects {
            let part = CreateRoundRectRgn(x0, 0, x0 + w + 1, h + 1, 2 * r, 2 * r);
            CombineRgn(Some(rgn), Some(rgn), Some(part), RGN_OR);
            let _ = DeleteObject(part.into());
        }
        SetWindowRgn(hwnd, Some(rgn), true);
    }
    true
}

fn make_click_through() -> bool {
    use windows::{
        Win32::UI::WindowsAndMessaging::*,
        core::w,
    };
    unsafe {
        let Ok(hwnd) = FindWindowW(None, w!("WFInfo overlay")) else { return false };
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let add = (WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE).0 as isize;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | add);
        let _ = SetLayeredWindowAttributes(hwnd, windows::Win32::Foundation::COLORREF(0), 0, LWA_COLORKEY);
    }
    true
}

/// Icono de la app (64x64 RGBA incrustado desde assets/icon64.rgba).
pub const ICON_RGBA: &[u8] = include_bytes!("../assets/icon64.rgba");

fn tray_icon_image() -> Option<tray_icon::Icon> {
    tray_icon::Icon::from_rgba(ICON_RGBA.to_vec(), 64, 64).ok()
}

struct OverlayApp {
    state: Arc<Mutex<State>>,
    screen: (u32, u32),
    positioned: bool,
    click_through: bool,
    show_for: Duration,
    scan_now: Arc<AtomicBool>,
    home: egui::Pos2,
    /// 0 = oculta, 1 = recompensas, 2 = riven.
    shown: Option<u8>,
    region_mode: Option<u8>,
    _tray: Option<tray_icon::TrayIcon>,
    scan_id: tray_icon::menu::MenuId,
    gui_id: tray_icon::menu::MenuId,
    quit_id: tray_icon::menu::MenuId,
}

impl eframe::App for OverlayApp {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if !self.positioned {
            // Franja de recompensas (medidas base 1080p) y tarjetas justo encima.
            let s = self.screen.1 as f32 / 1080.0;
            let ppp = ctx.pixels_per_point();
            let left = self.screen.0 as f32 / 2.0 - 484.0 * s;
            let top = self.screen.1 as f32 / 2.0 - 40.5 * s + 6.0 * s; // justo debajo de la franja
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(left / ppp, top / ppp)));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(968.0 * s / ppp, 90.0 * s / ppp)));
            self.home = egui::pos2(left / ppp, top / ppp);
            self.positioned = true;
        }
        if self.positioned && !self.click_through {
            self.click_through = std::env::var_os("WFINFO_NOPASS").is_some() || make_click_through();
        }
        let idle = { let st = self.state.lock().unwrap(); st.riven.is_none() && !st.shown_at.is_some_and(|t| t.elapsed() < self.show_for) };
        ctx.request_repaint_after(Duration::from_millis(if idle { 500 } else { 250 }));

        while let Ok(ev) = tray_icon::menu::MenuEvent::receiver().try_recv() {
            if ev.id == self.scan_id {
                self.scan_now.store(true, Ordering::SeqCst);
            } else if ev.id == self.gui_id {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe).arg("gui").spawn();
                }
            } else if ev.id == self.quit_id {
                std::process::exit(0);
            }
        }

        let (rewards, rewards_active, riven) = {
            let st = self.state.lock().unwrap();
            (
                st.rewards.clone(),
                st.shown_at.is_some_and(|t| t.elapsed() < self.show_for),
                st.riven.as_ref().filter(|(_, t)| t.elapsed() < self.show_for * 2).map(|(v, _)| v.clone()),
            )
        };
        let mode: u8 = if riven.is_some() { 2 } else if rewards_active { 1 } else { 0 };
        let active = mode == 1;
        let sc = self.screen.1 as f32 / 1080.0;
        let ppp = ctx.pixels_per_point();
        // Sin nada que mostrar, la ventana se aparta fuera de pantalla (opaca = tapaba el juego).
        if self.positioned && self.shown != Some(mode) {
            self.shown = Some(mode);
            let (pos, size) = match mode {
                0 => (egui::pos2(-20000.0, -20000.0), None),
                1 => (self.home, Some(egui::vec2(968.0 * sc / ppp, 90.0 * sc / ppp))),
                _ => (
                    egui::pos2((self.screen.0 as f32 - (RIVEN_W + 30.0) * sc) / ppp, (self.screen.1 as f32 / 2.0 - RIVEN_H * sc / 2.0) / ppp),
                    Some(egui::vec2(RIVEN_W * sc / ppp, RIVEN_H * sc / ppp)),
                ),
            };
            if let Some(size) = size {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
        }
        if self.click_through && mode != 0 && self.region_mode != Some(mode) && set_region(sc, mode == 2) {
            self.region_mode = Some(mode);
        }
        // k: puntos por unidad de 1080p, para que el contenido escale con la ventana.
        let k = sc / ppp;
        let bg = Color32::from_rgb(16, 16, 22);
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            if let Some(v) = &riven {
                egui::Frame::NONE
                    .fill(bg)
                    .stroke(egui::Stroke::new(2.0 * k.max(0.6), GOLD))
                    .corner_radius(6.0 * k)
                    .inner_margin(10.0 * k)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.set_min_height(ui.available_height());
                        ui.spacing_mut().item_spacing.y = 3.0 * k;
                        ui.add(egui::Label::new(RichText::new(&v.title).size(19.0 * k).strong().color(GOLD)).truncate());
                        for (name, val) in &v.stats {
                            let col = if *val < 0.0 { Color32::from_rgb(230, 110, 110) } else { Color32::from_rgb(120, 210, 130) };
                            ui.add(egui::Label::new(RichText::new(format!("{val:+.1}%  {name}")).size(17.0 * k).color(col)).truncate());
                        }
                        ui.add_space(4.0 * k);
                        for f in &v.footer {
                            ui.add(egui::Label::new(RichText::new(f).size(15.0 * k).color(Color32::LIGHT_GRAY)).truncate());
                        }
                    });
                return;
            }
            if !active {
                return;
            }
            ui.spacing_mut().item_spacing = egui::vec2(14.0 * k, 0.0);
            let best = rewards.iter().flatten().map(|r| r.plat).fold(0.0, f64::max);
            ui.columns(4, |cols| {
                for (col, reward) in cols.iter_mut().zip(&rewards) {
                    let Some(r) = reward else { continue };
                    let top = r.plat > 0.0 && r.plat >= best;
                    egui::Frame::NONE
                        .fill(bg)
                        .stroke(egui::Stroke::new(if top { 2.0 * k.max(0.6) } else { 1.0 }, if top { GOLD } else { Color32::DARK_GRAY }))
                        .corner_radius(6.0 * k)
                        .inner_margin(5.0 * k)
                        .show(col, |ui| {
                            ui.set_width(ui.available_width());
                            ui.set_min_height(ui.available_height());
                            ui.spacing_mut().item_spacing.y = 1.0 * k;
                            ui.add(egui::Label::new(RichText::new(&r.name).size(12.0 * k).color(Color32::LIGHT_GRAY)).truncate());
                            let (txt, size) = if r.plat > 0.0 { (format!("{:.1} p", r.plat), 24.0) } else { ("sin precio".into(), 17.0) };
                            ui.label(RichText::new(txt).size(size * k).strong().color(GOLD));
                            ui.add(egui::Label::new(RichText::new(format!("vol {} · {} ducados", r.volume, r.ducats)).size(11.0 * k).color(Color32::GRAY)).truncate());
                        });
                }
            });
        });
    }
}

/// Lanza el overlay. Con `demo` muestra premios de ejemplo en vez de esperar al juego.
pub fn run(prices: HashMap<String, Price>, demo: bool) -> Result<(), Box<dyn std::error::Error>> {
    // Proceso residente: prioridad baja para no competir con el juego.
    unsafe {
        use windows::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, SetPriorityClass};
        let _ = SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
    }
    let monitors = xcap::Monitor::all()?;
    let m = monitors.iter().find(|m| m.is_primary().unwrap_or(false)).or(monitors.first()).ok_or("no hay monitores")?;
    let screen = (m.width()?, m.height()?);
    let state = Arc::new(Mutex::new(State::default()));
    let cfg = crate::settings::load();
    let show_for = Duration::from_secs(cfg.overlay_seconds.max(1));
    let loc = crate::wfm::localized_names(&cfg.language);
    println!("Idioma del juego: {} ({} nombres)", cfg.language, loc.len());

    if demo {
        let mut top: Vec<_> = prices.iter().collect();
        top.sort_by(|a, b| b.1.platinum.total_cmp(&a.1.platinum));
        let ducats = ducat_map();
        let rewards = top.iter().skip(5).take(4).map(|(n, p)| {
            Some(Reward { name: (*n).clone(), plat: p.platinum, volume: p.volume, ducats: ducats.get(*n).copied().unwrap_or(45) })
        });
        *state.lock().unwrap() = State { rewards: rewards.collect(), shown_at: Some(Instant::now() + Duration::from_secs(3600)), riven: None };
        if std::env::var_os("WFINFO_DEMO_RIVEN").is_some() {
            let v = RivenView {
                title: "Boar · disposición 1.20".into(),
                stats: vec![("Daño de crítico".into(), 119.5), ("Probabilidad de estado".into(), 82.3), ("Cadencia de disparo".into(), 54.1), ("Daño de corte".into(), -18.9)],
                footer: vec!["Subastas recientes parecidas:".into(), "230 p · 3 stats iguales · 24 rerolls".into()],
                at: String::new(),
            };
            *state.lock().unwrap() = State { riven: Some((v, Instant::now() + Duration::from_secs(3600))), ..Default::default() };
        }
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_transparent(std::env::var_os("WFINFO_OPAQUE").is_none())
            .with_decorations(false)
            .with_always_on_top()
            .with_inner_size([600.0, 90.0]),
        ..Default::default()
    };
    let scan_now = Arc::new(AtomicBool::new(false));
    let riven_now = Arc::new(AtomicBool::new(false));
    {
        let (st, flag, track, vk) = (state.clone(), scan_now.clone(), cfg.track_picks, crate::settings::scan_vk(&cfg.scan_key));
        let (rflag, rvk) = (riven_now.clone(), crate::settings::scan_vk(&cfg.riven_key));
        std::thread::spawn(move || watch_clicks(st, screen, !demo && track, show_for, flag, vk, rflag, rvk));
    }
    let st = state.clone();
    eframe::run_native(
        "WFInfo overlay",
        options,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            let ducats = ducat_map();
            let prices = Arc::new(prices);
            let loc = Arc::new(loc);
            let do_scan = {
                let (st, ctx, prices, ducats, debug, loc) = (st.clone(), ctx.clone(), prices.clone(), ducats, cfg.debug, loc.clone());
                move |delay_ms: u64| {
                    std::thread::sleep(Duration::from_millis(delay_ms)); // deja que cargue la UI
                    match capture::screenshot_image() {
                        Ok(img) => {
                            let rewards = scan(&img, &prices, &ducats, &loc, debug);
                            let mut g = st.lock().unwrap();
                            g.rewards = rewards;
                            g.shown_at = Some(Instant::now());
                            g.riven = None;
                            ctx.request_repaint();
                        }
                        Err(e) => eprintln!("error de captura: {e}"),
                    }
                }
            };
            let do_scan = Arc::new(do_scan);
            if !demo {
                let d = do_scan.clone();
                std::thread::spawn(move || {
                    println!("Vigilando {} ...", log::ee_log_path().display());
                    if let Err(e) = log::watch(|| d(1200)) {
                        eprintln!("no se pudo leer EE.log: {e}");
                    }
                });
            }
            {
                // Escaneo manual (atajo de teclado o menú de la bandeja).
                let (flag, d) = (scan_now.clone(), do_scan.clone());
                std::thread::spawn(move || loop {
                    std::thread::sleep(Duration::from_millis(150));
                    if flag.swap(false, Ordering::SeqCst) {
                        d(0);
                    }
                });
            }

            {
                // Escaneo de riven (atajo de teclado): lee la pantalla y muestra la tarjeta.
                let (flag, st, ctx, debug, lang) = (riven_now.clone(), st.clone(), ctx.clone(), cfg.debug, cfg.language.clone());
                std::thread::spawn(move || {
                    let data = crate::riven::load_data(&lang);
                    loop {
                        std::thread::sleep(Duration::from_millis(150));
                        if flag.swap(false, Ordering::SeqCst) {
                            if let Some(v) = scan_riven(&data, debug) {
                                st.lock().unwrap().riven = Some((v, Instant::now()));
                                ctx.request_repaint();
                            }
                        }
                    }
                });
            }

            use tray_icon::menu::{Menu, MenuItem};
            let (scan_i, gui_i, quit_i) = (MenuItem::new(format!("Escanear ahora ({})", cfg.scan_key), true, None), MenuItem::new("Abrir ventana principal", true, None), MenuItem::new("Salir", true, None));
            let menu = Menu::new();
            let _ = menu.append_items(&[&scan_i, &gui_i, &quit_i]);
            let mut builder = tray_icon::TrayIconBuilder::new().with_menu(Box::new(menu)).with_tooltip("WFInfo");
            if let Some(icon) = tray_icon_image() {
                builder = builder.with_icon(icon);
            }
            let tray = builder.build().map_err(|e| eprintln!("no se pudo crear el icono de bandeja: {e}")).ok();
            Ok(Box::new(OverlayApp {
                state: st.clone(),
                screen,
                positioned: false,
                click_through: false,
                show_for,
                scan_now: scan_now.clone(),
                home: egui::Pos2::ZERO,
                shown: None,
                region_mode: None,
                _tray: tray,
                scan_id: scan_i.id().clone(),
                gui_id: gui_i.id().clone(),
                quit_id: quit_i.id().clone(),
            }))
        }),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
