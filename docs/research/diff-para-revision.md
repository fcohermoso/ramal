# El componente `Diff` de GPUI Kit para la revisión de código

Ticket: #126 (Fase 3, [PRD 03](../prd/03-revision-de-codigo.md), [ADR 0003](../adr/0003-visor-de-diff-con-el-componente-de-gpui-kit.md)). Fecha de corte: 20 de diciembre de 2026.
Fuentes: código de `gpui-component` 1.0.0 descargado por cargo (`~/.cargo/registry/src/index.crates.io-*/gpui-component-1.0.0/src/diff/`), su documentación en docs.rs, la API de crates.io, la comparación `v1.0.0...main` de [longbridge/gpui-kit](https://github.com/longbridge/gpui-kit) y el uso actual en Ramal. Las rutas `diff/…` de abajo son relativas a `gpui-component-1.0.0/src`. En Ramal el módulo se importa como `gpui_kit::component::diff`.

## Pregunta

¿Qué ofrece el componente `Diff` de GPUI Kit 1.0.0 (la versión fijada en `crates/ramal-ui/Cargo.toml`) para montar la revisión de código de la Fase 3 sobre la vista de diff? En concreto:

- huecos en la cabecera de cada fichero (botones, casilla "Revisado") y sus eventos;
- plegar o desplegar un fichero desde fuera, y enterarse cuando lo pliega el usuario;
- saber qué fichero está a la vista al hacer scroll, y hacer scroll a un fichero;
- anotaciones por fichero y por línea;
- si la lista de ficheros es del Kit o de Ramal, y si admite negrita e iconos;
- si hay una 1.x más nueva y qué cambiaría.

## Resumen

- **Cabecera: hay cuatro huecos y sirven tal cual.** `render_header_prefix`, `render_header_title_suffix`, `render_header_suffix` y `render_header` (este sustituye el contenido y conserva el botón de plegar). Cada hueco recibe el `&DiffFile` y devuelve cualquier elemento. Los eventos son los del propio elemento: un `Checkbox` o un `Button` del Kit con su `on_click`. El `Diff` no emite eventos de la cabecera. Ramal ya usa `render_header_suffix` para el botón del difftool.
- **Plegar desde fuera: existe.** `DiffState::set_file_collapsed`, `set_files_collapsed`, `set_all_files_collapsed` e `is_file_collapsed`. Estas llamadas **no emiten evento**. Cuando pliega el usuario, `DiffState` emite `DiffEvent::FileCollapsed(path)` o `FileExpanded(path)`. Ramal todavía **no se suscribe** a `DiffEvent`.
- **Scroll a un fichero: existe.** `scroll_to_file(path)` (ya lo usa la lista de Ramal), `scroll_to_line(pos)` (despliega el fichero si hace falta) y `next_change` / `previous_change`.
- **Fichero a la vista: existe a medias.** `top_visible_line(side)` da la primera línea visible y, con ella, el fichero. `DiffEvent::Scrolled` avisa del scroll con rueda; los demás scrolls avisan con `cx.notify`. Ramal ya tiene `DiffView::top_file`. **Huecos:** los ficheros sin líneas (binarios, solo renombrados) y los plegados nunca son "la primera línea". Los últimos ficheros cortos tampoco llegan arriba si la lista ya no baja más. No hay una API de "ficheros visibles". Para "marcar al ver" hay que completarlo en Ramal (ver punto 3).
- **Anotaciones: existen, por fichero y por línea.** Lo que daba por hecho el ADR 0003 es cierto: `DiffAnnotation::file(id, path)` y `DiffAnnotation::line(id, pos)`, con `Diff::annotations(...)` y `render_annotation(...)`. Además hay `on_add_annotation` (botón "+" al pasar por una línea o al final de una selección), marcadores de margen (`gutter_markers`), fondos de línea (`decorations`) y resaltes de texto (`span_highlights`).
- **La lista de ficheros es de Ramal, no del Kit.** Es un `v_flex` propio en `diff_view.rs:388-437`. Negrita, iconos o un punto de "último visto" se añaden sin tocar el Kit. No está virtualizada.
- **No hay versión nueva.** La 1.0.0 sigue siendo `max_version` en crates.io (publicada el 14-12-2026). `main` lleva 112 commits sin publicar. Solo uno toca el `Diff` (#4820, que usa la fuente del llamador en las filas), y no afecta a la revisión.
- **Nada de lo que pide la Fase 3 obliga a parchear el Kit.** Lo único que falta es saber con exactitud qué ficheros están en pantalla, y se puede montar con piezas de gpui o con una regla más sencilla.

## Hallazgos por punto

### 1. Huecos en la cabecera y sus eventos

**Hechos**

- `Diff` tiene cuatro huecos por fichero (`diff/mod.rs:437-472`):
  - `render_header_prefix`: delante de la ruta;
  - `render_header_title_suffix`: justo detrás de la ruta, para algo compacto;
  - `render_header_suffix`: al final, detrás de las estadísticas `+N −M` y del estado (añadido, borrado…);
  - `render_header`: sustituye todo el contenido y **conserva** el marco, el separador y el botón de plegar.
- Hay alias antiguos sin `render_` (`header`, `header_prefix`, …, `mod.rs:496-529`).
- La cabecera por defecto la pinta `file_header_bar` (`mod.rs:1503-1625`). El nombre va en `font_medium` (`mod.rs:1549`). El botón de plegar es un `Button::new("collapse-file")` con su `on_click` (`mod.rs:1603-1622`). No hay clic en toda la fila.
- Los huecos son `Fn(&DiffFile, &mut Window, &mut App) -> impl IntoElement`. No reciben el `Context` de Ramal, así que el estado de la revisión entra por captura, como ya hace Ramal con `tool` y `untracked` (`diff_view.rs:440-489`). Una acción vuelve a la vista con un `WeakEntity<DiffView>` capturado, como el botón "Open large diff" (`diff_view.rs:466-470`).
- **La cabecera se pinta dos veces** cuando su fichero está a la vista y la fila ya ha subido: en la fila y en la **copia fija** de arriba (`sticky_header`, por defecto activo, `mod.rs:316, 1458-1498`). La copia va dentro de `div().id(("diff-pinned-header", file))`, así que los ids de los controles no chocan. La copia **no** lleva las anotaciones de fichero (`mod.rs:1500-1502`).
- La copia fija se pinta dentro de `state.update(...)`. El propio Kit avisa de que leer la entidad `DiffState` desde la cabecera hace que gpui entre en pánico (`mod.rs:1413-1415`, comentario de `HeaderPlacement`). Un hueco **no debe leer `DiffState`**. Lo que necesite, como el conjunto de revisados, se captura antes.
- `Checkbox` del Kit: `new(id)`, `checked`, `label`, `tooltip`, `on_click(Fn(&bool, …))` (`checkbox.rs:46-131`).
- El `Diff` no emite eventos por los huecos. Cada control lleva su propio manejador.

**Recomendación**

- Casilla "Revisado" con `render_header_suffix` (o `title_suffix`, para que quede junto a la ruta), usando `Checkbox::new(format!("reviewed:{path}"))`. El `on_click` actualiza la `DiffView` con el `WeakEntity`. Se le pasa un `Arc<HashSet<String>>` de revisados capturado en cada render.
- Si los pendientes deben ir en negrita también en la cabecera, se usa `render_header` y se pinta la ruta con el peso que toque. Así se pierden las estadísticas y el estado por defecto, y hay que repintarlos (son `DiffFile::additions`, `deletions` y `status`).
- **Existe tal cual.**

### 2. Plegar y desplegar

**Hechos**

- Desde fuera: `set_file_collapsed(path, bool)`, `set_files_collapsed(paths, bool)` (una sola reconstrucción para muchos ficheros), `set_all_files_collapsed(bool)` e `is_file_collapsed(path)` (`diff/state.rs:607, 778-827`). El Kit documenta que estas llamadas no emiten evento. El test `review_tests.rs:46` lo comprueba: *"Programmatic changes stay silent; the header toggle reports"*.
- Cuando el usuario pulsa el botón de la cabecera, `toggle_file_collapsed` llama a `set_file_collapsed` y emite `DiffEvent::FileCollapsed(path)` o `DiffEvent::FileExpanded(path)` (`state.rs:1122-1134`).
- El plegado se guarda por ruta y sobrevive a `set_files` con un parche nuevo (`review_tests.rs:57-60`).
- `scroll_to_line` despliega el fichero sin emitir evento (`state.rs:952-963`).
- `DiffEvent` es `#[non_exhaustive]` (`state.rs:79-102`). Un `match` necesita un brazo `_`.
- Ramal pliega al cargar los ficheros grandes (`diff_view.rs:208-221`, con `starts_collapsed`), pero no se suscribe a `DiffEvent` (`repo_view.rs:659-672` solo escucha `DiffViewEvent`).

**Recomendación**

- `cx.subscribe(&state, …)` en `DiffView::new`. Con `FileCollapsed`, si la revisión lo quiere, se marca el fichero como revisado ("plegar = visto", como en GitHub). Esto es una decisión de producto, no una limitación.
- **Existe tal cual.**

### 3. Fichero a la vista y scroll a un fichero

**Hechos**

- `scroll_to_file(path)` lleva la cabecera del fichero arriba del todo y no lo despliega (`state.rs:1063-1076`). `scroll_to_line(pos)` despliega el fichero y deja la línea bajo la cabecera fija (`state.rs:952-963`). También están `next_change` y `previous_change`, que cruzan ficheros (`state.rs:1079-1086`).
- `top_visible_line(side) -> Option<DiffLinePosition>` (`state.rs:985-1043`) da la primera fila visible **que tiene línea** en ese lado. `DiffLinePosition::path()` da el fichero. Se saltan las cabeceras, los títulos de hunk y los pliegues.
- Para seguir el scroll: el scroll con rueda no pasa por el estado, y el Kit emite `DiffEvent::Scrolled` (`mod.rs:776-797`, `state.rs:95-101`). El resto (barra, teclado, `scroll_to_*`) hace `cx.notify`, así que basta con `cx.observe(&state, …)`.
- Ramal ya tiene `DiffView::top_file` (`diff_view.rs:295-301`), que prueba el lado nuevo y luego el viejo.
- **Límites** de `top_visible_line` para "marcar al ver":
  - un fichero **sin líneas** (binario, solo cambio de modo, renombrado sin cambios) o **plegado** nunca aparece, porque no tiene filas de código;
  - los **últimos ficheros**, si son más cortos que la ventana, nunca llegan a la primera fila: la lista no baja más allá del final;
  - solo informa de **un** fichero, aunque en pantalla haya varios cortos.
- No hay API pública de "ficheros visibles". Lo que la tendría es privado: `pinned_file` (`mod.rs:1436`), `header_rows` y `list()` (`pub(crate)`, `state.rs:615-619`).
- La lista interna se crea con `overdraw` 0 (`state.rs:366`) y cada fila va envuelta en `div().id(("diff-file", file))` (`mod.rs:784-789`). En la práctica, el Kit solo pinta lo que está a la vista.

**Recomendación**

- Scroll a un fichero: `scroll_to_file`, como hoy. **Existe.**
- Fichero a la vista: hay dos caminos sin parchear el Kit.
  - (a) **Sencillo.** El fichero actual es `top_file()`, recalculado con `Scrolled` y `observe`. Se marca como visto **al abrirlo desde la lista**, al hacer scroll por él o con el botón, y los ficheros sin líneas se marcan al hacer clic o con la casilla. Cubre el PRD ("se marcan al ver su diff o con Mark as Reviewed").
  - (b) **Exacto.** Se pone un `gpui::canvas` invisible en `render_header_prefix` que, en el *prepaint*, anota en un `Rc<RefCell<…>>` compartido los límites de cada cabecera pintada. Con `Scrolled` y `observe`, Ramal cruza esos límites con el área visible. En el callback no se puede llamar a `cx.notify` ni actualizar `DiffState`. Esta opción hay que probarla: la cabecera fija también se pinta, y no está garantizado que gpui no pinte filas fuera de la vista.
- Recomiendo **(a)** para el primer corte y dejar (b) para cuando haga falta. Ninguna necesita tocar el Kit.

### 4. Anotaciones por fichero y por línea

**Hechos**

- `DiffAnnotation::file(id, path)` va bajo la cabecera del fichero. `DiffAnnotation::line(id, DiffLinePosition)` va bajo una línea, por ruta, lado y número de línea, sin depender del plegado (`mod.rs:154-193`).
- Se pasan con `Diff::annotations(iter)` y se pintan con `render_annotation(Fn(&DiffAnnotation, …))` (`mod.rs:367-396`). La altura puede cambiar, porque las filas se vuelven a medir (`mod.rs:363-366`). El Kit les pone un marco y un fondo `muted` (`mod.rs:2372-2399`).
- Las anotaciones de fichero no salen en la cabecera fija (`mod.rs:1627-1640`).
- Otras piezas para la revisión:
  - `on_add_annotation(Fn(&DiffLineRange, …))`, que muestra un botón "+" junto a la línea bajo el puntero y al final de la selección (`mod.rs:531-540`);
  - `DiffEvent::SelectionStarted`, `SelectionChanged` y `SelectionEnded` para rangos (`state.rs:83-88`);
  - `on_line_click` y `on_line_hover` (`mod.rs:541-559`);
  - `gutter_markers` con `render_gutter_marker`, para un marcador por línea en el margen (`mod.rs:413-434`, `decoration.rs:126-155`);
  - `decorations` (fondo de líneas) y `span_highlights` (resalte de caracteres) (`mod.rs:396-411`, `decoration.rs:8-40`).
- El ADR 0003 dice: *"el componente ya admite anotaciones por línea y por fichero"*. **Es correcto.**

**Recomendación**

- El PRD 03 no pide comentarios todavía. Si se piden, el camino es `on_add_annotation` → editor propio → `DiffAnnotation::line`, y se guarda en `state.json` por ruta, lado y número de línea.
- Para la revisión basta la casilla de la cabecera. Una anotación de fichero puede servir de aviso ("Revisado el …"), pero no hace falta.
- **Existe tal cual.**

### 5. Lista de ficheros: negrita e iconos

**Hechos**

- La lista de la izquierda es **de Ramal**: `DiffView::render_file_list` (`diff_view.rs:388-437`). Es un `v_flex` con `overflow_y_scroll`, con una fila `h_flex` por fichero, letra de estado de color, nombre, `on_click` → `scroll_to_file` y menú contextual.
- No está virtualizada: pinta todos los ficheros. Con miles de ficheros (el commit de CPython del ADR 0003) puede pesar.

**Recomendación**

- Negrita para los pendientes: `.font_weight(FontWeight::BOLD)` en el nombre, según el conjunto de revisados.
- Iconos: `gpui_kit::component::{Icon, IconName}`. Punto de "último fichero visto": un `div` de color en la fila.
- Si hay commits con miles de ficheros, conviene pasar la lista a `uniform_list` de gpui (todas las filas miden lo mismo), pero eso es independiente de la revisión.
- **Se monta en Ramal; no depende del Kit.**

### 6. Versión fijada frente a la última

**Hechos**

- crates.io (consultado el 20-12-2026): `gpui-kit` y `gpui-component` tienen `max_version` = **1.0.0**, publicada el 14-12-2026. No hay 1.0.1 ni 1.1.
- docs.rs de `gpui-component` 1.0.0 coincide con el código del registro. En `DiffState` aparecen `set_files_collapsed`, `set_all_files_collapsed`, `top_visible_line`, `scroll_to_file`, `next_change`, etc.
- `main` lleva 112 commits por delante de `v1.0.0`. Solo uno es del `Diff`: **#4820**, *"diff: Use the caller's font_family and text_size for rows"* (fusionado el 16-12-2026). Hace que `.font_family()` y `.text_size()` sobre `Diff` cambien la fuente de las filas, y no añade API.
- No hay PR abiertos con "diff" en el título.

**Recomendación**

- No hay que subir de versión para la Fase 3. Si sale una 1.1 durante la fase, se puede subir por la política de la 1.x (compila sin cambios), pero no aporta nada a la revisión.

## Qué existe, qué se monta y qué no se puede

| Necesidad | Estado | Cómo |
| --- | --- | --- |
| Casilla "Revisado" y botones en la cabecera | Existe | `render_header_suffix` / `title_suffix` + `Checkbox` con `on_click` |
| Ruta en negrita en la cabecera | Existe | `render_header`, repintando estadísticas y estado |
| Plegar o desplegar desde fuera | Existe | `set_file_collapsed`, `set_files_collapsed`, `set_all_files_collapsed` |
| Saber que el usuario plegó | Existe | `DiffEvent::FileCollapsed` / `FileExpanded` (falta suscribirse) |
| Scroll a un fichero | Existe | `scroll_to_file`, `scroll_to_line`, `next_change` |
| Fichero a la vista (uno, con líneas) | Existe | `top_visible_line` + `DiffEvent::Scrolled` + `observe` |
| Todos los ficheros en pantalla, binarios y plegados incluidos | Se monta | `canvas` en un hueco de cabecera + estado compartido (probar) |
| Anotaciones por fichero y por línea | Existe | `DiffAnnotation::{file, line}` + `render_annotation`, `on_add_annotation` |
| Lista con negrita, iconos y "último visto" | Se monta (Ramal) | `render_file_list` propio |
| Algo que obligue a parchear el Kit | — | Nada de lo que pide el PRD 03 |

## Fuentes

- Código de `gpui-component` 1.0.0 (`src/diff/mod.rs`, `state.rs`, `decoration.rs`, `document.rs`, `review_tests.rs`, `header_tests.rs`; `src/checkbox.rs`), descargado por cargo en el registro local.
- docs.rs: [gpui_component::diff::DiffState 1.0.0](https://docs.rs/gpui-component/1.0.0/gpui_component/diff/struct.DiffState.html).
- crates.io API `crates/gpui-kit` y `crates/gpui-component/versions` (consultadas el 20-12-2026).
- [Comparación v1.0.0...main](https://github.com/longbridge/gpui-kit/compare/v1.0.0...main) y PR [#4820](https://github.com/longbridge/gpui-kit/pull/4820) de longbridge/gpui-kit.
- Ramal: `crates/ramal-ui/Cargo.toml`, `src/diff_view.rs`, `src/repo_view.rs`, `docs/prd/03-revision-de-codigo.md`, `docs/adr/0003-visor-de-diff-con-el-componente-de-gpui-kit.md` y `docs/research/componentes-gpui-kit.md`.
