# Git, UI y ficheros para los ajustes del repo y las integraciones

Ticket: #139 (Fase 4, [PRD 04](../prd/04-configuracion-e-integraciones.md)), para el mapa #137. Fecha de corte: 21 de diciembre de 2026.
Fuentes: el código de Ramal en la rama `spec/fase-4` (las rutas `crates/…` son relativas a la raíz del repo), el código de `gpui-component` 1.0.0 y `gpui-base` 1.0.0 descargado por cargo (`~/.cargo/registry/src/index.crates.io-*/`), `gpui_platform_windows` 0.3.0, el manual de git (git-scm.com y el `git-config.html` que instala Git for Windows 2.39.1), pruebas con git 2.39.1.windows.1 en un repo temporal y el código de Git Graph para VS Code (rama `develop`). Las rutas `setting/…`, `form/…`, `select.rs`, etc. son relativas a `gpui-component-1.0.0/src`. En Ramal el Kit se importa como `gpui_kit::component::…`.

## Pregunta

¿Qué hace falta técnicamente en Ramal para la Fase 4 con el stack actual (CLI de git ≥ 2.31, gpui 0.3, GPUI Kit 1.0.0)? En concreto:

- **Git:** leer y escribir `user.name`/`user.email` local y global, y saber de dónde sale el valor efectivo, incluidos los `includeIf`; listar, añadir, editar URLs (fetch y push), renombrar y borrar remotos; fetch con prune y prune tags, y `git remote prune`; qué hace gix y qué conviene dejar a la CLI; efectos sobre las ramas que siguen a un remoto borrado o renombrado.
- **Reflogs:** cómo meter en el historial por columnas (ADR 0004) los commits que solo nombran los reflogs (`git log --reflog`), y cuánto cuesta.
- **UI:** formularios y diálogos con secciones o pestañas en GPUI Kit 1.0.0 (inputs, select, checkbox, validación en línea, listas editables), y qué se puede reutilizar de `ramal-ui::preferences`.
- **Ficheros:** crate de TOML (con o sin conservar comentarios), JSON con `serde_json`, si `regex` (o algo parecido) ya está en el árbol, y vigilar `.ramal.toml` con `ramal-core::watch`.
- **URLs:** parsear las URLs de remotos HTTPS, SSH (`git@host:owner/repo.git`, `ssh://`) e `insteadOf`, y abrir el navegador en Windows.

## Resumen

- **No hay gix en Ramal.** `Cargo.lock` no tiene ningún crate `gix*`. `ramal-git` solo depende de `process-wrap` (`crates/ramal-git/Cargo.toml`). Todo pasa por la CLI de git, como recomendó `docs/research/backend-git.md:13`. La Fase 4 no cambia eso: todo lo que pide se hace con `git config`, `git remote` y `git fetch`, cada uno en un proceso.
- **Identidad: una sola llamada da el valor y su origen.** `git config -z --show-origin --show-scope --get-all user.name` lista cada valor con su ámbito y su fichero. Los de un `include`/`includeIf` salen con el ámbito del fichero que los incluye y con la ruta del fichero incluido. El último gana. **Escribir en `--local` no garantiza que ese sea el valor efectivo:** un `include` posterior lo tapa (probado). Después de escribir hay que releer.
- **Remotos: la CLI ya hace todo, incluidas las ramas que los siguen.** `git remote rename` actualiza las ramas remotas, `branch.*.remote`, `branch.*.pushRemote` y `remote.pushDefault`. Solo avisa, sin cambiarlos, de los refspecs de fetch que no son los de por defecto. `git remote remove` borra las ramas remotas y quita el upstream de las ramas que lo seguían (probado). Para editar hay que leer la URL cruda (`git config --get-all remote.X.url` / `pushurl`). Para las integraciones, la URL ya reescrita con `insteadOf` (`git remote get-url [--push]`).
- **Prune: ya está a medias.** `Action::Fetch` ya lleva `--prune` y `--prune-tags` (`crates/ramal-git/src/action.rs:54-60, 284-296`). Solo falta `git remote prune <remote>`, que no es de red en lo que escribe pero sí habla con el remoto.
- **Reflogs: `--reflog` sirve, pero arrastra los commits internos de los stashes.** `git log --reflog` también lee `refs/stash`, y mete en el grafo los commits "WIP on…", "index on…" y "untracked files on…". `--exclude=refs/stash` no le afecta (probado con 2.39). La forma limpia es que Ramal lea las entradas con `git log -g --all --format=%H%x00%gD`, descarte `refs/stash@{…}` y pase los hashes por `--stdin` junto a `--branches --tags --remotes` (probado). Por la línea de órdenes no caben: en Windows la línea tiene un tope de 32.767 caracteres, unos 780 hashes.
- **UI: el Kit trae casi todo.** `Settings` → `SettingPage` → `SettingGroup` → `SettingItem` da la ventana con barra lateral de páginas y búsqueda (`setting/settings.rs:26-38`). `SettingItem::on_reset` encaja con "volver al valor heredado". `Form`/`Field::error` pinta el error en línea (`form/field.rs:170-178`). `Select`, `Checkbox`, `Switch`, `TabBar` y `Dialog` existen. **Falta** validación con mensaje en `SettingField::input`, que guarda en cada tecla (`setting/fields/string.rs:66-69`), y no hay lista editable: se monta con filas y botones.
- **Ficheros: no hace falta ningún crate nuevo.** `toml_edit` 0.25.21 (ya en `ramal-core`, conserva comentarios), `serde_json` 1.0.157 y `regex` 1.13.2 ya son dependencias directas de `ramal-core` (`crates/ramal-core/Cargo.toml`). **Ojo:** `regex` no admite *lookaround*, y las regex que propone Git Graph sí lo usan (`^(\d+)\.(?=\s|$)`). `fancy-regex` 0.16.2 (MIT) ya está en el árbol a través de `syntect`.
- **El vigilante ve `.ramal.toml`, pero lo clasifica mal.** Un fichero de la raíz cae en `Change::WorkTree` (`crates/ramal-core/src/watch.rs:61-66`), que solo recuenta los cambios sin commitear. Hace falta una clase nueva para `.ramal.toml` y `.vscode/vscode-git-graph.json`. `.git/config` ya provoca `Change::Refs` (`watch.rs:56`). El `~/.gitconfig` global no se vigila.
- **URLs: parser propio pequeño, y el navegador ya está resuelto.** Ningún crate del árbol parsea la sintaxis scp de git. `url` 2.5.9 solo entra como transitiva de gpui. `cx.open_url` en Windows llama a `ShellExecuteW("open", …)` (`gpui_platform_windows-0.3.0/src/platform.rs:795-807, 1576-1590`). **Abre cualquier cosa**, rutas y ejecutables incluidos, así que Ramal debe comprobar que la URL generada empieza por `https://` o `http://`, como ya hace con los enlaces de los mensajes (`crates/ramal-core/src/message.rs:375-408`).

## Hallazgos por punto

### 1. Identidad: `user.name` y `user.email`

**Hechos**

- Ramal ya lee la configuración con la CLI, valor a valor: `git config --get pull.ff` (`crates/ramal-git/src/sync.rs:255-258`), `git config --type=bool --get` (`crates/ramal-git/src/repo.rs:120-124`) y `core.askPass` (`crates/ramal-git/src/network.rs:237-245`).
- `--show-scope` añade a cada valor su ámbito (`worktree`, `local`, `global`, `system`, `command`). `--show-origin` añade de dónde sale (`file:<ruta>`, stdin, blob, línea de órdenes) ([git-config](https://git-scm.com/docs/git-config); `git-config.html` de Git for Windows 2.39.1). `--show-scope` existe desde git 2.26, por debajo del mínimo de Ramal (2.31).
- `--includes` está apagado por defecto "cuando se da un fichero concreto (`--file`, `--global`, etc.)" y encendido cuando se buscan todos los ficheros (mismo manual, `--[no-]includes`).
- Probado con 2.39.1 (repo temporal, `includeIf "gitdir:…"` en `.git/config` que apunta a `inc.cfg`):
  - `git config --show-origin --show-scope --get-all user.name` devuelve `global file:C:/Users/…/.gitconfig …` y `local file:…/inc.cfg Desde Include`. **El valor incluido sale con ámbito `local`** y con la ruta del fichero incluido.
  - `git config --local --get user.name` sale con código 1 (sin valor). `git config --local --includes --get user.name` devuelve el valor incluido.
  - Si `.git/config` tiene `[user]` **antes** de un `[include]`, `git config --local user.name "X"` cambia ese `[user]` y el valor efectivo sigue siendo el del include. Lo que se escribe no es lo que se ve.
- Orden de lectura: system, global (`$XDG_CONFIG_HOME/git/config` y `~/.gitconfig`), local (`$GIT_DIR/config`) y worktree (`config.worktree`, si `extensions.worktreeConfig` está activo). Después van `-c` y `GIT_CONFIG_*`. "El último valor encontrado tiene prioridad" ([git-config, FILES](https://git-scm.com/docs/git-config#FILES)).
- Las condiciones de `includeIf` son `gitdir`, `gitdir/i`, `onbranch` y `hasconfig:remote.*.url` (`git-config.html`, 2.39.1). Ramal no tiene que evaluarlas: git lo hace al leer sin `--file`.

**Para leer y escribir**

- Lectura de todo el panel en **un proceso** (≈ 20 ms en Windows, `docs/research/backend-git.md:127`):
  `git config -z --show-origin --show-scope --get-regexp "^(user\.(name|email)|remote\..*|branch\..*\.(remote|merge|pushremote)|remote\.pushdefault)$"`.
  Con `-z` cada registro es `ámbito NUL origen NUL clave LF valor NUL` (probado), y el valor puede tener saltos de línea.
- Escritura: `git config --local user.name <v>` / `--global`, y `git config --local --unset user.name` para "usar el global". Con ≥ 2.31 hay que usar la sintaxis vieja: `git config set` / `git config unset` llegaron en git 2.46.
- Validación: git no valida el formato del email. Basta con rechazar vacío y saltos de línea.

### 2. Remotos

**Hechos (manual de [git-remote](https://git-scm.com/docs/git-remote) y pruebas con 2.39.1)**

- Listar: `Repo::remotes()` ya hace `git remote` (`crates/ramal-git/src/repo.rs:147-150`). Las URLs salen de la lectura del punto 1 (`remote.<n>.url`, `remote.<n>.pushurl`, `remote.<n>.fetch`).
- `git remote add [-f] <name> <url>`: "con `-f` se ejecuta `git fetch <name>` justo después".
- `git remote set-url [--push] <name> <newurl> [<oldurl>]`: cambia la primera URL que coincide. `--push` toca `pushurl` en vez de `url`. `--add` añade una URL más y `--delete` borra las que coinciden ("es un error borrar todas las URL que no son de push").
- `git remote get-url [--push] [--all] <name>`: "aquí se expanden `insteadOf` y `pushInsteadOf`". Probado: `url.git@github.com:.insteadOf gh:` y `remote.gh.url = gh:owner/repo.git` dan `git@github.com:owner/repo.git`. Con `pushInsteadOf`, `get-url --push` devuelve la URL de push reescrita. `git remote -v` también muestra las URLs reescritas. Solo `git config` da la cruda.
- `git remote rename <old> <new>`: "se actualizan todas las ramas remotas y los ajustes del remoto". Probado: renombra `refs/remotes/<old>/*` y el refspec por defecto, y actualiza `branch.*.remote`, `branch.*.pushRemote` y `remote.pushDefault`. Un refspec que no es el de por defecto se queda como estaba, con un aviso: `warning: Not updating non-default fetch refspec … Please update the configuration manually if necessary.`
- `git remote remove <name>`: "se borran todas las ramas remotas y los ajustes del remoto". Probado: después, `git branch -vv` muestra las ramas que lo seguían **sin upstream**, porque se borran sus `branch.*.remote`/`merge`. También se borran los reflogs de esas ramas remotas.
- Nombres válidos: git exige que `refs/remotes/<name>/…` sea un nombre de ref válido. Ramal ya valida nombres de rama y de tag en segundo plano con `git check-ref-format` (`crates/ramal-git/src/action.rs:712-742`, `crates/ramal-ui/src/repo_view/actions.rs:706-736`). Lo mismo sirve para `refs/remotes/<name>/x`.

### 3. Fetch con prune, prune tags y `git remote prune`

- `Action::Fetch { remote, prune, prune_tags }` ya construye `git fetch --atomic [--prune [--prune-tags]] <remote>` (`crates/ramal-git/src/action.rs:54-60, 284-296`). Las casillas se guardan por repo en `FetchChoices` (`crates/ramal-core/src/state.rs:135-153`).
- `--prune`: "antes de traer, borra las ramas remotas que ya no existen en el remoto". `--prune-tags` borra los tags locales que ya no existen en el remoto "si `--prune` está activo" y equivale a añadir el refspec de tags junto a `--prune` ([git-fetch](https://git-scm.com/docs/git-fetch)).
- `git remote prune [--dry-run] <name>`: "equivale a `git fetch --prune <name>`, pero no trae referencias nuevas". Con `--dry-run` informa de lo que borraría (probado: `* [would prune] otro/feat`). Habla con el remoto, así que necesita las credenciales sin terminal de `run_network_action` (`crates/ramal-git/src/network.rs:111-130`), igual que un fetch.
- "Añadir con fetch inmediato" (PRD 04): mejor `git remote add` y después el `Action::Fetch` de siempre que `add -f`. Así el fetch lleva progreso, cancelación y askpass como los demás.

### 4. Efectos sobre las ramas que siguen a un remoto borrado o renombrado

- **Renombrar** mantiene el seguimiento: las ramas siguen con `[nuevo/rama]` (probado). En Ramal, `SyncState` lee el upstream con `for-each-ref --format=…%(upstream)…` (`crates/ramal-git/src/sync.rs:195-203`), así que basta con refrescar.
- **Borrar** deja las ramas sin upstream. Desaparecen sus contadores ahead/behind y Pull/Push dejan de tener destino (`SyncState::pull`/`push`, `sync.rs:108-147`). Conviene que el diálogo de borrar lo diga: "N ramas dejarán de seguir a `origin`". La lista sale de la misma lectura de `branch.*.remote`.
- **Lo que guarda Ramal por nombre de remoto:** PRD 04 dice "casillas de remotas". Si se guardan por nombre (como `hideRemotes: string[]` de Git Graph, punto 10), un rename o un remove deja nombres viejos. Hay que renombrarlos o borrarlos en el mismo paso. Hoy `RepoState::hide_remotes` es un `bool` para todos (`state.rs:83-84`), así que no se rompe nada.
- La configuración de PRs (remoto origen/destino) también nombra remotos y tiene el mismo problema.

### 5. gix frente a la CLI

- gix **no está** en el árbol: no hay entradas `gix` en `Cargo.lock`. `backend-git.md` midió `gix` 0.91 y recomendó la CLI. gix "saca una versión con cambios incompatibles cada 2–6 semanas" (`docs/research/backend-git.md:17`).
- Para la Fase 4, gix aportaría lectura de config sin proceso (con includes) y parseo de URLs. Las escrituras de remotos tendrían que reimplementar lo que hace `git remote rename`/`remove` sobre refs y config (punto 2). La CLI ya lo hace bien y en una línea. Lo que se ahorraría son unos 20 ms por proceso al abrir el panel.
- **Conclusión:** todo por la CLI. No hay ninguna operación de la Fase 4 en la que gix gane.

### 6. Reflogs en el historial

**Cómo carga hoy Ramal**

- `LogScope::All { tags, remotes, also }` lanza `git log -z <orden> --branches [--tags] [--remotes] <also…> --` (`crates/ramal-git/src/log.rs:44-110`). `also` ya existe para las bases de los stashes (`crates/ramal-core/src/loader.rs:242-255, 386-423`). `LogScope::Refs` (filtro de ramas) pasa las refs por `--stdin` para no topar con el límite de la línea de órdenes (`log.rs:53-57, 104-106`).
- El historial por columnas no distingue de dónde viene un commit (ADR 0004). Un commit que solo nombra el reflog es una fila más, sin etiquetas. El layout ya admite varias puntas sin ref.

**`--reflog` tal cual**

- `--reflog`: "hace como si todos los objetos que mencionan los reflogs se dieran en la línea de órdenes como `<commit>`" ([rev-list-options](https://git-scm.com/docs/rev-list-options)).
- Probado (2.39.1): con un `reset --hard` y un `stash -u`, `git log --branches --reflog` añade el commit perdido `c2` **y también** `WIP on master…`, `index on master…` y `untracked files on master…`, que son los tres commits del stash. Esto choca con cómo Ramal pinta los stashes (una fila por stash, sobre su base, `loader.rs:426-465`). El loader solo quita el commit "WIP", que es el que está en `stash_ids` (`loader.rs:321-324`).
- `--exclude=refs/stash` no afecta a `--reflog`: la salida es la misma (probado).

**Alternativa que sí funciona**

1. `git log -g --all --format=%H%x00%gD` lista cada entrada de cada reflog (`refs/heads/master@{1} <hash>`, `HEAD@{2} …`, `refs/stash@{0} …`; probado).
2. Ramal descarta las `refs/stash@{…}` y quita los hashes repetidos.
3. Los pasa por `--stdin` junto a `--branches --tags --remotes` (probado: `… | git log --branches --stdin --` combina las dos cosas). `log_command` tendría que poner `--stdin` también en `LogScope::All`, y `spawn_log` escribir los hashes (`log.rs:137-160`).

- No se pueden pasar como `also` en la línea de órdenes: `CreateProcessW` admite como mucho 32.767 caracteres ([CreateProcessW, lpCommandLine](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-createprocessw)). Son unos 780 hashes de 41 caracteres, y un `HEAD` activo guarda 90 días de entradas por defecto (`gc.reflogExpire`).

**Coste**

- Un proceso más antes del log (≈ 20 ms en Windows), más leer y deduplicar las entradas. El log en sí recorre unas cuantas puntas más.
- Medido en este repo (187 commits, 46 entradas en `logs/HEAD`, 24 ficheros de reflog): la primera página pasa de ≈ 80 ms a ≈ 118 ms con `--reflog`. Es un repo pequeño. La cifra que cuenta saldría de `ramal-bench` con un repo grande y un reflog largo.
- La memoria crece por fila como siempre (ADR 0004). Lo único nuevo es el vector temporal de hashes.
- `has_more_commits_than` cuenta con `--branches --tags --remotes` (`repo.rs:86-90`). Con reflogs activos, el aviso del `commit-graph` contaría algo menos de lo que se carga. Es un detalle menor.
- **Con filtro de ramas** (`LogScope::Refs`) los reflogs no encajan: el filtro dice "solo lo que alcanzan estas refs". Lo natural es que la casilla solo actúe sin filtro. Es una decisión de producto para el mapa.
- El vigilante no ve `logs/HEAD` (`watch.rs:54-59`, solo `logs/refs/stash`). Casi todo cambio de reflog va con un cambio de ref o de `HEAD`, que sí dispara `Change::Refs`. Solo se escapa un `git reflog expire` o un `gc` a mano.

### 7. Formularios y diálogos con GPUI Kit 1.0.0

**`Settings`: páginas, grupos y búsqueda**

- Jerarquía: `Settings` → `SettingPage` → `SettingGroup` → `SettingItem` → campo (`setting/settings.rs:26-38`). `Settings::new(id)`, `.page(…)`/`.pages(…)`, `.section(SettingSection)` para agrupar páginas en la barra lateral, `.searchable(bool)`, `.sidebar_width(…)` y `.state(&Entity<SettingsState>)` (`setting/settings.rs:57-154, 406-430`). `SettingsState::set_selected_index` y `reveal_item` llevan a una página o a un ajuste desde fuera (`settings.rs:610-640`).
- Con menos de 480 px apila la barra (`STACKED_LAYOUT_MAX_WIDTH`, `settings.rs:24`).
- `SettingPage::new(title)` con `.description`, `.icon`, `.resettable(bool)` y `.group(…)` (`setting/page.rs:39-110`). `SettingGroup` con `.title`, `.description`, `.footer` e `.item(…)` (`setting/group.rs:36-100`).
- `SettingItem::new(title, field)` o `SettingItem::render(|options, window, cx| …)` para una fila propia (`setting/item.rs:81-118`). Admite `.description`, `.keywords` (búsqueda), `.disabled` y `.layout(Axis)` (`item.rs:151-225`).
- `SettingItem::on_reset(is_dirty, reset)` (`item.rs:121-150`, solo en filas `render`) y `SettingField::on_reset` (`setting/fields/mod.rs:309`) muestran un botón de reset mientras `is_dirty` sea cierto. **Esto encaja con la prioridad de PRD 04**: "dirty" significa que el repo tiene su propio valor, y el reset lo quita para volver a `.ramal.toml` o al global.
- Campos de serie: `SettingField::switch`, `checkbox`, `input`, `dropdown`, `scrollable_dropdown`, `number_input`, `element` y `render` (`fields/mod.rs:154-263`). **Limitación:** `SettingField::input` llama a `set_value` en cada `InputEvent::Change` (`setting/fields/string.rs:66-69`), sin validación ni mensaje. Para nombres, URLs o regex hay que usar `SettingItem::render` con un `Input` propio.

**`Form` y `Field`: error en línea**

- `Form::new()`/`horizontal()`/`vertical()`, `.label_width`, `.columns(n)`, `.child(field)` y `.footer(…)` (`form/form.rs:30-101`).
- `Field::new().label(…).description(…).required(bool)` y **`.error(msg)`**: "el error ocupa el sitio de la descripción mientras está puesto, en color de peligro y con icono, así que no depende solo del color" (`form/field.rs:104-192`). Es la validación en línea que pide el diálogo de remoto (nombre, URL de fetch, URL de push).

**Inputs, select, checkbox, pestañas y diálogos**

- `InputState` (en `gpui-base`): `.placeholder`, `.default_value`, `set_value`, `.masked` y `InputEvent::{Change, PressEnter, Focus, Blur}` (`gpui-base-1.0.0/src/input/base/state.rs:147-152, 1214, 1413, 1780, 15848`).
- `InputState::validate(f)` y `pattern(regex)` **no muestran errores: rechazan la tecla**. `is_valid_input` descarta el texto nuevo si no pasa (`state.rs:5011-5030, 15866-15887`). Sirven para filtrar caracteres (por ejemplo, el *project id* numérico de GitLab), no para avisar.
- `Select`/`SelectState<D>` con `.placeholder`, `.searchable`, `.cleanable`, `set_selected_value` y `SelectEvent::Confirm` (`select.rs:74-80, 161-390, 680-790`). Vale para proveedor, remoto origen/destino y rama destino.
- `Checkbox` (ya en uso, `crates/ramal-ui/src/preferences.rs:5`), `Switch` y `Radio`.
- `TabBar::new(id)` con `.underline()`/`.segmented()`, `.child(Tab)`, `.selected_index` y `.on_click` (`tab/tab_bar.rs:72-207`), si se prefieren pestañas a la barra lateral de `Settings`.
- `Dialog::new(cx)` con `.title`, `.content`, `.footer`, `.on_ok`/`.on_cancel`, `.width` y `.keyboard` (`dialog/dialog.rs:404-600`). `AlertDialog` para confirmar el borrado (`window_ext.rs:101`). Ramal tiene ya su propio sistema de diálogos de una entrada (`Ask`/`Dialog`, `crates/ramal-ui/src/repo_view/actions.rs:24-60, 156-250, 1190`).
- **No hay lista editable.** La lista de remotos (y la de patrones de issues, si hay varias) se monta con filas `h_flex` y botones Editar/Borrar, o con `SettingItem::render` por remoto, más un "Añadir" que abre el `Form` en un diálogo. `Table` existe (`table/`), pero sobra para cinco filas.

### 8. Qué se puede reutilizar de `ramal-ui::preferences`

- Preferences es **una ventana propia, una como mucho** (`crates/ramal-ui/src/workspace.rs:77, 219-243`), con un `v_flex` hecho a mano. **No usa** el `Settings` del Kit (`preferences.rs:243-300`).
- Se puede reutilizar:
  - el patrón de campo tecleado `Field { id, title, hint, show, read }`, donde `read` devuelve `None` si el texto no vale (`preferences.rs:18-27, 39-83`);
  - `Typed { input, invalid }` y `typed()`, que solo aplica el valor cuando es válido y marca `invalid` en otro caso (`preferences.rs:85-89, 160-168`);
  - el pintado del aviso en rojo bajo el input (`preferences.rs:225-239`). Con `Field::error` del Kit quedaría igual, más el icono;
  - los ayudantes `row`, `choice` (radios a partir de un `Choice`) y `check` (`preferences.rs:170-223`);
  - `change()`, que manda el `Settings` nuevo al workspace (`preferences.rs:146-158`). Para el repo sería un `RepoView`/`RepoState`.
- En el núcleo: `SettingsFile` con `toml_edit`, que lee con avisos por clave (`Warning`/`Problem`) y guarda solo lo que cambia, conservando comentarios y el resto del fichero (`crates/ramal-core/src/settings.rs:270-314, 414-549`). Es casi exactamente lo que necesita `.ramal.toml`.

### 9. Ficheros: TOML, JSON, regex y el vigilante

- **TOML:** `toml_edit` 0.25.21 ya es dependencia directa de `ramal-core` (`crates/ramal-core/Cargo.toml`). Conserva comentarios y formato: `SettingsFile::save` cambia el valor y deja su `decor` (comentario de fin de línea) (`settings.rs:531-537`). Escribe con fichero temporal y `rename` (`settings.rs:546-548`). Si el fichero no es TOML, lo aparta a `.bad` (`settings.rs:503-509`). No hace falta el crate `toml` (serde), aunque está en el árbol en tres versiones como transitiva. Licencia de `toml_edit`: MIT OR Apache-2.0.
- **JSON:** `serde_json` 1.0.157 y `serde` con `derive` ya son directas de `ramal-core`. Leer `.vscode/vscode-git-graph.json` es un `struct` con `#[serde(rename_all = "camelCase")]` y todo en `Option`. serde ignora las claves desconocidas por defecto. MIT OR Apache-2.0.
- **Regex:** `regex` 1.13.2 ya es directa de `ramal-core` (la usa el buscador, `crates/ramal-core/src/search.rs:12`) y también la usan gpui, gpui-base y gpui-component. **No admite *lookaround* ni retrorreferencias** (`regex-1.13.2/README.md:6`). Git Graph propone `^(\d+)\.(?=\s|$)` y `^(\d+):(?=\s|$)`, y valida con `new RegExp(issue, 'gu')` de JavaScript (`web/settingsWidget.ts`, `showIssueLinkingDialog`/`autoDetectIssueRegex`). Un `.vscode/vscode-git-graph.json` con *lookahead* no compilaría con `regex`. `fancy-regex` 0.16.2 (MIT) ya está en el árbol como dependencia de `syntect` → `gpui-component`. Admite *lookaround* y retrorreferencias, y corta el *backtracking* a 1.000.000 pasos por defecto (`fancy-regex-0.16.2/src/lib.rs:549, 582, 673-676`).
- **Vigilante:** `RepoWatcher` vigila la raíz en recursivo (`watch.rs:163`). `classify` manda un fichero de la raíz fuera de `.git` a `Change::WorkTree` (`watch.rs:61-66`), que solo recuenta la fila de cambios y relee la operación (`watch.rs:20-22`). `.ramal.toml` ya **llega**, pero no hace lo que toca. Hace falta un `Change::RepoConfig`, por ejemplo, para `rel == ".ramal.toml"` o `".vscode/vscode-git-graph.json"`, con su espera (como `WORKTREE_DEBOUNCE`, `watch.rs:88-95`). Si Ramal escribe `.ramal.toml` desde "Exportar", el `Muter` lo silencia (`watch.rs:101-131`).
- `.git/config` ya da `Change::Refs` (`watch.rs:54-59`), que recarga el historial. Cambiar un remoto desde fuera refresca el grafo. Cambiar `user.name` también, sin necesidad, aunque es raro.
- El `~/.gitconfig` global no se vigila: el panel lo relee al abrirse.

### 10. El formato de `.vscode/vscode-git-graph.json`

- Lo lee `readExternalConfigFile` en `path.join(repo, '.vscode', 'vscode-git-graph.json')`. Lo escribe `JSON.stringify(file, null, 4)`. Si falta o no es JSON, se ignora en silencio (`src/repoManager.ts`, Git Graph `develop`).
- Claves (tipo `ExternalRepoConfig.File` en `src/repoManager.ts`), todas opcionales:
  - `commitOrdering`: `"date"`, `"author-date"` o `"topo"`;
  - `fileViewType`: `"tree"` o `"list"`;
  - `hideRemotes`: `string[]`, nombres de remoto;
  - `includeCommitsMentionedByReflogs`, `onlyFollowFirstParent`, `onRepoLoadShowCheckedOutBranch`, `showRemoteBranches`, `showStashes` y `showTags`: `bool`;
  - `onRepoLoadShowSpecificBranches`: `string[]`;
  - `name`: `string`;
  - `issueLinkingConfig`: `{ issue, url }`;
  - `pullRequestConfig`: `{ provider: "bitbucket" | "custom" | "github" | "gitlab", custom: null | { name, templateUrl }, hostRootUrl, sourceRemote, sourceOwner, sourceRepo, destRemote (string | null), destOwner, destRepo, destProjectId, destBranch }`;
  - `exportedAt`: milisegundos.
- No hay versión de esquema. `validateExternalConfigFile` informa del primer campo que no vale.
- Plantillas de PR (`src/utils.ts`, `createPullRequest`):
  - `$1`: `hostRootUrl`;
  - `$2`: owner de origen;
  - `$3`: repo de origen;
  - `$4`: rama de origen;
  - `$5`: owner de destino;
  - `$6`: repo de destino;
  - `$7`: *project id* de destino;
  - `$8`: rama de destino.
  - La sustitución es `templateUrl.replace(/\$([1-8])/g, …)`, sin codificar.
  - Las de serie:
    - GitHub: `$1/$5/$6/compare/$8...$2:$4`;
    - GitLab: `$1/$2/$3/-/merge_requests/new?merge_request[source_branch]=$4&merge_request[target_branch]=$8`, más `&merge_request[target_project_id]=$7` si hay *project id*;
    - Bitbucket: `$1/$2/$3/pull-requests/new?source=$2/$3::$4&dest=$5/$6::$8`.
- Su licencia es MIT con una cláusula que **no permite** publicar ni distribuir obras derivadas (`LICENSE` de mhutchie/vscode-git-graph). Por eso PRD 04 dice "solo el formato de datos": leer el JSON y construir URLs con la misma forma no copia código.

### 11. URLs de remotos y abrir el navegador

- **Sintaxis de git** ([git-clone, GIT URLS](https://git-scm.com/docs/git-clone#_git_urls)): `ssh://[user@]host[:port]/path`, `git://…`, `http[s]://…` y la forma scp `[user@]host:path`. Esta última "solo se reconoce si no hay barras antes de los primeros dos puntos". En Windows git trata además `C:/…` como ruta local: el remoto de prueba con `C:/Users/…/up` funcionó como ruta.
- **`insteadOf`:** no hay que reescribir a mano. `git remote get-url` (y `--push`) devuelve la URL ya reescrita (punto 2). El parser solo ve URLs finales.
- **Parser:** ningún crate del árbol entiende la forma scp. `url` 2.5.9 (MIT OR Apache-2.0) está como transitiva de gpui (`cargo tree -i url`), pero solo parsea URLs con esquema. Git Graph usa dos regex: `^(https?:\/\/|git@)((?=[^/]+@)[^@]+@|(?![^/]+@))([^/:]+)` para el host y `^(https?:\/\/|git@)[^/:]+[/:]([^/]+)\/([^/]*?)(.git|)$` para owner/repo (`web/settingsWidget.ts`). Estas regex tampoco aceptan `ssh://` ni subgrupos de GitLab (`grupo/subgrupo/repo`).
- Un parser propio en `ramal-core` cabe en unas pocas decenas de líneas:
  - quita el esquema y el `user@`, y separa el `:puerto` en `ssh://`/`https://`;
  - en la forma scp, separa en el primer `:` si antes no hay `/` y no es una letra de unidad;
  - quita el `.git` final;
  - el último segmento es el repo y el resto, el owner (subgrupos incluidos);
  - el host da `https://host` como `$1`.
  - Rutas locales y `file://` no dan integraciones.
- **Codificar:** Git Graph mete la rama sin codificar. Una rama con `#`, `&` o `?` rompería la query de GitLab o Bitbucket. `percent-encoding` 2.3.2 (MIT OR Apache-2.0) ya está en el árbol como transitiva, y también basta una función propia para los pocos caracteres reservados.
- **Abrir el navegador:** Ramal ya usa `cx.open_url` para el sitio web y los enlaces del detalle (`crates/ramal-ui/src/workspace.rs:644`, `crates/ramal-ui/src/repo_view/detail.rs:227`). En Windows es `ShellExecuteW(None, "open", target, …, SW_SHOWDEFAULT)` en segundo plano, y un fallo solo se registra en el log (`gpui_platform_windows-0.3.0/src/platform.rs:795-807, 1576-1596`). `ShellExecuteW` abre cualquier cosa: una URL, un fichero o un `.exe`. Los enlaces del mensaje ya salen solo de `http(s)://` (`crates/ramal-core/src/message.rs:375-408`). Las URLs de issues y PRs salen de plantillas del usuario o de un fichero commiteado (`.ramal.toml`), así que hay que comprobar el esquema antes de abrir. Un `.ramal.toml` ajeno con `url = "C:/x/evil.exe?$1"` no debe ejecutar nada. `open` 5.4.5 está en el `Cargo.lock`, pero no en el árbol de Windows (`cargo tree -i open` no imprime nada), y no hace falta.

## Para Ramal

**Git: todo por la CLI, nada por gix**

| Operación | Orden | Dónde |
|---|---|---|
| Leer identidad, remotos y seguimiento | `git config -z --show-origin --show-scope --get-regexp "<user.name, user.email, remote.*, branch.*.(remote\|merge\|pushremote), remote.pushdefault>"` | `ramal-git`, un proceso al abrir el panel |
| Escribir identidad | `git config --local\|--global user.name <v>`; `--unset` para heredar | cola de acciones; **releer** después y avisar si el valor efectivo sale de otro fichero (include) |
| URL para integraciones | `git remote get-url [--push] <r>` (aplica `insteadOf`) | `ramal-git` |
| Añadir remoto | `git remote add <n> <url>` [+ `git remote set-url --push <n> <url>`] y después el `Action::Fetch` de siempre | acciones nuevas; validar el nombre con `check-ref-format refs/remotes/<n>/x` |
| Editar URLs | `git remote set-url [--push] <n> <url>`; push vacía = `git config --unset-all remote.<n>.pushurl` | acción nueva |
| Renombrar / borrar | `git remote rename <a> <b>` / `git remote remove <n>` | acción nueva; mostrar el aviso de refspec si sale; antes de borrar, decir cuántas ramas pierden su upstream; actualizar en el mismo paso lo que Ramal guarda por nombre de remoto (casillas, configuración de PR) |
| Fetch con prune / prune tags | ya existe (`Action::Fetch`) | — |
| Prune | `git remote prune <n>` (opcional `--dry-run` para confirmar) | acción **de red** nueva (askpass y cancelación) |

**Reflogs**

- Una casilla por repo que, **sin filtro de ramas**, añada los hashes de `git log -g --all --format=%H%x00%gD` (quitando `refs/stash@{…}` y repetidos) por `--stdin` al `git log` de `LogScope::All`. No usar `--reflog`, porque mete los commits internos de los stashes.
- Medir con `ramal-bench` en un repo grande antes de activarla por defecto. La propuesta es apagada por defecto, como en Git Graph.

**UI (GPUI Kit 1.0.0, sin crates nuevos)**

- **Una ventana "Ajustes del repo"** por repo, como Preferences. Dentro, `Settings` con páginas (General, Identidad, Remotos, Issues, Pull requests) y búsqueda.
- Casillas con `SettingField::checkbox`/`switch` y `on_reset` para "volver al heredado". Campos validados (regex, URL de issue, nombre visible) con `SettingItem::render`, más el patrón `Field`/`Typed` de `preferences.rs` y el aviso en rojo. Selects con `Select`.
- **Remotos:** filas propias con Editar/Borrar y un "Añadir" que abre un `Dialog` con `Form` (nombre, URL de fetch, URL de push opcional, "Hacer fetch ahora"). El error va en línea con `Field::error`. El borrado se confirma con `AlertDialog`.
- **PRs:** asistente en un `Dialog` con `Form`. `Select` de proveedor y remotos. Host, owner y repo se rellenan con el parser y se pueden editar. `InputState::pattern` solo para el *project id* numérico.

**Ficheros**

- `.ramal.toml`: `toml_edit` (ya está), con el mismo patrón que `SettingsFile` (avisos por clave, guardar solo lo que cambia, temporal + `rename`).
- `.vscode/vscode-git-graph.json`: solo lectura, con `serde_json` (ya está) y las claves del punto 10.
- Vigilante: un `Change::RepoConfig` nuevo en `watch::classify` para esos dos ficheros. Hoy caen en `WorkTree`.
- **Ojo con la prioridad "local > `.ramal.toml` > global":** `RepoState` guarda `hide_remotes`, `hide_tags`, `hide_stashes` y `first_parent` como `bool` (`state.rs:83-104`). Con un `bool` no se distingue "puesto a falso en este repo" de "sin tocar". Para que `.ramal.toml` pueda aplicar, esos campos tienen que pasar a `Option<bool>` (serde lee `false` viejo como `Some(false)`; hay que decidir la migración).

**Regex de issues**

- **Opción A:** `regex` (ya está). Es seguro en tiempo lineal, pero algunos `vscode-git-graph.json` no compilarían. Ramal avisaría y no enlazaría.
- **Opción B:** `fancy-regex` 0.16.2 como dependencia directa. Ya se compila por `syntect`, tiene licencia MIT, admite *lookaround* (compatible con las regex de Git Graph) y tiene el *backtracking* acotado.
- **Recomendación:** B si la compatibilidad con Git Graph pesa, A si no. Es una decisión para el mapa.

**URLs y navegador**

- Parser propio en `ramal-core` (https, `ssh://`, scp, subgrupos, sin `.git`), sobre la URL de `git remote get-url`. Sin crate nuevo.
- Codificar la rama y los valores en la query: función propia o `percent-encoding` (ya en el árbol, MIT OR Apache-2.0).
- Abrir con `cx.open_url` **solo si** la URL final empieza por `https://` o `http://`. En otro caso, mostrar un error.

**Crates nuevos: ninguno obligatorio.** Opcionales, ya compilados como transitivos: `fancy-regex` 0.16.2 (MIT) y `percent-encoding` 2.3.2 (MIT OR Apache-2.0).

## Fuentes

- Código de Ramal en `spec/fase-4`: `crates/ramal-git/src/{action.rs, log.rs, network.rs, repo.rs, sync.rs}`, `crates/ramal-core/src/{settings.rs, state.rs, watch.rs, loader.rs, message.rs, search.rs}`, `crates/ramal-ui/src/{preferences.rs, workspace.rs, repo_view/actions.rs, repo_view/detail.rs}`, `Cargo.toml` de cada crate y `Cargo.lock`.
- `docs/research/backend-git.md` (CLI frente a gix 0.91, coste por proceso), `docs/research/componentes-gpui-kit.md`, ADR 0004 y ADR 0005.
- GPUI Kit: `gpui-component-1.0.0/src/{setting/, form/, select.rs, tab/tab_bar.rs, dialog/dialog.rs, window_ext.rs}` y `gpui-base-1.0.0/src/input/base/state.rs`, del registro local de cargo.
- gpui: `gpui_platform_windows-0.3.0/src/platform.rs` (`open_url`, `open_target`).
- Crates: `fancy-regex-0.16.2`, `regex-1.13.2`, `toml_edit-0.25.21`, `serde_json-1.0.157`, `url-2.5.9`, `percent-encoding-2.3.2` (licencias leídas de sus `Cargo.toml`), más `cargo tree --offline -i <crate>`.
- git: [git-config](https://git-scm.com/docs/git-config) y el `git-config.html` de Git for Windows 2.39.1 (`--show-scope`, `--[no-]includes`, `includeIf`, `url.<base>.insteadOf`/`pushInsteadOf`), [git-remote](https://git-scm.com/docs/git-remote), [git-fetch](https://git-scm.com/docs/git-fetch), [rev-list-options](https://git-scm.com/docs/rev-list-options) (`--reflog`) y [git-clone, GIT URLS](https://git-scm.com/docs/git-clone#_git_urls).
- Pruebas con git 2.39.1.windows.1 en un repo temporal: identidad con `include`/`includeIf`; `remote rename`/`remove`/`set-url --push`/`get-url` con `insteadOf` y `pushInsteadOf`; `remote prune --dry-run`; `log --reflog` con stash; `--exclude` con `--reflog`; `log -g --all`; `--stdin` con `--branches`.
- Windows: [CreateProcessW](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-createprocessw) (límite de 32.767 caracteres de `lpCommandLine`).
- Git Graph (mhutchie/vscode-git-graph, `develop`): `src/repoManager.ts` (`ExternalRepoConfig`, lectura y validación), `src/utils.ts` (`createPullRequest`, plantillas y `$1..$8`), `web/settingsWidget.ts` (validación de regex con `'gu'`, autodetección, parseo de URL de remoto), `package.json` (`customPullRequestProviders`) y `LICENSE`.
