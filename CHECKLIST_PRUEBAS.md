# Lista de comprobación — WFInfo Rust

Antes de empezar: cierra tu `wfinfo.exe`, abre el nuevo (`target\release\wfinfo.exe`, o pulsa "Instalar" en Ajustes → Sistema si usas la carpeta fija). Si algo falla, revisa `%APPDATA%\WFInfo\debug.log` (activa "debug" en Ajustes).

## En el juego
- [ ] **Recompensas de reliquia:** abre una reliquia; el overlay sale debajo de las tarjetas con precio, volumen y ducados.
- [ ] **Forma Blueprint:** si sale una Forma, el overlay muestra su información (sin "0 · 0 ducados").
- [ ] **Riven (F7):** abre un riven a pantalla completa y pulsa F7. Debe salir la tarjeta con stats, línea "Veredicto: …" y subastas parecidas. Prueba también sin riven: debe decir "Riven no detectado".
- [ ] **Otras teclas de escaneo:** comprueba cada tecla configurada y que Impr Pant ya no interfiere con los recortes.
- [ ] **Ctrl+Alt+Q:** en un campo de texto (correo) escribe "@".

## Bandeja y arranque
- [ ] Icono en la bandeja; menú: abrir, ajustes, "Salir" funcionan.
- [ ] Ajustes → Sistema: "Instalar en carpeta fija", "Crear acceso directo", autoarranque con Windows.
- [ ] Exportar copia (crea `WFInfoRust_backup.zip` en el Escritorio) e Importar copia (reinicia la app después).

## WFMarket
- [ ] Iniciar sesión (escribes tú la contraseña); el estado sale como conectado.
- [ ] Ver tus órdenes y crear/editar/borrar una orden de prueba.

## Pestañas
- [ ] **Precios:** "Actualizar precios"; "+ alerta" crea una alerta; "¡Disponible!" sale cuando el precio baja del límite; "Quitar".
- [ ] **Qué me falta:** lista de primes incompletos con coste total; filtros dominados/vaulted.
- [ ] **Maestría:** rango estimado, "Otros puntos", "Calibrar con mi rango", contadores Zaw/Kitgun/Amp.
- [ ] **Equipo:** orden por tipo, items no Prime, Archwing, Compañeros, Necramech.
- [ ] **Reliquias:** `[TOP]` en las 3 primeras, "mejor:" en cada título, filtro Radiant y vaulted.

## Builds y sets
- [ ] Crear build; dos items con el mismo nombre quedan separados.
- [ ] Aura: elegir polaridad; la capacidad y el contador de Formas cambian (coincide ×2, no coincide 80 %).
- [ ] Arcanos y estadísticas finales se ven coherentes con el juego (son aproximadas).
- [ ] "Copiar texto", "Copiar código" y "Importar código" (pega el código en otra build).
- [ ] Sets de armas: guardar, cerrar la app, reabrir y cargar.

## Qué anotar si algo falla
Pestaña o tecla, qué esperabas, qué pasó, y las últimas líneas de `debug.log`.
