# Stack de UI en Rust para Ramal: Tauri vs egui vs Iced vs Slint vs gpui

Ticket: #3 (mapa #1). Fecha de corte: 14 de diciembre de 2026.

## Pregunta

¿Qué stack de UI de escritorio en Rust encaja mejor con Ramal? Criterios: grafo virtualizado de más de 100.000 filas con desplazamiento fluido; aspecto nativo en Windows y macOS (menús, atajos, HiDPI, modo oscuro); madurez y mantenimiento a diciembre de 2026; i18n y accesibilidad; empaquetado y firma; tamaño del binario.

## Resumen

- **Recomendación:** **gpui** (con GPUI Kit, antes `gpui-component`) como apuesta principal y **Tauri 2** como alternativa a prototipar en paralelo. La decisión final depende de un prototipo con el mismo caso de prueba: 100k commits, scroll continuo y selección de un commit.
- **Por qué no reutilizar neo tal cual:** la UI Preact de neo-git-graph **no está virtualizada**. Dibuja el grafo entero como un único `<svg>` con un `<path>` por trazo y un `<circle>` por commit, y pinta todas las filas de la tabla (`commits.map(...)`). Se apoya en la paginación `initialLoadCommits`/`loadMoreCommits`. Con Tauri se podrían portar el layout (`src/webview/graph/*`) y los componentes, pero el grafo y la tabla habría que reescribirlos de todos modos con virtualización y canvas. Por tanto, la "reutilización gratis" que favorece a Tauri es menor de lo que parece.
- **Descartados para el MVP:** **Iced**, porque no publica versión desde 0.14 (diciembre de 2025), se declara "experimental software" y su soporte de lectores de pantalla no está integrado. **egui**, porque su modelo de modo inmediato rinde con `show_rows`, pero no da aspecto nativo, no trae menús nativos ni i18n, y su propio README avisa del coste de CPU en áreas de scroll grandes. **Slint** es viable y muy completo (i18n con gettext, AccessKit, menús nativos con muda, `ListView` virtualizado). Queda tercero porque su lenguaje DSL `.slint` añade una capa, y porque un grafo dibujado a mano encaja peor que en gpui (Path/canvas) o en el web (Canvas 2D). Su licencia es compatible con Ramal: GPLv3 o Royalty-free 2.0 con atribución.

## Tabla comparativa

Leyenda: ✅ bien resuelto · ⚠️ resoluble con trabajo o con matices · ❌ carencia relevante.

| Criterio | Tauri 2 (web: WebView2/WKWebView) | egui 0.38 | Iced 0.14 | Slint 1.19 | gpui 0.3 (+ GPUI Kit 0.13) |
|---|---|---|---|---|---|
| **Grafo virtualizado de 100k filas** | ⚠️ Se puede (Canvas 2D o virtual list en JS), pero hay que **reescribir** la tabla y el grafo de neo, que no virtualizan. Los datos cruzan IPC: los `Channel` están pensados para flujos rápidos y ordenados, y los eventos JSON "no son para alto rendimiento" [T2]. | ✅/⚠️ `ScrollArea::show_rows` solo dibuja lo visible. Hace un layout completo por frame, y el README advierte que los scroll grandes cuestan CPU si no se recorta [E1]. | ⚠️ `scrollable` + `canvas`; virtualización manual. | ✅ `ListView` "solo instancia los elementos visibles" [S3]. El grafo se haría con `Path` o con renderizado propio. | ✅ `uniform_list` (ejemplo oficial) y tablas de GPUI Kit con "virtual scrolling… cientos de miles de filas" [G3]. Probado en Zed (editor de alto rendimiento, Metal/DX11) [G1]. |
| **Aspecto nativo** (menús, atajos, HiDPI, modo oscuro) | ✅ Menús nativos (muda), HiDPI y `prefers-color-scheme`. El contenido es HTML: se nota "web" salvo con trabajo de CSS. | ❌ Estilo propio. Sin barra de menú nativa (se puede añadir muda aparte). Sigue el tema del sistema. | ❌ Estilo propio. Sin menús nativos integrados. | ✅ `MenuBar` nativo en macOS con muda y atajos en el menú nativo [S2]. `ContextMenuArea` nativo en macOS. Estilos `fluent`/`cupertino`. `Palette.color-scheme`. | ✅/⚠️ Menús de sistema (`set_menus`, `SystemMenuType`) [G2]. Controles de GPUI Kit "inspirados en macOS y Windows" con temas [G3]. No usa widgets del SO. |
| **Madurez y mantenimiento (dic. 2026)** | ✅ v2.13.1 (12-12-2026), muy activo, ~113k ★. v3.0.0-alpha.7 en curso, así que **habrá migración 2→3** [T1]. | ✅ 0.38.0 (01-12-2026), cadencia de 1–2 meses, patrocinado por Rerun. Pre-1.0. | ❌ Última versión 0.14.0 (07-12-2025). Commits recientes, pero el hito 0.15 sigue abierto. "Experimental" en el README [I1]. | ✅ 1.19.1 (24-11-2026). Estable 1.x con compatibilidad de API y empresa detrás (SixtyFPS). | ⚠️ 0.3.0 (09-12-2026) tras un año en 0.2.x. Repo propio `zed-industries/gpui`. "Pre-1.0… cambios de API" y sin MSRV [G1]. Lo respaldan Zed y Delta en producción. |
| **i18n** | ✅ Todo el ecosistema JS (i18next, FormatJS). neo ya trae `l10n` con en/zh. | ⚠️ Nada integrado; `fluent`/`rust-i18n` a mano. | ⚠️ Nada integrado. | ✅ `@tr()`, extractor `.pot`, gettext o traducciones embebidas con cambio en caliente [S1]. | ⚠️ Nada en gpui core; crates de Rust (`rust-i18n`, `fluent`). GPUI Kit tiene docs traducidas, no un sistema de i18n propio. |
| **Accesibilidad** | ✅ Accesibilidad del navegador (ARIA) vía WebView2/WKWebView. | ✅ AccessKit [E1]. | ❌ El PR de AccessKit (#3281) se cerró sin fusionar en marzo de 2026. En diciembre de 2026 solo se documenta el foco de teclado (#3577) [I2]. | ✅ AccessKit con roles, acciones y mejoras continuas en macOS [S2]. | ✅ AccessKit (ejemplo `a11y.rs`, guía de accesibilidad en gpui.rs) [G1][G2]. |
| **Empaquetado y firma** | ✅ Bundler integrado: `.app`/`.dmg`, MSI (WiX)/NSIS. Firma Windows con certificado, Azure Key Vault o Azure Artifact Signing (`signCommand`); notarización en macOS. Actualizador integrado [T1][T3]. | ⚠️ Externo: `cargo-packager` (DMG, NSIS…) o `cargo-dist`. Firma por tu cuenta. | ⚠️ Igual que egui. | ⚠️ Igual que egui (sin bundler propio). | ⚠️ Igual que egui. |
| **Tamaño del binario** (orden de magnitud, sin medir) | ✅ Pequeño: usa el WebView del sistema. WebView2 viene con Windows 10/11 y WKWebView con macOS. | ✅ Pequeño–medio (wgpu o glow). | ⚠️ Medio (wgpu). | ✅ Pequeño (renderers femtovg/skia/software a elegir). | ⚠️ Medio (renderer propio Metal/DX11 + GPUI Kit). |
| **Licencia vs MIT de Ramal** | ✅ Apache-2.0/MIT | ✅ MIT/Apache-2.0 | ✅ MIT | ✅ GPLv3 o Royalty-free 2.0 (obliga a atribuir Slint) [S4] | ✅ Apache-2.0 |
| **Encaje con el núcleo Rust** | ⚠️ Dos mundos (Rust + TS/Preact) y un protocolo IPC que definir. | ✅ Todo Rust. | ✅ Todo Rust. | ✅ Rust + DSL `.slint`. | ✅ Todo Rust; modelo de entidades/vistas. |

## Análisis por candidato

### Tauri 2

- **A favor:** la ruta más corta para *parecerse* a neo (CSS, iconos, componentes y diálogos). Tiene la mejor historia de distribución (bundler, firma, notarización y auto-update ya resueltos, y el mapa pide instaladores firmados y luego auto-update). La i18n y la accesibilidad salen casi gratis.
- **En contra:** la UI de neo no está pensada para 100k filas. `CommitGraph.tsx` genera el SVG completo y `CommitTable.tsx` pinta todas las filas, y el diseño confía en `loadMoreCommits` [N1]. Habría que reescribir el grafo con canvas y virtualización, y **paginar por IPC**, usando `Channel` y no eventos JSON [T2]. Además, Tauri 3 está en alpha, lo que obliga a planificar una migración. Por último, son dos lenguajes y dos toolchains (pnpm + cargo).
- **Riesgo clave:** el tiempo de apertura de repo por debajo de 1 s y el scroll fluido dependen de cuánto dato cruza el IPC por frame y de lo que tarde WebView2 en arrancar en frío.

### gpui (+ GPUI Kit)

- **A favor:** está diseñado justo para listas enormes con GPU a 120 fps (Zed). Tiene `uniform_list` y tablas virtualizadas de GPUI Kit, con "cientos de miles de filas", y menús de sistema, AccessKit y temas. Todo es Rust, así que el núcleo git y el layout del grafo comparten tipos sin IPC. Desde 2026 está separado de Zed en su propio repo y se publica en crates.io (0.3.0), lo que mejora su uso fuera de Zed.
- **En contra:** pre-1.0 con roturas de API y sin MSRV. GPUI Kit es de un tercero (Longbridge) y saca versiones semanales. No tiene bundler: hay que montar empaquetado y firma con `cargo-packager` o `cargo-dist` más scripts. Tampoco trae i18n integrada.
- **Riesgo clave:** cada actualización de API (gpui y GPUI Kit) cuesta trabajo; hay que fijar versiones y aceptar actualizaciones periódicas.

### Slint 1.19

- **A favor:** API estable 1.x. Es el que mejor resuelve i18n (gettext, cambio en caliente) y menús nativos. Tiene `ListView` virtualizado, AccessKit y es ligero.
- **En contra:** obliga a usar el DSL `.slint` y a atribuir Slint (Royalty-free) o a aceptar GPLv3 para el binario. El grafo personalizado (curvas y colores por rama en 100k filas) es menos natural que en gpui o Canvas. Por esto queda tercero y como respaldo si gpui falla en estabilidad.

### egui 0.38

- Muy productivo y bien mantenido, con AccessKit, pero no da aspecto nativo ni i18n, y el modo inmediato rehace el layout en cada frame. Encaja mejor en herramientas internas que en un cliente git pulido.

### Iced 0.14

- Elegante (arquitectura Elm), pero lleva un año sin publicar versión, se describe como experimental y no tiene accesibilidad de lectores de pantalla integrada. Descartado.

## Finalistas para prototipar

1. **gpui + GPUI Kit** (favorito): ventana con menú nativo, tabla virtualizada de 100k commits sintéticos y grafo pintado por fila, cambio de tema claro/oscuro y AccessKit activado. Hay que medir el tiempo hasta el primer frame, los fps de scroll, la memoria y el tamaño del binario en Windows y macOS.
2. **Tauri 2 + Preact (portando el layout de neo)**: el mismo caso, con una lista virtual y el grafo en `<canvas>` por ventana visible, y datos paginados por `Channel`. Hay que medir lo mismo, además de la latencia del IPC y el arranque en frío de WebView2.

Criterio de decisión sugerido: si los dos cumplen los presupuestos (apertura < 1 s, scroll sin tirones con 100k filas), gana el que tenga menos riesgo de mantenimiento. Tauri gana si se prioriza la distribución y la reutilización, y gpui si se prioriza el rendimiento y tener todo en Rust.

## Preguntas abiertas para el mapa

- **Protocolo núcleo ↔ UI:** si gana Tauri, hay que definir la paginación de commits y el layout del grafo (¿en Rust o en TS?) sobre `Channel`.
- **Empaquetado sin Tauri:** si gana gpui, hay que elegir entre `cargo-packager` y `cargo-dist` y montar la firma (Azure Artifact Signing en Windows, notarización en macOS). También afecta al futuro auto-update.
- **Política de versiones:** cómo fijar y actualizar gpui y GPUI Kit (pre-1.0), o cómo afrontar la migración de Tauri 2 a 3.
- **Mecanismo de i18n:** depende del stack (i18next o `rust-i18n`/`fluent`); ya figura como "Not yet specified" en el mapa.

## Fuentes

- [T1] Tauri, README y releases: https://github.com/tauri-apps/tauri (tauri-v2.13.1, 12-12-2026; tauri-v3.0.0-alpha.7, 13-12-2026).
- [T2] Tauri, "Calling the Frontend from Rust" (Channels y eventos): https://v2.tauri.app/develop/calling-frontend/
- [T3] Tauri, firma en Windows: https://v2.tauri.app/distribute/sign/windows/ ; tamaño: https://v2.tauri.app/concept/size/
- [E1] egui, README y release 0.38.0: https://github.com/emilk/egui (01-12-2026).
- [I1] Iced, README, releases y milestones: https://github.com/iced-rs/iced (0.14.0, 07-12-2025; hito 0.15 abierto).
- [I2] Iced, PR #3281 (accesibilidad, cerrado sin fusionar el 14-03-2026) y PR #3577 (documentación de accesibilidad actual).
- [S1] Slint, traducciones: https://docs.slint.dev/latest/docs/slint/guide/development/translations/
- [S2] Slint, CHANGELOG (menús nativos con muda, atajos, AccessKit): https://github.com/slint-ui/slint/blob/master/CHANGELOG.md ; release v1.19.1 (24-11-2026).
- [S3] Slint, `ListView`: https://docs.slint.dev/latest/docs/slint/reference/std-widgets/views/listview/
- [S4] Slint, LICENSE.md: https://github.com/slint-ui/slint/blob/master/LICENSE.md
- [G1] gpui, README: https://github.com/zed-industries/gpui ; crates.io `gpui` 0.3.0 (09-12-2026).
- [G2] gpui, ejemplos oficiales (`uniform_list.rs`, `set_menus.rs`, `a11y.rs`, `data_table.rs`): https://github.com/zed-industries/gpui/tree/main/crates/gpui/examples
- [G3] GPUI Kit (Longbridge), README: https://github.com/longbridge/gpui-component (v0.13.0, 07-12-2026).
- [N1] neo-git-graph, `package.json` (Preact 10, MIT, `initialLoadCommits`/`loadMoreCommits`) y `src/webview/components/commit/CommitGraph.tsx`, `CommitTable.tsx`: https://github.com/asispts/neo-git-graph
- Empaquetado fuera de Tauri: https://github.com/crabnebula-dev/cargo-packager , https://github.com/axodotdev/cargo-dist

Nota: las cifras de tamaño de binario son órdenes de magnitud sin medir; se deben medir en los prototipos.
