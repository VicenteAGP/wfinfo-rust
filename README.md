# WFInfo Rust

Reescritura en Rust de una herramienta de apoyo para Warframe: lee con OCR las recompensas de reliquias y los rivens en pantalla y muestra precios, volumen y ducados en un overlay.

> Proyecto de fans, sin relación con Digital Extremes. Warframe es marca de sus propietarios.

## Qué hace

- **Recompensas de reliquia:** detecta las tarjetas y muestra precio, volumen y ducados en un overlay.
- **Riven (tecla F7):** lee stats, da un veredicto y busca subastas parecidas.
- **Bandeja del sistema:** corre en segundo plano con prioridad baja (~0,25 % de un núcleo en reposo).
- **Ajustes:** teclas de escaneo configurables (F6–F12, Pausa), idioma, autoarranque, copia de seguridad.
- **Warframe Market:** inicio de sesión opcional para ver tus listados; solo se guarda el token, nunca la contraseña.

## Tecnología

Rust (edición 2024) · `eframe`/egui para la interfaz · `tokio` + `reqwest` para red · OCR nativo de Windows (`Windows.Media.Ocr`) · `xcap` para capturas · `tray-icon`.

## Compilar

Requiere Windows 10/11 y [Rust](https://rustup.rs).

```powershell
cargo build --release
```

El ejecutable queda en `target\release\wfinfo.exe`.

## Pruebas

Los tests unitarios se ejecutan con `cargo test`. Las pruebas manuales dentro del juego están en [CHECKLIST_PRUEBAS.md](CHECKLIST_PRUEBAS.md).

## Estructura

| Archivo | Función |
|---|---|
| `src/ocr.rs`, `capture.rs` | Captura de pantalla y OCR |
| `src/matcher.rs` | Coincidencia aproximada de nombres |
| `src/prices.rs`, `wfm.rs`, `wiki.rs` | Precios y datos externos |
| `src/riven.rs` | Análisis de rivens |
| `src/overlay.rs`, `gui.rs` | Overlay e interfaz |
| `src/settings.rs`, `storage.rs` | Ajustes y datos locales |

## Licencia

MIT. Ver [LICENSE](LICENSE).
