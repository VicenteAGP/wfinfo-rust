# WFInfo Rust

Port en Rust de [WFInfo](https://github.com/WFCD/WFinfo), la herramienta de apoyo para **Warframe**. Lee con OCR las recompensas de reliquia y los rivens que aparecen en pantalla y muestra precio, volumen y ducados en un overlay transparente, además de ofrecer un catálogo, un editor de builds y un seguimiento de maestría.

> Proyecto de fans, sin relación con Digital Extremes ni con el equipo de WFInfo. Warframe es marca de sus propietarios. No modifica ni lee la memoria del juego: solo captura la pantalla y vigila el archivo `EE.log`.

## Características

**En el juego**
- **Recompensas de reliquia:** detecta la pantalla de recompensas (vigilando `EE.log`) y pinta un overlay click-through bajo cada tarjeta con precio en platino, volumen y ducados. Reconoce también las Formas.
- **Riven (F7 por defecto):** lee el texto del riven, calcula un veredicto y lo compara con subastas recientes de warframe.market.
- **Escaneo manual:** tecla configurable (F6–F12 o Pausa) para forzar una lectura.
- **Últimas recompensas elegidas:** guarda las 8 más recientes.

**Aplicación**
- **Vista general, Catálogo y Precios:** equipment Prime y reliquias con tu progreso, y catálogo de Warframes y armas no-Prime con marca de "poseído".
- **Maestría:** lista los Primes completos y sin dominar y calcula la XP que aportarían al siguiente rango.
- **Builds:** editor con capacidad, polaridades, Forma y Reactor, y sets (Warframe + armas).
- **Wiki:** búsqueda en wiki.warframe.com.
- **Warframe Market:** inicio de sesión opcional para ver tus listados activos. Solo se guarda el token; la contraseña nunca se escribe a disco.

**Sistema**
- Icono en la bandeja con menú (abrir, ajustes, salir) y prioridad de proceso baja para no competir con el juego (~0,25 % de un núcleo y ~90 MB en reposo).
- Instalación en carpeta fija, acceso directo y autoarranque con Windows.
- Exportar e importar copia de seguridad en un `.zip`.
- Registro de depuración opcional.

## Cómo funciona

1. `log.rs` vigila `EE.log` y detecta la pantalla de recompensas.
2. `capture.rs` (xcap) captura la pantalla y `ocr.rs` lee el texto con el motor nativo de Windows (`Windows.Media.Ocr`), sin descargar modelos.
3. `matcher.rs` empareja cada línea con el nombre de ítem más parecido (distancia de edición, `strsim`).
4. `prices.rs`, `equipment.rs` y `riven.rs` consultan los datos y `overlay.rs` los dibuja sobre las tarjetas.

Fuentes de datos: [api.warframestat.us](https://api.warframestat.us) (precios y equipment), [warframe.market](https://warframe.market) (rivens y listados), [WFCD/warframe-items](https://github.com/WFCD/warframe-items) (catálogo, con caché de 7 días) y [wiki.warframe.com](https://wiki.warframe.com).

## Requisitos

- Windows 10 u 11 (usa el OCR y las APIs de Windows).
- Warframe en modo ventana sin bordes o ventana para que el overlay sea visible.
- [Rust](https://rustup.rs) para compilar desde el código.

## Compilar y ejecutar

```powershell
cargo build --release
.\target\release\wfinfo.exe
```

También hay utilidades de línea de comandos para depurar:

```powershell
wfinfo capture captura.png        # guarda una captura de pantalla
wfinfo ocr C:\ruta\imagen.png     # OCR de una imagen y coincidencia con precios
```

## Uso

1. Abre `wfinfo.exe`; se queda en la bandeja.
2. Entra en Warframe y abre una reliquia: el overlay aparece solo.
3. Para un riven, ábrelo a pantalla completa y pulsa **F7**.
4. En Ajustes puedes cambiar las teclas, la duración del overlay (14 s por defecto), el idioma y activar el modo debug.

## Datos locales

Todo se guarda en `%APPDATA%\WFInfo` (`settings.json`, `eqmt_data.json`, `relic_data.json`, `recent_picks.json`, `catalog_owned.json`, `wfm_session.json`). Los formatos son compatibles con el WFInfo original en C#, así que puedes compartir carpeta con él.

## Pruebas

```powershell
cargo test
```

Las pruebas manuales dentro del juego están en [CHECKLIST_PRUEBAS.md](CHECKLIST_PRUEBAS.md).

## Estructura

| Archivo | Función |
|---|---|
| `main.rs` | Punto de entrada y comandos `capture` / `ocr` |
| `capture.rs`, `ocr.rs` | Captura de pantalla y OCR |
| `matcher.rs` | Coincidencia aproximada de nombres |
| `log.rs` | Vigilancia de `EE.log` |
| `prices.rs`, `equipment.rs`, `catalog.rs` | Precios, equipment y catálogo |
| `riven.rs`, `wfm.rs`, `wiki.rs` | Rivens, warframe.market y wiki |
| `builds.rs`, `mastery.rs` | Editor de builds y maestría |
| `overlay.rs`, `gui.rs` | Overlay transparente e interfaz egui |
| `settings.rs`, `storage.rs`, `ownership.rs`, `recent_picks.rs` | Ajustes y datos locales |

## Tecnología

Rust (edición 2024) · `eframe`/egui · `tokio` + `reqwest` (rustls) · `serde` · `xcap` · `tray-icon` · crate `windows` · `winresource` para el icono del exe.

## Créditos y licencia

Basado en el trabajo del proyecto [WFInfo](https://github.com/WFCD/WFinfo) (WFCD), publicado bajo Apache 2.0, y en los datos de WFCD, warframestat.us y warframe.market.

Desarrollado por VicenteAGP con la ayuda de [Claude Code](https://claude.com/claude-code) (Anthropic), que participó en el diseño, la escritura del código y la optimización.

Licencia [Apache 2.0](LICENSE). Consulta [NOTICE](NOTICE).
