use xcap::Monitor;

/// Captura el monitor principal y lo guarda como PNG.
pub fn screenshot(path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let monitors = Monitor::all()?;
    let monitor = monitors
        .iter()
        .find(|m| m.is_primary().unwrap_or(false))
        .or(monitors.first())
        .ok_or("no hay monitores")?;
    monitor.capture_image()?.save(path)?;
    Ok(())
}

/// Recorta la franja de recompensas de una captura y devuelve `cols` columnas.
/// Medidas base a 1920x1080 (las mismas que usa WFInfo original), escaladas por altura.
pub fn reward_columns(img: &xcap::image::RgbaImage, cols: u32) -> Vec<xcap::image::RgbaImage> {
    use xcap::image::imageops::crop_imm;
    let (w, h) = img.dimensions();
    let s = h as f32 / 1080.0;
    let strip_w = (968.0 * s) as u32;
    let left = (w / 2).saturating_sub(strip_w / 2);
    let top = (h as f32 / 2.0 - 129.0 * s) as u32;
    let bottom = (h as f32 / 2.0 - 40.5 * s) as u32;
    let col_w = strip_w / cols;
    (0..cols)
        .map(|i| crop_imm(img, left + i * col_w, top, col_w, bottom - top).to_image())
        .collect()
}

/// Igual que `screenshot` pero devuelve la imagen en memoria.
pub fn screenshot_image() -> Result<xcap::image::RgbaImage, Box<dyn std::error::Error>> {
    let monitors = Monitor::all()?;
    let monitor = monitors
        .iter()
        .find(|m| m.is_primary().unwrap_or(false))
        .or(monitors.first())
        .ok_or("no hay monitores")?;
    Ok(monitor.capture_image()?)
}
