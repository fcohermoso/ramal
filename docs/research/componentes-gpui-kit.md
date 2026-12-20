# Componentes de GPUI Kit para buscador, paleta y mensajes

Ticket: #83 (mapa #80). Fecha de corte: 18 de diciembre de 2026.
Fuentes: código de `gpui-kit`, `gpui-component`, `gpui-base` 1.0.0 y `gpui` 0.3.0 descargado por cargo (`~/.cargo/registry/src/index.crates.io-*/`), la API de crates.io, las notas de la release v1.0.0 y la comparación `v1.0.0...main` del repo [longbridge/gpui-kit](https://github.com/longbridge/gpui-kit). Las rutas `component/…`, `base/…` y `gpui/…` de abajo son relativas a `gpui-component-1.0.0/src`, `gpui-base-1.0.0/src` y `gpui-0.3.0/src`.

## Pregunta

¿Qué ofrece la última versión de GPUI Kit para la Fase 2? Paleta de comandos o combobox filtrable con atajos, barra de búsqueda dentro de una vista, Markdown en línea con enlaces y emoji, tooltips sobre elementos pintados a mano, listas y árboles virtualizados, un registro de acciones y keymap que una paleta pueda enumerar, arrastrar para reordenar filas, y qué cambia respecto a la versión fijada.

## Resumen

- **No hay que actualizar nada para la Fase 2.** Ramal ya fija `gpui-kit = "=1.0.0"` (`crates/ramal-ui/Cargo.toml`), y es la **última versión publicada** (crates.io, 14-12-2026). El corte 0 del plan se reduce a comprobar si ha salido una 1.x nueva. `main` lleva 74 commits sin publicar, todos compatibles (sección "Versión fijada frente a la última").
- **Paleta de comandos: existe.** `component::command::{Command, CommandState, CommandGroup, CommandItem}` ofrece búsqueda, grupos, navegación con teclado, lista virtualizada y el **atajo de la acción pintado en cada fila** (`CommandItem::action`). El filtro es una subcadena sin distinguir mayúsculas. Para un filtro difuso se usa `filterable(false)` más `on_query`.
- **Combobox filtrable: existe.** `Combobox` y `Select` (el que ya usa `filters.rs`) se apoyan en `SearchableListDelegate`.
- **Barra de búsqueda: no hay un componente "buscar en esta vista".** Se monta con `Input` (`prefix` con icono, `cleanable`, `InputEvent::PressEnter`) y la búsqueda la hace Ramal. El panel de búsqueda de `Input` es interno y solo sirve para buscar en un editor de texto.
- **Markdown con enlaces: existe.** `TextView::markdown` usa GFM (enlaces automáticos), `on_link_click`, `link_hook`, `link_tooltip`, `max_lines` y `MarkdownPlugin` para nodos en línea propios. El **emoji en color se pinta** (DirectWrite en Windows). En cambio, **los shortcodes `:tada:` no se traducen**: hace falta un preprocesado o un plugin, con poco código y un crate de tabla de emoji.
- **Tooltips sobre lo pintado a mano: hay piezas, no una API directa.** `.tooltip()` necesita un elemento con id y hitbox. Para los vértices del grafo valen dos caminos: (a) superponer un `div` con id invisible sobre cada vértice visible, o (b) poseer un `gpui_kit::base::TooltipOverlay` y llamar a `request_show(TooltipRequest::new(bounds, …))` con los límites del vértice, que es API pública. El overlay del `Root` es `pub(crate)`.
- **Listas y árboles virtualizados: existen.** `List` + `ListDelegate` (sobre `v_virtual_list`, con secciones), `Tree` + `TreeState` (sobre `uniform_list`, de altura uniforme) y `VirtualList`. **Las carpetas compactadas no existen**: o se aplanan en `TreeItem` con la etiqueta `a/b/c` (Ramal ya calcula las filas en `file_tree.rs`), o se pinta la lista con `uniform_list`.
- **Registro de acciones y keymap enumerable: lo da gpui, no el Kit.** `window.available_actions(cx)`, `window.bindings_for_action(&a)`, `cx.key_bindings().borrow().bindings()`, `cx.all_action_names()` y `cx.action_documentation()`. Con eso se llena una `Command` y `Kbd` formatea las teclas.
- **Arrastrar para reordenar filas: no hay componente.** Hay que montarlo con `on_drag`, `drag_over`, `on_drag_move` y `on_drop` de gpui, que `ListItem` también expone. Se estima en unas 100–200 líneas para la lista del rebase. Como patrón sirven el reordenado de columnas de `Table`, las pestañas de `dock` y, en `main` sin publicar, `TabBar::on_reorder`.
- **El ADR 0002 se ha quedado viejo en un detalle:** desde la 1.0.0 el motor por defecto **es el `gpui` 0.3.0 oficial de crates.io**, no las instantáneas `gpui-pre`. La feature conserva el nombre `gpui-pre`.

## Hallazgos por necesidad

### 1. Paleta de comandos y combobox filtrable con atajos

**Hechos**

- `component/command/mod.rs` define *"A command palette: a search field over a filtered list of commands, with groups, Action keybinding hints and keyboard navigation"*. Exporta `Command` (el builder `RenderOnce`), `CommandState` (la entidad con consulta, foco, selección y scroll), `CommandGroup`, `CommandItem` y `CommandEntry`.
- Esta es la API de `Command`, en `component/command/command.rs:79-260`: `new(&state)`, `item`, `items`, `group`, `separator`, `searchable`, `filterable`, `highlight_matches`, `on_query`, `on_select`, `on_confirm`, `on_cancel`, `placeholder`, `aria_label`, `empty`, `max_h`, `header`, `footer` y tamaños. La documentación sugiere el tamaño `large` cuando la paleta se abre sola en un `Dialog`.
- Esta es la API de `CommandItem`, en `component/command/item.rs:37-100`: `label`, `icon`, `action(Box<dyn Action>)`, `checked`, `keywords` y `child` (fila a medida). Sobre `action`, *"The Action's active keybinding is also shown by the default row"* (`item.rs:60-67`), y la acción se despacha al hacer clic o al confirmar.
- El filtro es `contains_ignore_case` sobre la etiqueta y las `keywords` (`item.rs:125-190`). No es difuso. Con `filterable(false)` el filtrado lo hace la app en `on_query` (`command.rs:131-160`).
- `CommandState` ofrece `query`, `set_query`, `selected_index`, `set_selected_index`, `matched_count`, `focus` y `set_loading` (`state.rs:192-380`). Las filas se virtualizan y se miden de forma perezosa a partir de alturas plantilla (`state.rs:77-140`; release 1.0.0, #4727).
- Atajos internos de la paleta, solo en el contexto `"Command"`: `escape`, `enter`, `up` y `down` (`state.rs:31, 68-73`).
- Para abrirla como diálogo están `WindowExt::open_dialog` y `open_sheet` (`component/window_ext.rs:75, 20`).
- `Combobox` y `ComboboxState<D: SearchableListDelegate>` (`component/combobox.rs:115-420, 785-905`) admiten selección única o `multiple`, `searchable`, `set_query`, `set_items`, `highlight_matches`, `cleanable`, `render_trigger` y `footer`. `Select` es la variante con disparador de botón, y `SelectDelegate`/`SelectItem` son alias de compatibilidad de `SearchableListDelegate`/`SearchableListItem` (`component/select.rs:28-40`). La coincidencia por defecto también es por subcadena (`searchable_list/delegate.rs:54`), pero `perform_search` se puede reescribir.

**Ejemplo**, adaptado de la documentación de `command.rs:53-62`:

```rust
let state = cx.new(|cx| CommandState::new(window, cx));
Command::new(&state)
    .group(CommandGroup::new().label("Repositorio")
        .item(CommandItem::new().label(t!("refresh")).action(Box::new(Refresh))))
    .placeholder("Escribe un comando…")
```

### 2. Barra de búsqueda dentro de una vista

**Hechos**

- No existe un componente de barra de búsqueda para una vista de lista o de grafo. `SearchPanel` (`component/input/search.rs:70`) es `pub(super)` y solo busca dentro del texto de un `Input` o editor.
- `InputState::searchable(bool)` viene apagado por defecto. Cuando está apagado, *"lets Ctrl-F / Cmd-F bubble up to its ancestors, so an application can put its own search UI on top"* (`base/input/base/state.rs:15985-15995`). Así, Ctrl+F llega a la vista de Ramal aunque el foco esté en un input normal.
- Piezas para montarla: `Input` con `prefix`, `suffix` y `cleanable` (`component/input/input.rs:423-464`), y `InputEvent::{Change, PressEnter{secondary, shift}, Focus, Blur}` (`base/input/base/state.rs:147`). Ramal ya las usa en `preferences.rs` y `actions.rs`.
- En `main` sin publicar, `Settings` añade un botón para limpiar su caja de búsqueda (#4829). Para Ramal no cambia nada.

### 3. Markdown en línea, enlaces clicables y emoji

**Hechos**

- `TextView::markdown(id, text)` (`base/text/text_view.rs:361`), reexportado en `component::text`. Parsea con `markdown-rs` usando `ParseOptions::gfm()` (`base/text/markdown_ext.rs:473`), así que las URL sueltas se convierten en enlaces.
- `on_link_click(|url, ev, window, cx|)`: sin manejador, el enlace se abre con `App::open_url` (`text_view.rs:596-610`). `link_hook` reescribe o desactiva cada enlace antes de pintarlo (`text_view.rs:612-640`). `link_tooltip` pone un tooltip por enlace (`text_view.rs:641`). Además están `selectable`, `max_lines(n)` (`text_view.rs:471, 531`) y `markdown_raw_html(false)` (`text_view.rs:706`), que conviene usar porque los mensajes de commit no son de fiar.
- Nodos propios: el trait `MarkdownPlugin` (`markdown_ext.rs:48-80`) es *en línea por defecto*. Con `parse(&mdast::Node, …) -> Option<MarkdownNode>` y `render_inline` sirve para convertir `#123` o un hash corto en un enlace o en un elemento propio. Se registra con `MarkdownExtensions::plugin` y `TextView::markdown_extensions`.
- Emoji: el texto de gpui marca los glifos `is_emoji`, y DirectWrite los rasteriza con sus capas de color (`gpui_platform_windows-0.3.0/src/direct_write.rs:860, 919, 1511`). **No hay conversión de shortcodes** (`:tada:` → 🎉) ni en el Kit ni en gpui: buscar `shortcode` o `emoji` en `gpui-base` solo da pruebas.
- Ramal usa ya `gpui_kit::base::SelectableText` y `component::link::Link` en `repo_view/detail.rs`.
- En `main` sin publicar está `TextView::on_link_hover` (#4827).

**Coste de lo que falta:** para los shortcodes, un preprocesado del mensaje (regex `:[a-z0-9_+-]+:` y un crate tipo `emojis`) antes de pasarlo a `TextView`. Son unas decenas de líneas. Un `MarkdownPlugin` valdría también, pero el preprocesado es más simple.

### 4. Tooltips sobre elementos pintados a mano (vértices del grafo)

**Hechos**

- En gpui, `.tooltip(...)` y `.hoverable_tooltip(...)` son métodos de `StatefulInteractiveElement` (`gpui/elements/div.rs:721-760, 1728-1760`). Necesitan un elemento con id y hitbox propio, de modo que un `canvas` que pinta muchos vértices no tiene uno por vértice.
- El Kit tiene `Tooltip::new(text)`, `Tooltip::element(builder)` y `.action(&dyn Action, context)` para pintar el atajo (`component/tooltip.rs:40-90`). Su gestión de "un tooltip por ventana" (`ManagedTooltipExt`) es `pub(crate)` (`tooltip.rs:324`), y `Root::tooltip_overlay` también (`component/root.rs:837`).
- Es público en `gpui_kit::base` (`base/lib.rs:239`): `TooltipOverlay` (entidad por ventana con `request_show` y `request_hide`) y `TooltipRequest::new(trigger_bounds: Bounds<Pixels>, build)`, con `with_placement`, `with_offset` y `with_show_delay` (`base/tooltip.rs:135-300`). Los límites del disparador son arbitrarios.

**Coste:** (a) un `div().id(("vtx", row)).absolute()…tooltip(...)` invisible por cada vértice **visible**, encima del canvas. Son unas decenas de elementos por frame, poco código y reutiliza el estilo del Kit. (b) Hacer *hit-testing* propio en `on_mouse_move` del canvas y mostrar el tooltip con un `TooltipOverlay` propio de la vista del grafo. Hay que pintarlo con `render_with` para que se parezca al del Kit (el renderizador del Kit, `tooltip_renderer`, es `pub(crate)`).

### 5. Listas y árboles virtualizados

**Hechos**

- `List<D: ListDelegate>` y `ListState<D>` (`component/list/list.rs:85, 881`) se pintan con `v_virtual_list` (`list.rs:705`), que admite alturas variables. `ListDelegate` (`component/list/delegate.rs`) tiene `perform_search`, secciones, `items_count`, `render_item`, cabeceras y pies, `confirm`, `cancel`, `has_more`, `load_more` (paginación) e `item_accessibility_label`.
- `VirtualList`, `v_virtual_list` y `h_virtual_list` se reexportan desde `gpui-base` (`component/virtual_list.rs`).
- `Tree`/`tree(&state, render_item)` (`component/tree.rs`) con `TreeState` y `TreeItem` en `gpui-base` (`base/tree.rs:43-310`). Admite `folder`, `expanded`, `disabled`, `children`, `reveal_item`, `scroll_to_item`, `selected_item`, menú contextual por fila y `TreeItem::folder` para cargar hijos de forma perezosa (release 1.0.0, #4734). Aplana el árbol en `TreeEntry { item, depth }` y lo pinta con `uniform_list`, es decir, con altura de fila fija (`TreeState::scroll_handle -> UniformListScrollHandle`).
- **No hay "carpetas compactadas"** (`a/b/c` en una sola fila). El Kit pinta los `TreeItem` que le da la app, así que basta con dar un `TreeItem` con la etiqueta `a/b/c` e id `a/b/c`. `file_tree.rs` ya calcula esas filas (`TreeRow::Folder`) y hoy Ramal las pinta sin `Tree`.
- En `main` sin publicar está la selección múltiple en `List`, `Tree` y `Table` (#4844), que añade `.multiple(true)`, `ListDelegate::item_key` y `is_item_disabled`. Según su PR, *"Breaking Changes: None"*.

### 6. Registro de acciones y keymap enumerable

**Hechos.** Lo da gpui 0.3.0, no el Kit:

- `App::all_action_names() -> &[&'static str]`, `App::build_action(name, json)` y `App::action_documentation()` (`gpui/app.rs:3047-3101`). Este último toma los comentarios `///` de cada acción declarada con `actions!` o `#[derive(Action)]`.
- `App::key_bindings() -> Rc<RefCell<Keymap>>` (`app.rs:3007`) y `Keymap::bindings()` y `bindings_for_action` (`gpui/keymap.rs:89-100`), que dan cada `KeyBinding` con sus teclas, su acción y el predicado de contexto.
- Por ventana y según el foco: `Window::available_actions(cx)` (acciones con manejador en la cadena de despacho actual, `window.rs:7776`), `context_stack()` (`7765`), `bindings_for_action`, `highest_precedence_binding_for_action` y sus variantes `_in_context` y `_in` (`7792-7850`), e `is_action_available` (`4088`).
- En el Kit, `Kbd::binding_for_action(action, context, window)`, `global_binding_for_action` y `Kbd::format(&Keystroke)` (`component/kbd.rs:75-140`) formatean los atajos según la plataforma. `CommandItem::action` ya los usa.
- Ramal declara hoy sus acciones con `actions!(ramal, [...])` (`lib.rs:33`, `workspace.rs:30`) y las enlaza con `cx.bind_keys` (`menus.rs:63-71`), contexto `"Workspace"` (`workspace.rs:988`).
- Atajos globales que añade el Kit: `shift-f10` (menú contextual) y el inspector (`ctrl-shift-i`), este último solo con la feature `inspector`. `Ctrl+F` solo se enlaza en el contexto del input y solo si es `searchable` (`base/input/base/state.rs:352`).

**Coste:** una paleta es `window.available_actions(cx)` filtrada a las acciones de Ramal, cada una con un `CommandItem::new().label(nombre_traducido).action(a.boxed_clone())`. Los nombres traducidos los pone Ramal (una tabla nombre de acción → clave i18n), porque `name()` es el identificador interno (`ramal::Refresh`).

### 7. Arrastrar para reordenar filas (lista del rebase)

**Hechos**

- No hay lista reordenable. "Sortable" en `table/` significa ordenar por columna. Lo que existe:
  - las primitivas de gpui `on_drag(value, preview)`, `drag_over::<T>(style)`, `on_drag_move::<T>` y `on_drop::<T>` (`gpui/elements/div.rs:359, 591, 638`), que `ListItem` reexpone (prueba en `component/list/list_item.rs:296-301`);
  - patrones de referencia: el reordenado de columnas de `Table` (`component/table/state.rs:2179, 2461, 2633-2650`, con `DragColumn`), el arrastre de pestañas del `dock` (`component/dock/tab_panel.rs:510-790`) y, en `main` sin publicar, `TabBar` con `on_reorder` (#4796).

**Coste:** la lista del rebase tiene decenas o cientos de filas, así que no hace falta virtualizarla y basta un `v_flex` de `ListItem`. Hay que poner un tipo `DraggedTodo { ix }` y `on_drag` con una vista previa de la fila. En `on_drag_move` se calcula el índice de inserción con los límites de cada fila y se pinta una línea guía. En `on_drop` se mueve el elemento. Hay que añadir reordenado con teclado (Alt+↑/↓) por accesibilidad. Se estiman 100–200 líneas más pruebas con `#[gpui_kit::test]`.

## Versión fijada frente a la última

**Hechos**

- Las dos son la misma: `gpui-kit`, `gpui-component` y `gpui-base` están en **1.0.0** en `Cargo.lock` (con `gpui` 0.3.0), y la 1.0.0 es `max_version` en crates.io (publicada el 14-12-2026; la anterior, la 0.13.0, salió el 07-12-2026).
- Cambios de 0.13 a 1.0.0 (Ramal ya está en la 1.0.0), según la release v1.0.0 (sección *Breaking Changes*):
  - El motor por defecto pasa de `gpui-pre` `=0.3.16` al **`gpui` oficial `=0.3.0`** (con `gpui_platform*` 0.3.0). La feature sigue llamándose `gpui-pre`. En `Cargo.lock` solo queda `gpui-pre-macros`.
  - `IconName` pasa a ser `#[non_exhaustive]`.
  - `Colorize::mix` cambia, entre otras correcciones finales.
  - El conjunto de módulos de `gpui-component` es el mismo en 0.13 y en 1.0 (comparación de `ls src`).
- **Política de la 1.x** (release v1.0.0): *"code written against GPUI Kit 1.0 keeps compiling across 1.x"*. Las subidas de gpui que cambien API solo llegarán en versiones menores (1.1, 1.2…), con una sección *"GPUI upgrade"* en las notas. Los cambios de comportamiento se anuncian en *"Behavior changes"*.
- `main` va 74 commits por delante de `v1.0.0` (a 18-12-2026), sin publicar. Lo relevante para la Fase 2: selección múltiple en List, Tree y Table (#4844, sin roturas), `TabBar::on_reorder` (#4796), `TextView::on_link_hover` (#4827), tooltips que solo leen el puntero cuando cambian los límites del disparador (#4814), el formato de `Kbd` según el SO en tiempo de ejecución (#4781) y el orden de pintado de overlays relativo a la capa del diálogo (#4722). Este último lo marcan como *Breaking*, pero solo afecta a overlays propios con `POPUP_PRIORITY` fijo, y Ramal no los usa.

## Recomendaciones

1. **El corte 0 no sube versión hoy.** Solo hay que comprobar al empezar la Fase 2 si salió una 1.1. Si sale, la política del Kit dice que compila sin cambios, pero hay que leer su *GPUI upgrade* y *Behavior changes*. Merece la pena esperarla si incluye #4844 (selección múltiple) y #4796 (reordenar), porque simplifican la lista del rebase.
2. **Paleta:** usar `Command` dentro de `open_dialog`, alimentada por `window.available_actions` y una tabla de etiquetas i18n. Filtro: la subcadena del Kit basta para unas decenas de acciones.
3. **Buscador de commits:** usar `Input` propio (no `searchable`) y la búsqueda en `ramal-core`, que es independiente de gpui. Ctrl+F se enlaza en el contexto `"Workspace"` o en el de la vista del repo.
4. **Mensajes de commit:** usar `TextView::markdown` con `markdown_raw_html(false)`, `on_link_click` (para validar el esquema de la URL antes de abrirla), un preprocesado de shortcodes y un `MarkdownPlugin` para `#123` si se decide enlazar issues.
5. **Tooltips de vértices:** usar el camino (a), divs invisibles con id sobre los vértices visibles, porque reutiliza todo el Kit. Si el perfil lo desaconseja, pasar al (b), con `TooltipOverlay` propio.
6. **Árbol del detalle:** pasar a `Tree` con `TreeItem` compactados que salgan de `file_tree.rs`, o seguir con las filas propias si se quiere altura variable.
7. **Lista del rebase:** reordenado propio con las primitivas de arrastre de gpui más reordenado con teclado.
8. **Actualizar el ADR 0002** (fuera de este ticket): ya no es cierto que GPUI Kit no dependa de `gpui` 0.3.0 de crates.io.

## Fuentes

- crates.io API `crates/gpui-kit`, `gpui-component`, `gpui-base`, `gpui-pre` y `gpui` (versiones y fechas, consultadas el 18-12-2026).
- Release [v1.0.0](https://github.com/longbridge/gpui-kit/releases/tag/v1.0.0) de longbridge/gpui-kit.
- Comparación [v1.0.0...main](https://github.com/longbridge/gpui-kit/compare/v1.0.0...main), con los PR #4844, #4796, #4827, #4814, #4781 y #4722.
- Código fuente de los crates `gpui-kit` 1.0.0, `gpui-component` 1.0.0 (y 0.13.0 para comparar), `gpui-base` 1.0.0, `gpui` 0.3.0 y `gpui_platform_windows` 0.3.0, descargado por cargo en el registro local.
- Ramal: `crates/ramal-ui/Cargo.toml`, `Cargo.lock`, `src/lib.rs`, `menus.rs`, `workspace.rs`, `file_tree.rs`, `repo_view/filters.rs` y `repo_view/detail.rs`.
