//! Interfaz egui: Vista general, Catálogo y Precios.
use crate::{catalog::{self, CatalogItem}, equipment::{self, Equipment, Rarity, Relics}, ownership, prices::{self, Price}, recent_picks, wiki};
use eframe::egui::{self, Color32, RichText};
use std::{collections::{BTreeSet, HashMap}, sync::{Arc, Mutex}};

const GOLD: Color32 = Color32::from_rgb(0xD4, 0xAF, 0x37);
const GREY: Color32 = Color32::from_rgb(0x8A, 0x8A, 0x8A);
const CATEGORIES: [(&str, Option<&str>); 11] = [
    ("Todo", None),
    ("Warframes", Some("Warframes")),
    ("Primarias", Some("Primary")),
    ("Secundarias", Some("Secondary")),
    ("Cuerpo a cuerpo", Some("Melee")),
    ("Archwing", Some("Archwing")),
    ("Arch-Gun", Some("Arch-Gun")),
    ("Arch-Melee", Some("Arch-Melee")),
    ("Mascotas", Some("Pets")),
    ("Centinelas", Some("Sentinels")),
    ("Armas de centinela", Some("SentinelWeapons")),
];

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Builds,
    Rivens,
    Overview,
    Equipment,
    Relics,
    Mastery,
    Missing,
    Market,
    Wiki,
    Settings,
    About,
    Catalog,
    Prices,
}

type Shared<T> = Arc<Mutex<Option<T>>>;

pub struct App {
    tab: Tab,
    // Catálogo
    catalog: Shared<Vec<CatalogItem>>,
    owned: BTreeSet<String>,
    cat_filter: Option<&'static str>,
    cat_search: String,
    // Precios
    prices: Shared<HashMap<String, Price>>,
    price_search: String,
    price_error: Shared<String>,
    // Equipment y reliquias
    eqmt: Arc<Mutex<Equipment>>,
    relics: Arc<Mutex<Relics>>,
    eq_filter: String,
    eq_search: String,
    eq_only_missing: bool,
    eq_scope: u8,
    np_kind: i32,
    np_done: std::collections::HashSet<String>,
    relic_era: String,
    relic_search: String,
    relic_radiant: bool,
    relic_hide_vaulted: bool,
    mastery_rank: u32,
    mastery_other: u64,
    /// Zaw, Kitgun, Amp dominados (3000 puntos cada uno).
    mastery_extra: [u32; 3],
    // Wiki
    wiki_term: String,
    wiki_cats: [bool; 4],
    wiki_started: bool,
    wiki_hits: Shared<Result<Vec<wiki::Hit>, String>>,
    wiki_shown: usize,
    wiki_detail: Option<String>,
    cfg: crate::settings::Settings,
    autostart: bool,
    shortcut_msg: String,
    miss_hide_mastered: bool,
    miss_hide_vaulted: bool,
    alerts: Vec<(String, f64)>,
    bimport: String,
    bmsg: String,
    bpending: Option<crate::builds::Build>,
    rt: tokio::runtime::Handle,
    riven_hist: Vec<crate::overlay::RivenView>,
    riven_loaded: Option<std::time::Instant>,
    bdata: std::sync::Arc<std::sync::Mutex<Option<crate::builds::Data>>>,
    bstarted: bool,
    bkind: usize,
    build: Option<crate::builds::Build>,
    saved_builds: Vec<crate::builds::Build>,
    bname: String,
    bitem_filter: String,
    bmod_filter: String,
    bmode: u8,
    sets: Vec<crate::builds::Set>,
    cur_set: crate::builds::Set,
    // WFMarket
    wfm_session: crate::wfm::Session,
    wfm_email: String,
    wfm_pass: String,
    wfm_status: Shared<String>,
    wfm_login: Shared<crate::wfm::Session>,
    wfm_profile: Shared<crate::wfm::Profile>,
    wfm_orders: Shared<Vec<crate::wfm::Order>>,
    wfm_loaded: bool,
}

impl App {
    pub fn new(ctx: &egui::Context) -> Self {
        ctx.set_visuals(egui::Visuals::dark());
        let handle = tokio::runtime::Handle::current();

        let catalog: Shared<Vec<CatalogItem>> = Arc::default();
        let (c, cx) = (catalog.clone(), ctx.clone());
        handle.spawn(async move {
            *c.lock().unwrap() = Some(catalog::get_items(false).await);
            cx.request_repaint();
        });

        let prices: Shared<HashMap<String, Price>> = Arc::default();
        let price_error: Shared<String> = Arc::default();
        let (p, e, cx) = (prices.clone(), price_error.clone(), ctx.clone());
        handle.spawn(async move {
            match prices::fetch_prices().await {
                Ok(map) => *p.lock().unwrap() = Some(map),
                Err(err) => *e.lock().unwrap() = Some(err.to_string()),
            }
            cx.request_repaint();
        });

        let (eq0, relics0, fresh) = equipment::load_local();
        let eqmt = Arc::new(Mutex::new(eq0.clone()));
        let relics = Arc::new(Mutex::new(relics0));
        if !fresh {
            let (eq_s, rel_s, cx) = (eqmt.clone(), relics.clone(), ctx.clone());
            handle.spawn(async move {
                let current = eq_s.lock().unwrap().clone();
                match equipment::refresh(current).await {
                    Ok((eq, rel)) => {
                        *eq_s.lock().unwrap() = eq;
                        *rel_s.lock().unwrap() = rel;
                    }
                    Err(e) => eprintln!("no se pudo actualizar equipment: {e}"),
                }
                cx.request_repaint();
            });
        }

        Self {
            tab: match std::env::var("WFINFO_TAB").as_deref() { Ok("builds") | Ok("sets") => Tab::Builds, Ok("equip") | Ok("equipnp") => Tab::Equipment, Ok("mastery") => Tab::Mastery, Ok("missing") => Tab::Missing, Ok("prices") => Tab::Prices, _ => Tab::Overview },
            eqmt,
            relics,
            eq_filter: "Todo".into(),
            eq_search: String::new(),
            eq_only_missing: false,
            eq_scope: if std::env::var("WFINFO_TAB").as_deref() == Ok("equipnp") { 2 } else { 0 },
            np_kind: -1,
            np_done: crate::storage::load::<Vec<String>>("nonprime_rs.json").into_iter().collect(),
            relic_era: "Todo".into(),
            relic_search: String::new(),
            relic_radiant: false,
            relic_hide_vaulted: false,
            mastery_rank: crate::mastery::load_rank(),
            mastery_other: crate::mastery::load_other(),
            mastery_extra: crate::storage::load("mastery_extra.json"),
            wiki_term: String::new(),
            wiki_cats: [false; 4],
            wiki_started: false,
            wiki_hits: Arc::default(),
            wiki_shown: 5,
            wiki_detail: None,
            cfg: crate::settings::load(),
            autostart: crate::settings::autostart_enabled(),
            shortcut_msg: String::new(),
            miss_hide_mastered: false,
            miss_hide_vaulted: false,
            alerts: crate::storage::load("price_alerts_rs.json"),
            bimport: String::new(),
            bmsg: String::new(),
            bpending: None,
            rt: handle.clone(),
            riven_hist: Vec::new(),
            riven_loaded: None,
            bdata: Default::default(),
            bstarted: false,
            bkind: 0,
            build: None,
            saved_builds: Vec::new(),
            bname: String::new(),
            bitem_filter: String::new(),
            bmod_filter: String::new(),
            bmode: if std::env::var("WFINFO_TAB").as_deref() == Ok("sets") { 1 } else { 0 },
            sets: Vec::new(),
            cur_set: Default::default(),
            wfm_session: crate::wfm::load_session(),
            wfm_email: String::new(),
            wfm_pass: String::new(),
            wfm_status: Arc::default(),
            wfm_login: Arc::default(),
            wfm_profile: Arc::default(),
            wfm_orders: Arc::default(),
            wfm_loaded: false,
            catalog,
            owned: crate::storage::load("catalog_owned.json"),
            cat_filter: None,
            cat_search: String::new(),
            prices,
            price_search: String::new(),
            price_error,
        }
    }

    fn overview(&mut self, ui: &mut egui::Ui) {
        self.wfm_ensure_loaded(ui.ctx());
        ui.heading(RichText::new("Vista general").color(GOLD));
        ui.label(RichText::new("Estado de tus datos locales").color(GREY));
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            let n_prices = self.prices.lock().unwrap().as_ref().map_or("…".into(), |p| p.len().to_string());
            let n_owned = self.owned.len().to_string();
            let (mut plat, mut ducats) = (0.0, 0u32);
            if let Some(prices) = self.prices.lock().unwrap().as_ref() {
                for prime in self.eqmt.lock().unwrap().values() {
                    for (name, part) in &prime.parts {
                        if part.owned > 0 {
                            plat += prices::price_of(prices, name).map_or(0.0, |p| p.platinum) * part.owned as f64;
                            ducats += part.ducats * part.owned;
                        }
                    }
                }
            }
            let wfm = if self.wfm_session.jwt.is_empty() {
                "Sin sesión".to_string()
            } else {
                match self.wfm_orders.lock().unwrap().as_ref() {
                    Some(o) => format!("{} ventas", o.iter().filter(|x| x.kind == "sell").count()),
                    None => "…".into(),
                }
            };
            for (label, value) in [
                ("Platino estimado", format!("{plat:.0}p")),
                ("WFMarket", wfm),
                ("Ducados", ducats.to_string()),
                ("Precios cargados", n_prices),
                ("Ítems poseídos", n_owned),
            ] {
                ui.group(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(label).small().color(GREY));
                        ui.label(RichText::new(value).size(22.0).strong().color(GOLD));
                    });
                });
            }
        });

        ui.add_space(14.0);
        ui.label(RichText::new("Elegidas en partidas recientes").strong());
        let picks = recent_picks::items();
        if picks.is_empty() {
            ui.label(RichText::new("Sin datos todavía.").small().color(GREY));
        }
        for p in picks {
            ui.horizontal(|ui| {
                ui.label(&p.name);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(p.when.format("%H:%M").to_string()).small().color(GREY));
                });
            });
        }
    }


    fn equipment_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("Equipamiento").color(GOLD));
        self.start_builds(ui.ctx());
        let mut eq = self.eqmt.lock().unwrap();
        if eq.is_empty() {
            ui.label("Descargando datos de equipment...");
            return;
        }
        let prices_guard = self.prices.lock().unwrap();
        let prices = prices_guard.as_ref();

        let mut types: Vec<String> = eq.values().map(|p| equipment::display_type(&p.kind)).collect();
        types.sort();
        types.dedup();
        ui.horizontal(|ui| {
            for (i, l) in ["Todo", "Prime", "No Prime"].iter().enumerate() {
                if ui.selectable_label(self.eq_scope == i as u8, *l).clicked() {
                    self.eq_scope = i as u8;
                }
            }
            if self.eq_scope == 2 {
                ui.separator();
                for (i, l) in std::iter::once("Todos").chain(crate::builds::KINDS.iter().copied()).chain(["Archwing", "Compañeros", "Necramech"]).enumerate() {
                    if ui.selectable_label(self.np_kind == i as i32 - 1, l).clicked() {
                        self.np_kind = i as i32 - 1;
                    }
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            if self.eq_scope == 2 {
                return;
            }
            for t in std::iter::once("Todo".to_string()).chain(types) {
                if ui.selectable_label(self.eq_filter == t, &t).clicked() {
                    self.eq_filter = t;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.eq_search).hint_text("Buscar…").desired_width(260.0));
            ui.checkbox(&mut self.eq_only_missing, "Solo sin dominar");
        });
        ui.separator();

        let term = self.eq_search.trim().to_lowercase();
        let mut changed = false;
        let mut np_changed = false;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            // Orden: tipo, luego disponibles antes que vaulted, luego nombre.
            let mut order: Vec<(String, bool, String)> = eq.iter().map(|(n, p)| (equipment::display_type(&p.kind), p.vaulted, n.clone())).collect();
            order.sort();
            let mut last_kind = String::new();
            let mut last_vault: Option<bool> = None;
            for (kind, vaulted, name) in order.into_iter().filter(|_| self.eq_scope != 2) {
                let Some(prime) = eq.get_mut(&name) else { continue };
                let name = &name;
                if (self.eq_filter != "Todo" && kind != self.eq_filter)
                    || !name.to_lowercase().contains(&term)
                    || (self.eq_only_missing && prime.mastered)
                {
                    continue;
                }
                if kind != last_kind || last_vault != Some(vaulted) {
                    ui.add_space(4.0);
                    ui.label(RichText::new(format!("{kind} · {}", if vaulted { "Vaulted" } else { "Disponibles" })).strong().color(GOLD));
                    last_kind = kind.clone();
                    last_vault = Some(vaulted);
                }
                let have = prime.parts.values().filter(|p| p.owned >= p.count.max(1)).count();
                let mut title = RichText::new(format!("{name}   {have}/{}", prime.parts.len()));
                if prime.mastered {
                    title = title.color(GOLD);
                }
                egui::CollapsingHeader::new(title).id_salt(name).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        changed |= ui.checkbox(&mut prime.mastered, "Dominado").changed();
                        if prime.vaulted {
                            ui.label(RichText::new("vaulted").small().color(GREY));
                        }
                    });
                    for (pname, part) in prime.parts.iter_mut() {
                        ui.horizontal(|ui| {
                            changed |= ui.add(egui::DragValue::new(&mut part.owned).range(0..=999)).changed();
                            ui.label(pname);
                            let plat = prices.and_then(|p| prices::price_of(p, pname)).map_or(0.0, |p| p.platinum);
                            ui.label(RichText::new(format!("{plat:.1}p · {}d", part.ducats)).small().color(GREY));
                        });
                    }
                });
            }
            if self.eq_scope != 1 {
                let bd = self.bdata.clone();
                let guard = bd.lock().unwrap();
                match guard.as_ref() {
                    None => {
                        ui.label("Cargando equipo no Prime...");
                    }
                    Some(data) => {
                        const CATS: [&str; 7] = crate::builds::NP_CATS;
                        let all = crate::builds::nonprime(data);
                        let total = all.len();
                        let done_n = all.iter().filter(|a| self.np_done.contains(&a.2)).count();
                        ui.label(RichText::new(format!("No Prime dominados: {done_n} / {total}")).color(GREY));
                        let mut last: Option<(usize, String)> = None;
                        for (c, grp, name) in all {
                            if !name.to_lowercase().contains(&term)
                                || !(self.eq_scope == 0 || self.np_kind < 0 || c as i32 == self.np_kind)
                                || (self.eq_only_missing && self.np_done.contains(&name))
                            {
                                continue;
                            }
                            let g = (c, grp.clone());
                            if last.as_ref() != Some(&g) {
                                ui.add_space(4.0);
                                let t = if grp == CATS[c] || grp.is_empty() { CATS[c].to_string() } else { format!("{} · {grp}", CATS[c]) };
                                ui.label(RichText::new(format!("{t} · No Prime")).strong().color(GOLD));
                                last = Some(g);
                            }
                            let mut done = self.np_done.contains(&name);
                            if ui.checkbox(&mut done, &name).changed() {
                                if done { self.np_done.insert(name.clone()); } else { self.np_done.remove(&name); }
                                np_changed = true;
                            }
                        }
                    }
                }
            }
        });
        if np_changed {
            let mut v: Vec<&String> = self.np_done.iter().collect();
            v.sort();
            crate::storage::save("nonprime_rs.json", &v);
        }
        if changed {
            equipment::save_equipment(&eq);
        }
    }

    fn relics_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("Reliquias").color(GOLD));
        let relics = self.relics.lock().unwrap();
        if relics.is_empty() {
            ui.label("Descargando reliquias...");
            return;
        }
        let prices_guard = self.prices.lock().unwrap();
        let Some(prices) = prices_guard.as_ref() else {
            ui.label("Descargando precios...");
            return;
        };
        ui.horizontal_wrapped(|ui| {
            for e in std::iter::once("Todo".to_string()).chain(relics.keys().cloned()) {
                if ui.selectable_label(self.relic_era == e, &e).clicked() {
                    self.relic_era = e;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.relic_search).hint_text("Reliquia o premio…").desired_width(260.0));
            ui.checkbox(&mut self.relic_radiant, "Radiant");
            ui.checkbox(&mut self.relic_hide_vaulted, "Ocultar vaulted");
        });
        ui.separator();

        let term = self.relic_search.trim().to_lowercase();
        let mut rows = Vec::new();
        for (era, list) in relics.iter() {
            if self.relic_era != "Todo" && *era != self.relic_era {
                continue;
            }
            for (name, relic) in list {
                if self.relic_hide_vaulted && relic.vaulted {
                    continue;
                }
                let label = format!("{era} {name}");
                let drops = relic.drops();
                if !term.is_empty() && !label.to_lowercase().contains(&term) && !drops.iter().any(|(_, d)| d.to_lowercase().contains(&term)) {
                    continue;
                }
                let value: f64 = drops
                    .iter()
                    .map(|(r, d)| equipment::chance(*r, self.relic_radiant) * prices::price_of(prices, d).map_or(0.0, |p| p.platinum))
                    .sum();
                rows.push((value, label, relic, drops));
            }
        }
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        ui.label(RichText::new(format!("{} reliquias · valor esperado en platino", rows.len())).small().color(GREY));
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for (i, (value, label, relic, drops)) in rows.iter().enumerate() {
                let best = drops
                    .iter()
                    .map(|(_, d)| (prices::price_of(prices, d).map_or(0.0, |p| p.platinum), *d))
                    .max_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(p, d)| format!("  ·  mejor: {} ({p:.0}p)", d.trim_end_matches(" Blueprint")))
                    .unwrap_or_default();
                let star = if i < 3 { "[TOP] " } else { "" };
                let mut title = RichText::new(format!("{star}{label}   {value:.1}p{best}"));
                if relic.vaulted {
                    title = title.color(GREY);
                }
                egui::CollapsingHeader::new(title).id_salt(label).show(ui, |ui| {
                    for (rarity, d) in drops {
                        let plat = prices::price_of(prices, d).map_or(0.0, |p| p.platinum);
                        let tag = match rarity { Rarity::Rare => "Rara", Rarity::Uncommon => "Infrecuente", Rarity::Common => "Común" };
                        ui.label(format!("{tag}: {d}  —  {plat:.1}p"));
                    }
                });
            }
        });
    }

    fn wiki_search(&mut self, ctx: &egui::Context) {
        let term = self.wiki_term.trim().to_string();
        if term.is_empty() {
            return;
        }
        const NAMES: [&str; 4] = ["Warframes", "Weapons", "Relics", "Mods"];
        let cats: Vec<&'static str> = NAMES.iter().zip(self.wiki_cats).filter(|(_, on)| *on).map(|(n, _)| *n).collect();
        self.wiki_started = true;
        self.wiki_shown = 5;
        self.wiki_detail = None;
        *self.wiki_hits.lock().unwrap() = None;
        let (out, cx) = (self.wiki_hits.clone(), ctx.clone());
        tokio::runtime::Handle::current().spawn(async move {
            let res = wiki::search(&term, &cats).await.map_err(|e| e.to_string());
            *out.lock().unwrap() = Some(res);
            cx.request_repaint();
        });
    }

    fn wiki_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("Wiki").color(GOLD));
        let mut go = false;
        ui.horizontal(|ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut self.wiki_term).hint_text("Buscar en wiki.warframe.com").desired_width(300.0));
            go |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            go |= ui.button("Buscar").clicked();
        });
        ui.horizontal(|ui| {
            for (i, name) in ["Warframes", "Armas", "Reliquias", "Mods"].iter().enumerate() {
                ui.checkbox(&mut self.wiki_cats[i], *name);
            }
        });
        if go {
            self.wiki_search(ui.ctx());
        }
        ui.separator();

        if let Some(title) = self.wiki_detail.clone() {
            if ui.link("← Volver a resultados").clicked() {
                self.wiki_detail = None;
                return;
            }
            ui.label(RichText::new(&title).size(18.0).color(GOLD));
            ui.hyperlink_to("Abrir en el navegador", wiki::page_url(&title));
            // Reliquias que dan esta pieza (como el original: primeras 2 palabras).
            let words: Vec<&str> = title.split_whitespace().collect();
            let needle = if words.len() >= 2 { format!("{} {}", words[0], words[1]) } else { title.clone() }.to_lowercase();
            let relics = self.relics.lock().unwrap();
            let mut found = Vec::new();
            for (era, list) in relics.iter() {
                for (rname, relic) in list {
                    for (_, part) in relic.drops() {
                        if part.to_lowercase().contains(&needle) {
                            found.push((part.to_string(), format!("{era} {rname}")));
                        }
                    }
                }
            }
            if !found.is_empty() {
                ui.add_space(8.0);
                ui.label(RichText::new("Se obtiene en").strong());
                for (part, relic) in found.iter().take(5) {
                    ui.horizontal(|ui| {
                        ui.label(part);
                        ui.label(RichText::new(relic).small().color(GOLD));
                    });
                }
            }
            return;
        }

        if !self.wiki_started {
            return;
        }
        let guard = self.wiki_hits.lock().unwrap();
        let Some(res) = guard.as_ref() else {
            ui.label("Buscando…");
            return;
        };
        let hits = match res {
            Ok(h) => h,
            Err(e) => {
                ui.colored_label(egui::Color32::LIGHT_RED, format!("Error al buscar en la wiki: {e}"));
                return;
            }
        };
        if hits.is_empty() {
            ui.weak("No se encontraron resultados.");
            return;
        }
        let mut open = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for h in hits.iter().take(self.wiki_shown) {
                let r = egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(&h.title).strong().color(GOLD));
                    ui.label(RichText::new(&h.snippet).small());
                });
                if r.response.interact(egui::Sense::click()).clicked() {
                    open = Some(h.title.clone());
                }
            }
            if self.wiki_shown < hits.len() && ui.button("Cargar más resultados").clicked() {
                self.wiki_shown += 5;
            }
        });
        drop(guard);
        if open.is_some() {
            self.wiki_detail = open;
        }
    }

    fn settings_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("Ajustes").color(GOLD));
        let mut changed = false;
        ui.group(|ui| {
            ui.label(RichText::new("Overlay de recompensas").strong());
            ui.horizontal(|ui| {
                ui.label("Segundos visible:");
                changed |= ui.add(egui::DragValue::new(&mut self.cfg.overlay_seconds).range(3..=60)).changed();
            });
            ui.horizontal(|ui| {
                ui.label("Tecla para escanear (reinicia el overlay para aplicar):");
                egui::ComboBox::from_id_salt("scan_key").selected_text(self.cfg.scan_key.clone()).show_ui(ui, |ui| {
                    for k in crate::settings::SCAN_KEYS {
                        changed |= ui.selectable_value(&mut self.cfg.scan_key, k.to_string(), k).changed();
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label("Tecla para escanear un Riven:");
                egui::ComboBox::from_id_salt("riven_key").selected_text(self.cfg.riven_key.clone()).show_ui(ui, |ui| {
                    for k in crate::settings::SCAN_KEYS {
                        changed |= ui.selectable_value(&mut self.cfg.riven_key, k.to_string(), k).changed();
                    }
                });
            });
            changed |= ui.checkbox(&mut self.cfg.track_picks, "Guardar la recompensa elegida al hacer clic").changed();
        });
        ui.add_space(8.0);
        ui.group(|ui| {
            ui.label(RichText::new("Sistema").strong());
            let mut auto = self.autostart;
            if ui.checkbox(&mut auto, "Iniciar el overlay con Windows").changed() {
                crate::settings::set_autostart(auto);
                self.autostart = crate::settings::autostart_enabled();
            }
            if ui.button("Instalar en carpeta fija (%LOCALAPPDATA%\\WFInfoRust)").clicked() {
                self.shortcut_msg = crate::settings::install();
            }
            if ui.button("Crear acceso directo en el Escritorio").clicked() {
                self.shortcut_msg = if crate::settings::create_desktop_shortcut() { "Acceso directo creado" } else { "No se pudo crear" }.to_string();
            }
            ui.horizontal(|ui| {
                if ui.button("Exportar copia (Escritorio)").clicked() {
                    self.shortcut_msg = crate::settings::export_backup();
                }
                if ui.button("Importar copia").clicked() {
                    self.shortcut_msg = crate::settings::import_backup();
                }
            });
            if !self.shortcut_msg.is_empty() {
                ui.label(RichText::new(&self.shortcut_msg).small().color(GREY));
            }
        });
        ui.add_space(8.0);
        ui.group(|ui| {
            ui.label(RichText::new("Depuración").strong());
            changed |= ui.checkbox(&mut self.cfg.debug, "Escribir debug.log (texto OCR crudo y coincidencias)").changed();
            ui.label(RichText::new(format!("Carpeta de datos: {}", crate::storage::app_dir().display())).small().color(GREY));
            if ui.button("Abrir carpeta de datos").clicked() {
                let _ = std::process::Command::new("explorer").arg(crate::storage::app_dir()).spawn();
            }
        });
        ui.add_space(6.0);
        ui.label(RichText::new("Los cambios se guardan al instante; el overlay los lee al iniciarse.").small().color(GREY));
        if changed {
            crate::settings::save(&self.cfg);
        }
    }

    fn start_builds(&mut self, ctx: &egui::Context) {
        use crate::builds;
        if self.bstarted {
            return;
        }
        self.bstarted = true;
        self.saved_builds = crate::storage::load(builds::BUILDS_FILE);
        self.sets = crate::storage::load(builds::SETS_FILE);
        let slot = self.bdata.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let d = builds::load_data();
            *slot.lock().unwrap() = Some(d);
            ctx.request_repaint();
        });
    }

    fn builds_tab(&mut self, ui: &mut egui::Ui) {
        use crate::builds::{self, Build};
        ui.heading("Planificador de builds");
        self.start_builds(ui.ctx());
        let arc = self.bdata.clone();
        let guard = arc.lock().unwrap();
        let Some(data) = guard.as_ref() else {
            ui.label("Cargando datos de mods (la primera vez se descargan)...");
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
            return;
        };
        if data.items.is_empty() {
            ui.colored_label(Color32::LIGHT_RED, "No se pudieron descargar los datos de mods (¿sin conexión?). Reabre la pestaña para reintentar.");
            return;
        }
        let mut changed_saved = false;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.bmode, 0, "Editor de build");
            ui.selectable_value(&mut self.bmode, 1, "Sets (warframe + armas)");
        });
        if self.bmode == 1 {
            ui.separator();
            self.sets_ui(ui, data);
            return;
        }
        // Selección de objeto
        ui.horizontal(|ui| {
            for (i, k) in builds::KINDS.iter().enumerate() {
                if ui.selectable_label(self.bkind == i, *k).clicked() {
                    self.bkind = i;
                    self.build = None;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Objeto:");
            let cur = self.build.as_ref().map(|b| b.item.clone()).unwrap_or_else(|| "(elige uno)".into());
            egui::ComboBox::from_id_salt("b_item").selected_text(cur).height(320.0).show_ui(ui, |ui| {
                ui.text_edit_singleline(&mut self.bitem_filter);
                let f = self.bitem_filter.to_lowercase();
                // Orden: tipo de arma, luego normales antes que Prime, luego nombre.
                let is_prime = |n: &str| n.split_whitespace().any(|w| w == "Prime");
                let mut list: Vec<&builds::Item> = data.items.iter().filter(|i| i.kind == self.bkind && i.name.to_lowercase().contains(&f)).collect();
                list.sort_by_cached_key(|a| (builds::group_of(a), is_prime(&a.name), a.name.clone()));
                let mut last: Option<(String, bool)> = None;
                for it in list {
                    let cur = (builds::group_of(it), is_prime(&it.name));
                    if last.as_ref() != Some(&cur) {
                        let t = if cur.0.is_empty() { String::new() } else { format!("{} · ", cur.0) };
                        ui.label(RichText::new(format!("{t}{}", if cur.1 { "Prime" } else { "Normales" })).strong().color(GOLD));
                        last = Some(cur);
                    }
                    if ui.selectable_label(false, &it.name).clicked() {
                        self.build = Some(Build::new(it));
                    }
                }
            });
            ui.separator();
            ui.label("Cargar:");
            egui::ComboBox::from_id_salt("b_load").selected_text("guardadas").show_ui(ui, |ui| {
                let mut load = None;
                for (i, b) in self.saved_builds.iter().enumerate() {
                    if ui.selectable_label(false, format!("{} ({})", b.name, b.item)).clicked() {
                        load = Some(i);
                    }
                }
                if let Some(i) = load {
                    let mut b = self.saved_builds[i].clone();
                    b.fix();
                    self.bkind = b.kind;
                    self.bname = b.name.clone();
                    self.build = Some(b);
                }
            });
        });
        if let Some(mut b) = self.bpending.take() {
            b.fix();
            self.bkind = b.kind;
            self.bname = b.name.clone();
            self.build = Some(b);
        }
        if self.build.is_none() && std::env::var("WFINFO_TAB").is_ok() {
            if let Some(it) = data.items.iter().find(|i| i.name == "Excalibur") {
                let mut b = Build::new(it);
                for (i, n) in ["Vitality", "Redirection", "Steel Fiber"].iter().enumerate() {
                    if let Some(m) = data.mods.iter().find(|m| m.name == *n && m.kind == "Warframe Mod") {
                        b.slots[i] = Some((m.name.clone(), m.max_rank));
                    }
                }
                b.name = "Demo".into();
                if let Some(a) = data.arcanes.iter().find(|a| a.name == "Arcane Energize") {
                    b.arcanes[0] = Some((a.name.clone(), a.stats.len().saturating_sub(1) as u8));
                }
                if self.saved_builds.is_empty() {
                    self.saved_builds.push(b.clone());
                    self.cur_set.name = "Set demo".into();
                    self.cur_set.parts[0] = "Demo".into();
                }
                self.build = Some(b);
            }
        }
        let Some(build) = self.build.as_mut() else {
            ui.add_space(8.0);
            ui.label(RichText::new("Elige un warframe o un arma para empezar.").color(Color32::GRAY));
            return;
        };
        let Some(item) = data.items.iter().find(|i| i.name == build.item && i.kind == build.kind) else { return };
        ui.separator();
        let sm = builds::summary(build, data, item);
        ui.horizontal(|ui| {
            ui.label(RichText::new(&item.name).strong().color(GOLD).size(18.0));
            ui.checkbox(&mut build.reactor, "Reactor Orokin / Catalizador");
            let col = if sm.used > sm.cap { Color32::from_rgb(230, 110, 110) } else { Color32::from_rgb(120, 210, 130) };
            ui.label(RichText::new(format!("Capacidad {} / {}", sm.used, sm.cap)).strong().color(col));
            ui.label(format!("Forma: {}", sm.forma));
        });
        ui.horizontal(|ui| {
            ui.label("Nombre:");
            ui.text_edit_singleline(&mut self.bname);
            if ui.button("Guardar build").clicked() && !self.bname.trim().is_empty() {
                let base = self.bname.trim().to_string();
                let mut n = base.clone();
                let mut k = 2;
                while self.saved_builds.iter().any(|b| b.name == n && (b.item != build.item || b.kind != build.kind)) {
                    n = format!("{base} ({k})");
                    k += 1;
                }
                self.bname = n.clone();
                build.name = n;
                if let Some(e) = self.saved_builds.iter_mut().find(|b| b.name == build.name) {
                    *e = build.clone();
                } else {
                    self.saved_builds.push(build.clone());
                }
                changed_saved = true;
            }
            if ui.button("Borrar guardada").clicked() {
                let n = self.bname.trim().to_string();
                self.saved_builds.retain(|b| b.name != n);
                changed_saved = true;
            }
        });
        ui.horizontal(|ui| {
            if ui.button("Copiar texto").on_hover_text("Resumen legible para pegar en el chat o Discord").clicked() {
                let fmt = |m: &Option<(String, u8)>| m.as_ref().map(|(n, r)| format!("{n} (r{r})"));
                let mut t = format!("{} — {} · Capacidad {}/{} · Forma {}\n", build.name, item.name, sm.used, sm.cap, sm.forma);
                if let Some(a) = fmt(&build.aura) {
                    t += &format!("Aura: {a}\n");
                }
                if let Some(a) = fmt(&build.exilus) {
                    t += &format!("Exilus: {a}\n");
                }
                let mods: Vec<String> = build.slots.iter().filter_map(fmt).collect();
                t += &format!("Mods: {}\n", mods.join(", "));
                let arc: Vec<String> = build.arcanes.iter().filter_map(fmt).collect();
                if !arc.is_empty() {
                    t += &format!("Arcanos: {}\n", arc.join(", "));
                }
                ui.ctx().copy_text(t);
                self.bmsg = "Texto copiado".into();
            }
            if ui.button("Copiar código").on_hover_text("Código para que otro lo importe con «Importar código»").clicked() {
                if let Ok(j) = serde_json::to_string(&*build) {
                    ui.ctx().copy_text(j);
                    self.bmsg = "Código copiado".into();
                }
            }
            ui.add(egui::TextEdit::singleline(&mut self.bimport).hint_text("Pega un código aquí").desired_width(180.0));
            if ui.button("Importar código").clicked() {
                match serde_json::from_str::<Build>(self.bimport.trim()) {
                    Ok(b) if data.items.iter().any(|i| i.name == b.item && i.kind == b.kind) => {
                        self.bpending = Some(b);
                        self.bimport.clear();
                        self.bmsg = "Build importada (guárdala si quieres conservarla)".into();
                    }
                    _ => self.bmsg = "Código no válido".into(),
                }
            }
            if !self.bmsg.is_empty() {
                ui.label(RichText::new(&self.bmsg).small().color(GREY));
            }
        });
        ui.add_space(4.0);
        let fin = builds::finals(build, data, item);
        let bon = builds::bonuses(build, data);
        egui::ScrollArea::vertical().show(ui, |ui| {
            // kind: 0 normal, 1 aura, 2 exilus
            let mut rows: Vec<(String, u8, usize)> = Vec::new();
            if item.kind == 0 {
                rows.push(("Aura".into(), 1, 0));
            }
            rows.push(("Exilus".into(), 2, 0));
            for i in 0..8 {
                rows.push((format!("Slot {}", i + 1), 0, i));
            }
            for (label, sk, i) in rows {
                let mods = builds::mods_for(data, item, sk == 1, sk == 2);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&label).color(Color32::GRAY));
                    if sk == 1 {
                        let cur = builds::aura_pol_of(build, item);
                        egui::ComboBox::from_id_salt(("pol", sk, i)).width(80.0).selected_text(if cur.is_empty() { "none".to_string() } else { cur.clone() }).show_ui(ui, |ui| {
                            for p in builds::POLS {
                                if ui.selectable_label(cur == *p, p.to_string()).clicked() {
                                    build.aura_pol = p.to_string();
                                }
                            }
                        });
                    } else {
                        let pol = if sk == 2 { &mut build.exilus_pol } else { &mut build.pols[i] };
                        let cur = pol.clone();
                        egui::ComboBox::from_id_salt(("pol", sk, i)).width(80.0).selected_text(cur).show_ui(ui, |ui| {
                            for p in builds::POLS {
                                ui.selectable_value(pol, p.to_string(), p);
                            }
                        });
                    }
                    let pol_now = if sk == 2 { build.exilus_pol.clone() } else if sk == 0 { build.pols[i].clone() } else { builds::aura_pol_of(build, item) };
                    let slot = match sk {
                        1 => &mut build.aura,
                        2 => &mut build.exilus,
                        _ => &mut build.slots[i],
                    };
                    let text = slot.as_ref().map(|(n, r)| format!("{n} (r{r})")).unwrap_or_else(|| "(vacío)".into());
                    egui::ComboBox::from_id_salt(("mod", sk, i)).width(230.0).selected_text(text).height(360.0).show_ui(ui, |ui| {
                        ui.text_edit_singleline(&mut self.bmod_filter);
                        if ui.selectable_label(false, "(vacío)").clicked() {
                            *slot = None;
                        }
                        let f = self.bmod_filter.to_lowercase();
                        for m in mods.iter().filter(|m| m.name.to_lowercase().contains(&f)).take(80) {
                            if ui.selectable_label(false, format!("{}  [{} · {}]", m.name, m.pol, m.drain)).clicked() {
                                *slot = Some((m.name.clone(), m.max_rank));
                            }
                        }
                    });
                    if let Some((n, r)) = slot.as_mut() {
                        if let Some(m) = data.mods.iter().find(|m| &m.name == n) {
                            let mut rk = *r as u32;
                            ui.add(egui::DragValue::new(&mut rk).range(0..=m.max_rank as u32).prefix("rango "));
                            *r = rk as u8;
                            let cost = if sk == 1 { m.drain + *r as i32 } else { builds::drain(m, *r, &pol_now) };
                            ui.label(format!("{}{}", if sk == 1 { "+" } else { "" }, cost));
                            if let Some(s) = m.stats.get(*r as usize) {
                                ui.label(RichText::new(s).color(Color32::LIGHT_GRAY));
                            }
                        }
                    }
                });
            }
            // Arcanos
            ui.add_space(6.0);
            ui.label(RichText::new("Arcanos").strong());
            let arcs = builds::arcanes_for(data, item.kind);
            for i in 0..build.arcanes.len() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Arcano {}", i + 1)).color(Color32::GRAY));
                    let slot = &mut build.arcanes[i];
                    let text = slot.as_ref().map(|(n, r)| format!("{n} (r{r})")).unwrap_or_else(|| "(vacío)".into());
                    egui::ComboBox::from_id_salt(("arc", i)).width(230.0).selected_text(text).height(360.0).show_ui(ui, |ui| {
                        ui.text_edit_singleline(&mut self.bmod_filter);
                        if ui.selectable_label(false, "(vacío)").clicked() {
                            *slot = None;
                        }
                        let f = self.bmod_filter.to_lowercase();
                        for a in arcs.iter().filter(|a| a.name.to_lowercase().contains(&f)) {
                            if ui.selectable_label(false, &a.name).clicked() {
                                *slot = Some((a.name.clone(), a.stats.len().saturating_sub(1) as u8));
                            }
                        }
                    });
                    if let Some((n, r)) = slot.as_mut() {
                        if let Some(a) = data.arcanes.iter().find(|a| &a.name == n && a.kind == item.kind) {
                            let mut rk = *r as u32;
                            ui.add(egui::DragValue::new(&mut rk).range(0..=a.stats.len().saturating_sub(1) as u32).prefix("rango "));
                            *r = rk as u8;
                            if let Some(s) = a.stats.get(*r as usize) {
                                ui.label(RichText::new(s).color(Color32::LIGHT_GRAY));
                            }
                        }
                    }
                });
            }
            // Estadísticas
            ui.add_space(8.0);
            ui.separator();
            ui.label(RichText::new("Estadísticas finales (aproximadas)").strong().color(GOLD));
            ui.horizontal_wrapped(|ui| {
                for (k, v) in &fin {
                    ui.label(RichText::new(format!("{k}: {v}")).strong());
                    ui.add_space(10.0);
                }
            });
            ui.add_space(4.0);
            ui.label(RichText::new("Bonos de los mods").color(Color32::GRAY));
            ui.horizontal_wrapped(|ui| {
                for (k, v) in &bon {
                    ui.label(format!("{v:+.0}% {k}"));
                    ui.add_space(8.0);
                }
            });
        });
        if changed_saved {
            crate::storage::save(builds::BUILDS_FILE, &self.saved_builds);
        }
    }

    fn sets_ui(&mut self, ui: &mut egui::Ui, data: &crate::builds::Data) {
        use crate::builds;
        ui.label(RichText::new("Un set agrupa builds guardadas: warframe, primaria, secundaria y cuerpo a cuerpo.").color(Color32::GRAY));
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label("Nombre:");
            ui.text_edit_singleline(&mut self.cur_set.name);
            if ui.button("Guardar set").clicked() && !self.cur_set.name.trim().is_empty() {
                self.cur_set.name = self.cur_set.name.trim().to_string();
                let s = self.cur_set.clone();
                match self.sets.iter_mut().find(|x| x.name == s.name) {
                    Some(e) => *e = s,
                    None => self.sets.push(s),
                }
                changed = true;
            }
            if ui.button("Borrar set").clicked() {
                let n = self.cur_set.name.clone();
                self.sets.retain(|s| s.name != n);
                changed = true;
            }
            egui::ComboBox::from_id_salt("set_load").selected_text("Cargar set").show_ui(ui, |ui| {
                for s in self.sets.clone() {
                    if ui.selectable_label(false, &s.name).clicked() {
                        self.cur_set = s;
                    }
                }
            });
        });
        ui.separator();
        let mut forma_total = 0;
        for k in 0..4 {
            ui.horizontal(|ui| {
                ui.label(RichText::new(builds::KINDS[k]).strong());
                let cur = if self.cur_set.parts[k].is_empty() { "(ninguna)".to_string() } else { self.cur_set.parts[k].clone() };
                egui::ComboBox::from_id_salt(("set_part", k)).width(260.0).selected_text(cur).show_ui(ui, |ui| {
                    if ui.selectable_label(false, "(ninguna)").clicked() {
                        self.cur_set.parts[k].clear();
                    }
                    for b in self.saved_builds.iter().filter(|b| b.kind == k) {
                        if ui.selectable_label(false, format!("{} ({})", b.name, b.item)).clicked() {
                            self.cur_set.parts[k] = b.name.clone();
                        }
                    }
                });
                if let Some(b) = self.saved_builds.iter().find(|b| b.kind == k && b.name == self.cur_set.parts[k]) {
                    if let Some(it) = data.items.iter().find(|i| i.name == b.item && i.kind == k) {
                        let s = builds::summary(b, data, it);
                        forma_total += s.forma;
                        let col = if s.used > s.cap { Color32::from_rgb(230, 110, 110) } else { Color32::from_rgb(120, 210, 130) };
                        ui.label(RichText::new(format!("{} · capacidad {}/{} · forma {}", it.name, s.used, s.cap, s.forma)).color(col));
                    }
                }
            });
        }
        ui.add_space(6.0);
        ui.label(RichText::new(format!("Forma total del set: {forma_total}")).strong().color(GOLD));
        if self.saved_builds.is_empty() {
            ui.label(RichText::new("Primero guarda builds en «Editor de build».").color(Color32::GRAY));
        }
        if changed {
            crate::storage::save(builds::SETS_FILE, &self.sets);
        }
    }

    fn rivens_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("Mods agrietados (Riven)");
        ui.label(RichText::new(format!("Abre el riven en el juego y pulsa {} (con el overlay en marcha). Se lee la pantalla y se compara con subastas recientes de WFMarket.", self.cfg.riven_key)).color(Color32::GRAY));
        ui.add_space(6.0);
        if self.riven_loaded.is_none_or(|t| t.elapsed().as_secs() >= 2) {
            self.riven_hist = crate::storage::load(crate::overlay::RIVEN_HISTORY);
            self.riven_loaded = Some(std::time::Instant::now());
        }
        ui.horizontal(|ui| {
            ui.label(format!("{} escaneos guardados", self.riven_hist.len()));
            if ui.button("Borrar historial").clicked() {
                crate::storage::save(crate::overlay::RIVEN_HISTORY, &Vec::<crate::overlay::RivenView>::new());
                self.riven_hist.clear();
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().show(ui, |ui| {
            if self.riven_hist.is_empty() {
                ui.label("Aún no has escaneado ningún riven.");
            }
            for v in &self.riven_hist {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&v.title).strong().color(GOLD));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new(&v.at).color(Color32::GRAY)));
                    });
                    for (name, val) in &v.stats {
                        let c = if *val < 0.0 { Color32::from_rgb(230, 110, 110) } else { Color32::from_rgb(120, 210, 130) };
                        ui.label(RichText::new(format!("{val:+.1}%  {name}")).color(c));
                    }
                    for f in &v.footer {
                        ui.label(RichText::new(f).color(Color32::LIGHT_GRAY));
                    }
                });
            }
        });
    }

    fn about_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("Acerca de").color(GOLD));
        ui.label(format!("WFInfo (Rust) v{}", env!("CARGO_PKG_VERSION")));
        ui.add_space(6.0);
        ui.label("Reescritura en Rust de WFInfo, un companion de Warframe sin Overwolf: overlay de precios de recompensas, equipment, reliquias, maestría, mercado y wiki.");
        ui.add_space(6.0);
        ui.label("Basado en WFInfo 9.8.0 de WFCD (licencia Apache-2.0).");
        ui.hyperlink_to("github.com/WFCD/WFinfo", "https://github.com/WFCD/WFinfo");
        ui.add_space(6.0);
        ui.label(RichText::new("Datos: api.warframestat.us, WFCD/warframe-items y wiki.warframe.com.").small().color(GREY));
        ui.label(RichText::new("No está afiliado a Digital Extremes.").small().color(GREY));
    }

    /// Descarga perfil y listados con el token guardado.
    fn wfm_refresh(&self, ctx: &egui::Context) {
        let (jwt, ctx) = (self.wfm_session.jwt.clone(), ctx.clone());
        let (status, profile, orders) = (self.wfm_status.clone(), self.wfm_profile.clone(), self.wfm_orders.clone());
        tokio::runtime::Handle::current().spawn(async move {
            *status.lock().unwrap() = Some("Cargando…".into());
            ctx.request_repaint();
            match crate::wfm::me(&jwt).await {
                Ok(p) => *profile.lock().unwrap() = Some(p),
                Err(e) => {
                    *status.lock().unwrap() = Some(format!("Token vencido o inválido, vuelve a iniciar sesión ({e})"));
                    ctx.request_repaint();
                    return;
                }
            }
            match crate::wfm::my_orders(&jwt).await {
                Ok(o) => {
                    *orders.lock().unwrap() = Some(o);
                    *status.lock().unwrap() = Some(String::new());
                }
                Err(e) => *status.lock().unwrap() = Some(format!("No se pudieron leer los listados: {e}")),
            }
            ctx.request_repaint();
        });
    }

    /// Aplica un login recién completado y carga perfil/listados una vez por sesión.
    fn wfm_ensure_loaded(&mut self, ctx: &egui::Context) {
        if let Some(sess) = self.wfm_login.lock().unwrap().take() {
            crate::wfm::save_session(&sess);
            self.wfm_session = sess;
            self.wfm_loaded = false;
        }
        if !self.wfm_session.jwt.is_empty() && !self.wfm_loaded {
            self.wfm_loaded = true;
            self.wfm_refresh(ctx);
        }
    }

    fn wfm_section(&mut self, ui: &mut egui::Ui) {
        self.wfm_ensure_loaded(ui.ctx());
        let status = self.wfm_status.lock().unwrap().clone().unwrap_or_default();
        egui::CollapsingHeader::new(RichText::new("warframe.market").strong().color(GOLD)).default_open(true).show(ui, |ui| {
            if self.wfm_session.jwt.is_empty() {
                ui.label("Inicia sesión para ver tus listados activos. La contraseña no se guarda; solo el token.");
                ui.horizontal(|ui| {
                    ui.label("Email");
                    let re = ui.add(egui::TextEdit::singleline(&mut self.wfm_email).desired_width(220.0));
                    // Ctrl+Alt+Q (AltGr+Q) = "@": egui descarta el texto con Ctrl+Alt.
                    if re.has_focus() && ui.input(|i| i.modifiers.ctrl && i.modifiers.alt && i.key_pressed(egui::Key::Q)) {
                        self.wfm_email.push('@');
                    }
                    if ui.small_button("@").on_hover_text("Insertar @ (si tu teclado no lo escribe aquí)").clicked() {
                        self.wfm_email.push('@');
                    }
                    ui.label("Contraseña");
                    let r = ui.add(egui::TextEdit::singleline(&mut self.wfm_pass).password(true).desired_width(160.0));
                    let go = ui.button("Entrar").clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                    if go && !self.wfm_email.is_empty() && !self.wfm_pass.is_empty() {
                        let (email, pass) = (self.wfm_email.trim().to_string(), std::mem::take(&mut self.wfm_pass));
                        let (out, status, ctx) = (self.wfm_login.clone(), self.wfm_status.clone(), ui.ctx().clone());
                        *status.lock().unwrap() = Some("Iniciando sesión…".into());
                        tokio::runtime::Handle::current().spawn(async move {
                            match crate::wfm::login(&email, &pass).await {
                                Ok(jwt) => {
                                    *out.lock().unwrap() = Some(crate::wfm::Session { jwt, name: email });
                                    *status.lock().unwrap() = Some(String::new());
                                }
                                Err(e) => *status.lock().unwrap() = Some(e),
                            }
                            ctx.request_repaint();
                        });
                    }
                });
                if !status.is_empty() {
                    ui.colored_label(egui::Color32::LIGHT_RED, status);
                }
                return;
            }
            let profile = self.wfm_profile.lock().unwrap().clone();
            ui.horizontal(|ui| {
                if let Some(p) = &profile {
                    ui.label(format!("Sesión: {}", p.name));
                    if let Some(mr) = p.mastery_rank {
                        ui.label(format!("· MR {mr}"));
                        if ui.small_button("Usar en Maestría").clicked() {
                            self.mastery_rank = mr;
                            crate::mastery::save_rank(mr);
                        }
                    }
                }
                if ui.button("Actualizar").clicked() {
                    self.wfm_refresh(ui.ctx());
                }
                if ui.button("Cerrar sesión").clicked() {
                    self.wfm_session = Default::default();
                    crate::wfm::save_session(&self.wfm_session);
                    *self.wfm_profile.lock().unwrap() = None;
                    *self.wfm_orders.lock().unwrap() = None;
                    *self.wfm_status.lock().unwrap() = None;
                }
            });
            if !status.is_empty() {
                ui.colored_label(egui::Color32::LIGHT_RED, status);
            }
            if let Some(orders) = self.wfm_orders.lock().unwrap().as_ref() {
                let sells: Vec<_> = orders.iter().filter(|o| o.kind == "sell").collect();
                let total: u64 = sells.iter().map(|o| o.platinum * o.quantity).sum();
                ui.label(format!("Listados de venta activos: {} · valor {total}p · compras: {}", sells.len(), orders.len() - sells.len()));
                egui::Grid::new("wfm_orders").striped(true).num_columns(5).spacing([24.0, 2.0]).show(ui, |ui| {
                    for o in orders {
                        ui.label(if o.kind == "sell" { "Venta" } else { "Compra" });
                        ui.label(&o.item);
                        ui.label(format!("{}p", o.platinum));
                        ui.label(format!("x{}", o.quantity));
                        ui.label(if o.visible { "" } else { "oculto" });
                        ui.end_row();
                    }
                });
            }
        });
        ui.separator();
    }

    fn market_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("Mercado").color(GOLD));
        self.wfm_section(ui);
        let prices = self.prices.lock().unwrap();
        let Some(prices) = prices.as_ref() else {
            ui.weak("Cargando precios…");
            return;
        };
        let mut rows: Vec<(String, u32, f64)> = Vec::new();
        for prime in self.eqmt.lock().unwrap().values() {
            for (name, part) in &prime.parts {
                if part.owned > 0 {
                    let unit = prices::price_of(prices, name).map_or(0.0, |p| p.platinum);
                    rows.push((name.clone(), part.owned, unit));
                }
            }
        }
        rows.sort_by(|a, b| (b.1 as f64 * b.2).total_cmp(&(a.1 as f64 * a.2)));
        let total: f64 = rows.iter().map(|r| r.1 as f64 * r.2).sum();
        ui.label(format!("Valor total: {total:.0}p · {} partes distintas", rows.len()));
        ui.separator();
        if rows.is_empty() {
            ui.weak("No se detectaron partes en tu inventario todavía.");
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("market_grid").striped(true).num_columns(4).spacing([24.0, 4.0]).show(ui, |ui| {
                ui.strong("Parte");
                ui.strong("Cant.");
                ui.strong("Unidad");
                ui.strong("Total");
                ui.end_row();
                for (name, qty, unit) in &rows {
                    ui.label(name);
                    ui.label(qty.to_string());
                    ui.label(format!("{unit:.0}p"));
                    ui.label(RichText::new(format!("{:.0}p", *qty as f64 * unit)).strong().color(GOLD));
                    ui.end_row();
                }
            });
        });
    }

    fn missing_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("Qué me falta").color(GOLD));
        ui.label(RichText::new("Partes Prime que aún no tienes y su coste estimado en platino").color(GREY));
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.miss_hide_mastered, "Ocultar dominados");
            ui.checkbox(&mut self.miss_hide_vaulted, "Ocultar vaulted");
        });
        ui.add_space(6.0);
        let prices = self.prices.lock().unwrap();
        let Some(prices) = prices.as_ref() else {
            ui.label("Cargando precios…");
            return;
        };
        let eq = self.eqmt.lock().unwrap();
        // (nombre, vaulted, [(parte, faltan, precio unidad)], total)
        let mut rows: Vec<(String, bool, Vec<(String, u32, f64)>, f64)> = Vec::new();
        for (name, p) in eq.iter() {
            if (self.miss_hide_mastered && p.mastered) || (self.miss_hide_vaulted && p.vaulted) {
                continue;
            }
            let parts: Vec<_> = p
                .parts
                .iter()
                .filter_map(|(pn, pt)| {
                    let need = pt.count.max(1).saturating_sub(pt.owned);
                    (need > 0).then(|| (pn.clone(), need, prices::price_of(prices, pn).map_or(0.0, |x| x.platinum)))
                })
                .collect();
            if parts.is_empty() {
                continue;
            }
            let total = parts.iter().map(|(_, n, pl)| *n as f64 * pl).sum();
            rows.push((name.clone(), p.vaulted, parts, total));
        }
        rows.sort_by(|a, b| b.3.total_cmp(&a.3).then(a.0.cmp(&b.0)));
        let grand: f64 = rows.iter().map(|r| r.3).sum();
        let n_parts: u32 = rows.iter().flat_map(|r| r.2.iter().map(|x| x.1)).sum();
        ui.label(RichText::new(format!("{} primes incompletos · {} partes · ≈ {:.0} platino en total", rows.len(), n_parts, grand)).strong());
        ui.add_space(6.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (name, vaulted, parts, total) in &rows {
                let title = format!("{name}{} — {:.0} p", if *vaulted { " (vaulted)" } else { "" }, total);
                egui::CollapsingHeader::new(title).id_salt(name).show(ui, |ui| {
                    for (pn, need, pl) in parts {
                        let tail = if *pl > 0.0 { format!("{:.0} p", pl * *need as f64) } else { "sin precio".into() };
                        ui.label(format!("{pn} ×{need} · {tail}"));
                    }
                });
            }
        });
    }

    fn mastery_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("Maestría").color(GOLD));
        ui.horizontal(|ui| {
            ui.label("Rango actual:");
            if ui.add(egui::DragValue::new(&mut self.mastery_rank).range(0..=40)).changed() {
                crate::mastery::save_rank(self.mastery_rank);
            }
        });
        self.start_builds(ui.ctx());
        // Puntos reales por ítems dominados (Prime + no Prime).
        let (mut have, mut total) = (0u64, 0u64);
        {
            let eq = self.eqmt.lock().unwrap();
            for p in eq.values() {
                let xp = crate::mastery::prime_xp(&equipment::display_type(&p.kind), "");
                total += xp;
                if p.mastered {
                    have += xp;
                }
            }
            for (n, p) in eq.iter() {
                // Corrige Odonata Prime y similares (nombre conocido).
                if n.starts_with("Odonata") && p.kind.contains("Arch") {
                    let base = crate::mastery::prime_xp(&equipment::display_type(&p.kind), "");
                    let fix = crate::mastery::prime_xp("Archwing", n) as i64 - base as i64;
                    total = (total as i64 + fix) as u64;
                    if p.mastered {
                        have = (have as i64 + fix) as u64;
                    }
                }
            }
        }
        let mut np_n = (0usize, 0usize);
        if let Some(d) = self.bdata.lock().unwrap().as_ref() {
            for (c, g, n) in crate::builds::nonprime(d) {
                let xp = crate::builds::np_xp(c, &g);
                total += xp;
                np_n.1 += 1;
                if self.np_done.contains(&n) {
                    have += xp;
                    np_n.0 += 1;
                }
            }
        } else {
            ui.weak("Cargando equipo no Prime (los puntos serán parciales)...");
        }
        ui.horizontal(|ui| {
            let mut ch = false;
            for (i, n) in ["Zaw", "Kitgun", "Amp"].iter().enumerate() {
                ui.label(format!("{n} (rango 30):"));
                ch |= ui.add(egui::DragValue::new(&mut self.mastery_extra[i]).range(0..=40)).changed();
            }
            if ch {
                crate::storage::save("mastery_extra.json", &self.mastery_extra);
            }
            ui.weak("3000 puntos cada uno");
        });
        let extra_xp: u64 = self.mastery_extra.iter().map(|&n| n as u64 * 3000).sum();
        let all_xp = have + self.mastery_other + extra_xp;
        let est = crate::mastery::rank_for(all_xp);
        ui.horizontal(|ui| {
            ui.label("Otros puntos (misiones, intrínsecos, etc.):");
            if ui.add(egui::DragValue::new(&mut self.mastery_other).speed(100.0).range(0..=2_250_000)).changed() {
                crate::mastery::save_other(self.mastery_other);
            }
            if ui.button("Calibrar con mi rango").on_hover_text("Ajusta «otros puntos» para que el total de puntos coincida con el rango actual que escribiste").clicked() {
                self.mastery_other = crate::mastery::xp_for_rank(self.mastery_rank).saturating_sub(have + extra_xp);
                crate::mastery::save_other(self.mastery_other);
            }
        });
        let next = crate::mastery::xp_for_rank(est + 1);
        ui.label(RichText::new(format!("Rango estimado: {est}  ·  {all_xp} puntos")).strong().color(GOLD));
        if est < 30 {
            let base = crate::mastery::xp_for_rank(est);
            let frac = (all_xp - base) as f32 / (next - base) as f32;
            ui.add(egui::ProgressBar::new(frac.clamp(0.0, 1.0)).text(format!("{} / {} para rango {}", all_xp - base, next - base, est + 1)).desired_width(420.0));
        }
        ui.label(RichText::new(format!(
            "Ítems dominados: {} puntos de {} posibles (no Prime: {}/{})  ·  Para MR30 faltan {} puntos",
            have, total, np_n.0, np_n.1, crate::mastery::MAX_XP.saturating_sub(all_xp)
        )).color(GREY));
        ui.separator();
        let sum = crate::mastery::summarize(&self.eqmt.lock().unwrap(), self.mastery_rank);
        ui.label(format!("Necesitas {} XP para llegar a rango {}", sum.xp_to_next, self.mastery_rank + 1));
        ui.separator();
        egui::ScrollArea::vertical().max_height(ui.available_height() - 40.0).show(ui, |ui| {
            if sum.items.is_empty() {
                ui.weak("No se encontraron ítems completos sin maestrizar.");
            }
            for c in &sum.items {
                ui.horizontal(|ui| {
                    ui.label(&c.name);
                    ui.label(RichText::new(&c.category).small().color(GOLD));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(format!("+{} XP", c.xp));
                    });
                });
            }
        });
        ui.separator();
        if sum.available >= sum.xp_to_next {
            ui.label(format!("Con estos ítems: +{} XP → ¡alcanza para rango {}!", sum.available, self.mastery_rank + 1));
        } else {
            ui.label(format!("Con estos ítems: +{} XP → aún faltarían {} XP para rango {}", sum.available, sum.xp_to_next - sum.available, self.mastery_rank + 1));
        }
    }

    fn catalog_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("Catálogo completo").color(GOLD));
        let guard = self.catalog.lock().unwrap();
        let Some(items) = guard.as_ref() else {
            ui.label("Descargando catálogo (la primera vez puede tardar unos segundos)...");
            return;
        };
        ui.label(RichText::new(format!("{} ítems", items.len())).small().color(GREY));
        ui.horizontal_wrapped(|ui| {
            for (label, value) in CATEGORIES {
                if ui.selectable_label(self.cat_filter == value, label).clicked() {
                    self.cat_filter = value;
                }
            }
        });
        ui.add(egui::TextEdit::singleline(&mut self.cat_search).hint_text("Buscar…").desired_width(f32::INFINITY));
        ui.separator();

        let term = self.cat_search.trim().to_lowercase();
        let rows: Vec<&CatalogItem> = items
            .iter()
            .filter(|i| self.cat_filter.is_none_or(|c| i.category == c) && i.name.to_lowercase().contains(&term))
            .collect();
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, 22.0, rows.len(), |ui, range| {
            for item in &rows[range] {
                let mut owned = self.owned.contains(&item.name);
                let before = owned;
                ui.horizontal(|ui| {
                    ui.checkbox(&mut owned, &item.name);
                    ui.label(RichText::new(&item.category).small().color(GREY));
                    if item.tradable {
                        ui.label(RichText::new("comerciable").small().color(GOLD));
                    }
                });
                if owned != before {
                    ownership::set_owned(&item.name, owned);
                    if owned { self.owned.insert(item.name.clone()); } else { self.owned.remove(&item.name); }
                }
            }
        });
    }

    fn prices_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("Precios").color(GOLD));
        if let Some(e) = self.price_error.lock().unwrap().as_ref() {
            ui.colored_label(Color32::LIGHT_RED, format!("Error al descargar precios: {e}"));
            return;
        }
        let guard = self.prices.lock().unwrap();
        let Some(map) = guard.as_ref() else {
            ui.label("Descargando precios...");
            return;
        };
        // Alertas de precio
        let mut alerts_changed = false;
        let mut remove: Option<usize> = None;
        if !self.alerts.is_empty() {
            ui.label(RichText::new("Alertas (aviso cuando el precio baja o iguala tu límite)").strong());
            for (i, (name, limit)) in self.alerts.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let cur = prices::price_of(map, name).map(|p| p.platinum);
                    let hit = cur.is_some_and(|c| c <= *limit);
                    ui.label(RichText::new(name.as_str()).color(if hit { Color32::LIGHT_GREEN } else { Color32::WHITE }));
                    ui.label(RichText::new(match cur { Some(c) => format!("ahora {c:.1} p"), None => "sin precio".into() }).small().color(GREY));
                    ui.label("límite");
                    alerts_changed |= ui.add(egui::DragValue::new(limit).range(0.0..=100000.0).speed(1.0).suffix(" p")).changed();
                    if hit {
                        ui.label(RichText::new("¡Disponible!").strong().color(Color32::LIGHT_GREEN));
                    }
                    if ui.small_button("Quitar").clicked() {
                        remove = Some(i);
                    }
                });
            }
            ui.separator();
        }
        if let Some(i) = remove {
            self.alerts.remove(i);
            alerts_changed = true;
        }
        if alerts_changed {
            crate::storage::save("price_alerts_rs.json", &self.alerts);
        }
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.price_search).hint_text("Buscar item…").desired_width(ui.available_width() - 150.0));
            if ui.button("Actualizar precios").clicked() {
                let (p, e, cx) = (self.prices.clone(), self.price_error.clone(), ui.ctx().clone());
                self.rt.spawn(async move {
                    if let Ok(map) = prices::fetch_prices().await {
                        *e.lock().unwrap() = None;
                        *p.lock().unwrap() = Some(map);
                    }
                    cx.request_repaint();
                });
            }
        });
        let term = self.price_search.trim().to_lowercase();
        let mut rows: Vec<(&String, &Price)> = map.iter().filter(|(n, _)| n.to_lowercase().contains(&term)).collect();
        rows.sort_by(|a, b| b.1.platinum.total_cmp(&a.1.platinum));
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, 22.0, rows.len(), |ui, range| {
            for (name, p) in &rows[range] {
                ui.horizontal(|ui| {
                    ui.label(*name);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let has = self.alerts.iter().any(|a| &a.0 == *name);
                        if !has && ui.small_button("+ alerta").on_hover_text("Crear alerta (límite 10 % por debajo)").clicked() {
                            self.alerts.push(((*name).clone(), (p.platinum * 0.9).floor()));
                            crate::storage::save("price_alerts_rs.json", &self.alerts);
                        }
                        ui.label(RichText::new(format!("vol {}", p.volume)).small().color(GREY));
                        ui.label(RichText::new(format!("{:.1} p", p.platinum)).color(GOLD));
                    });
                });
            }
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::SidePanel::left("nav").exact_width(168.0).resizable(false).show(ctx, |ui| {
            ui.add_space(10.0);
            ui.label(RichText::new("WFInfo").size(22.0).strong().color(GOLD));
            ui.label(RichText::new("Warframe companion").size(11.0).color(Color32::GRAY));
            ui.add_space(6.0);
            let mut item = |ui: &mut egui::Ui, cur: &mut Tab, tab: Tab, label: &str| {
                let w = ui.available_width();
                let txt = RichText::new(label).size(14.0);
                if ui.add_sized([w, 28.0], egui::SelectableLabel::new(*cur == tab, txt)).clicked() {
                    *cur = tab;
                }
            };
            let heading = |ui: &mut egui::Ui, t: &str| {
                ui.add_space(10.0);
                ui.label(RichText::new(t.to_uppercase()).size(10.5).strong().color(Color32::GRAY));
                ui.add_space(2.0);
            };
            ui.spacing_mut().item_spacing.y = 2.0;
            heading(ui, "Principal");
            item(ui, &mut self.tab, Tab::Overview, "Vista general");
            heading(ui, "Colección");
            item(ui, &mut self.tab, Tab::Equipment, "Equipment");
            item(ui, &mut self.tab, Tab::Relics, "Reliquias");
            item(ui, &mut self.tab, Tab::Mastery, "Maestría");
            item(ui, &mut self.tab, Tab::Missing, "Qué me falta");
            heading(ui, "Mercado");
            item(ui, &mut self.tab, Tab::Market, "Mi cuenta WFMarket");
            item(ui, &mut self.tab, Tab::Prices, "Precios");
            item(ui, &mut self.tab, Tab::Rivens, "Mods agrietados");
            ui.add_space(6.0);
            heading(ui, "Herramientas");
            item(ui, &mut self.tab, Tab::Builds, "Builds");
            heading(ui, "Base de datos");
            item(ui, &mut self.tab, Tab::Catalog, "Catálogo");
            item(ui, &mut self.tab, Tab::Wiki, "Wiki");
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                ui.add_space(8.0);
                item(ui, &mut self.tab, Tab::About, "Acerca de");
                item(ui, &mut self.tab, Tab::Settings, "Ajustes");
                ui.separator();
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| match self.tab {
            Tab::Overview => self.overview(ui),
            Tab::Equipment => self.equipment_tab(ui),
            Tab::Relics => self.relics_tab(ui),
            Tab::Mastery => self.mastery_tab(ui),
            Tab::Missing => self.missing_tab(ui),
            Tab::Market => self.market_tab(ui),
            Tab::Wiki => self.wiki_tab(ui),
            Tab::Settings => self.settings_tab(ui),
            Tab::About => self.about_tab(ui),
            Tab::Rivens => self.rivens_tab(ui),
            Tab::Builds => self.builds_tab(ui),
            Tab::Catalog => self.catalog_tab(ui),
            Tab::Prices => self.prices_tab(ui),
        });
    }
}

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 620.0]).with_title("WFInfo").with_icon(egui::IconData { rgba: crate::overlay::ICON_RGBA.to_vec(), width: 64, height: 64 }),
        ..Default::default()
    };
    eframe::run_native("WFInfo", options, Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))))
}
