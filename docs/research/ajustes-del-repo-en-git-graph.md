# Ajustes del repo, issues y PRs en el Git Graph original

Ticket: #138 · Mapa: #137. Fecha de corte: 21 de diciembre de 2026.
Código leído: `mhutchie/vscode-git-graph`, versión 1.30.0, commit `d7f43f4` (rama `develop`) [O1]-[O11]; wiki en su commit `fcc678e` [O12]. Solo se ha leído el código para describir el comportamiento; no se ha copiado nada a Ramal. Las regex de URL del original se han probado aparte con Node sobre URLs de ejemplo (tabla de [URLs de remotos](#urls-de-remotos-qué-saca-el-original)). Las líneas citadas son las de ese commit. neo-git-graph no tiene nada de esto (catálogo §1 y §7.1), así que no aporta.

Parte de `docs/research/catalogo-funciones.md` §7.3, §8.2 y §8.3, que no se repite.

## Pregunta

¿Cómo funciona exactamente el **Repository Settings Widget** del Git Graph original 1.30.0, para detallar la Fase 4 de Ramal (PRD 04)?

- **General:** nombre visible, ramas al cargar, casillas; qué hace cada una y dónde se guarda.
- **User Details:** local frente a global, qué escribe "Use Globally", qué pasa al borrar.
- **Remotos:** añadir, editar (¿renombra?), borrar (¿avisos?), fetch con prune / prune tags, prune.
- **Issue linking:** propuesta de regex, validaciones, global frente a repo, "View Issue" con varias coincidencias, cómo se pintan los enlaces.
- **PR creation:** pasos del asistente, host y owner/repo a partir de las URLs, plantillas `$1..$8`, proveedores propios, qué pasa sin configurar.
- **Exportar configuración:** esquema exacto de `.vscode/vscode-git-graph.json`, cuándo se lee, cómo se combina y si se vigila.

## Respuesta corta

**Hechos (leídos en el código):**

- **Dónde se guarda todo.** El estado de cada repo (`GitRepoState`) va en el `workspaceState` de VS Code, clave `repoStates`: **por workspace**, no por máquina [O9] `extensionState.ts:17, 132-134`. La única pieza global del widget es la configuración de issues "Use Globally", en el `globalState`, clave `globalViewState.issueLinkingConfig` [O9] `extensionState.ts:13, 42-46, 161-172`. User Details y remotos **no son estado de Git Graph**: se leen y escriben en la configuración de git (`git config`, `git remote`).
- **Las casillas son de tres estados.** Cada ajuste del repo es `Default | Enabled | Disabled` (`BooleanOverride`) [O9] `types.ts:327-331`; `Default` hereda el ajuste de extensión `git-graph.repository.*` [O7] `main.ts:3761-3801`. Al marcar o desmarcar se guarda `Enabled`/`Disabled` y **no hay forma de volver a `Default`** desde el widget, salvo en "Initial Branches", que tiene botón de borrar [O2] `settingsWidget.ts:290-339`. Cada cambio de casilla recarga el grafo al momento.
- **"Show Remote Branches" no está en el widget**: es la casilla de la barra de control [O7] `main.ts:94-97`. El widget tiene, en cambio, un **ojo por remoto** para ocultar sus ramas (`hideRemotes`) [O2] `settingsWidget.ts:192, 438-452`.
- **User Details:** muestra el valor **efectivo** (`local ?? global`) y en el *tooltip* "(Local)" o "(Global)". "Use Globally" escribe con `git config --global` y **borra los valores locales** que hubiera, para que el global se aplique. "Remove" borra solo el nivel efectivo: si hay algún valor local, los locales; si no, los globales [O2] `settingsWidget.ts:165-182, 342-380`, [O5] `gitGraphView.ts:333-381`.
- **Remotos:** "Edit" **sí renombra** (`git remote rename`) y cambia las URLs con `set-url` sustituyendo la antigua. Borrar pide una confirmación simple, **sin avisar** de ramas que lo siguen ni de la configuración de PR que lo use. "Fetch Immediately" (marcado por defecto) hace un fetch **sin** prune. El fetch del widget abre un diálogo con "Prune" y "Prune Tags"; Prune Tags exige Prune y git ≥ 2.17 [O2] `settingsWidget.ts:382-436`, [O4] `dataSource.ts:621-691, 746-764`.
- **Issue linking:** la regex propuesta sale de 4 patrones fijos probados sobre los **asuntos de los commits cargados**; gana el más frecuente si casa en más del 10 % de ellos. Solo se propone la regex, nunca la URL. La validación es floja: basta con que la regex contenga un `(` y un `)` y compile con las banderas `gu`, y con que la URL tenga algún `$n` [O2] `settingsWidget.ts:580-620, 819-833`. Los enlaces se pintan en la **fila del grafo**, en el **detalle de commit** y en el **detalle de tag** [O7] `main.ts:815, 945, 2542`.
- **"View Issue" con varias coincidencias** abre un selector "Select which issue you want to view for this branch:"; con una, abre directamente. **Fallo:** "View Issue" solo mira la configuración **del repo**, no la global, así que con una configuración solo global la acción no aparece, aunque los mensajes sí tienen enlaces [O7] `main.ts:1523-1550` frente a [O8] `textFormatter.ts:134-144`.
- **PR creation:** asistente de dos pasos. El paso 1 elige proveedor y remotos. El paso 2 propone host y owner/repo sacados de la URL del remoto con dos regex sencillas: **no entienden `ssh://`, subgrupos de GitLab ni usuario:contraseña en la URL**, y entonces dejan el campo vacío para rellenarlo a mano. El host siempre sale como `https://<host>`, sin puerto [O2] `settingsWidget.ts:626-801`. Sin configurar, **"Create Pull Request" no aparece** en el menú [O7] `main.ts:1061, 1290`.
- **Plantillas:** las de la wiki, salvo que GitLab añade `&merge_request[target_project_id]=$7` **solo si hay project id**. La sustitución es de texto y **no codifica** los valores para URL [O6] `utils.ts:312-339`, [O12].
- **Fichero exportado:** JSON con 4 espacios, **sin número de versión**: la versión es `exportedAt` (milisegundos Unix). Solo lleva los campos que no están en `Default`. **No es una capa de configuración sino una importación**: se copia campo a campo sobre el estado del repo cuando `exportedAt` es mayor que el `lastImportAt` guardado. Se lee al arrancar, al añadir un repo (se aplica en silencio) y cuando un vigilante ve el fichero **creado o cambiado** (entonces pregunta) [O3] `repoManager.ts:56-58, 155-166, 307-320, 634-700, 746-1055`.

**Fallos del original que conviene no copiar:** "View Issue" sin la configuración global; borrar o renombrar un remoto sin actualizar la configuración de PR; la sustitución sin codificar (una rama con `#` o espacios rompe la URL); el proveedor por defecto Bitbucket para cualquier host desconocido; las casillas que no pueden volver a "por defecto"; la configuración del repo atada al workspace.

**Recomendaciones para Ramal:** ver [Para Ramal](#para-ramal).

## Detalle

### Apertura y forma del widget

- Se abre con el botón de engranaje de la barra de control [O7] `main.ts:155`. Es un panel que baja sobre el grafo, con el título "Repository Settings" y una X [O2] `settingsWidget.ts:30-48`. Recuerda el desplazamiento y se restaura al volver a la pestaña (`getState`/`restoreState`, `settingsWidget.ts:104-118`).
- Al abrirse pide la configuración de git (`requestLoadConfig`) y muestra "Loading ..." mientras llega [O2] `settingsWidget.ts:57-68, 533-536`. Las secciones que dependen de git (User Details, Remote Configuration, Pull Request Creation) **no se pintan hasta que llega** (`this.config !== null`) [O2] `settingsWidget.ts:166, 215, 341`.
- Secciones, en este orden: General, User Details, Remote Configuration, Issue Linking, Pull Request Creation, Git Graph Configuration ("Open Git Graph Extension Settings" y "Export Repository Configuration") [O2] `settingsWidget.ts:154-245`.

### General

| Control | Qué hace | Dónde se guarda | Valor por defecto |
|---|---|---|---|
| **Name** (lápiz y X) | Nombre visible en el desplegable de repos y en los mensajes. Diálogo "Specify a Name for this Repository:" con la carpeta como *placeholder*; vacío = `null` (usa la carpeta). La X pide confirmación ("…delete the manually configured name … and use the default name from the File System …?") [O2] `settingsWidget.ts:156, 249-271` | `GitRepoState.name` | `null` (nombre de la carpeta). El *tooltip* dice "(Default Name from the File System)" |
| **Initial Branches** (lápiz y X) | Ramas que se muestran al cargar el repo. Diálogo con la casilla "Checked Out Branch" y un multiselector "Specific Branches" (las mismas opciones que el desplegable de ramas: locales, `remotes/…` y patrones `--glob=`). Nota del diálogo: sin rama actual ni ramas concretas se muestran todas. Muestra "Show All" o la lista, y "(Local)" o "(Global)" en el *tooltip*. La X vuelve a `Default` (hereda los ajustes globales) [O2] `settingsWidget.ts:138-157, 273-299` | `onRepoLoadShowCheckedOutBranch` (tres estados) y `onRepoLoadShowSpecificBranches` (`string[] \| null`) | Ajustes `git-graph.repository.onLoad.showCheckedOutBranch` (false) y `.showSpecificBranches` ([]) [O10] `package.json:1051-1064` |
| **Show Stashes** | Muestra los stashes en el grafo | `showStashes` | `git-graph.repository.showStashes` (true) |
| **Show Tags** | Muestra los tags | `showTags` | `git-graph.repository.showTags` (true) |
| **Include commits only mentioned by reflogs** (ⓘ "Only applies when showing all branches.") | Añade a la carga los commits que solo nombra el reflog | `includeCommitsMentionedByReflogs` | `…includeCommitsMentionedByReflogs` (false) |
| **Only follow the first parent of commits** (ⓘ) | `--first-parent` al descubrir commits | `onlyFollowFirstParent` | `…onlyFollowFirstParent` (false) |

- Cada casilla guarda `Enabled`/`Disabled` y llama a `refresh(true)`, que recarga el grafo [O2] `settingsWidget.ts:301-339`. Los valores por defecto están en [O10] `package.json:1041-1094`.
- **Fuera del widget, pero en el mismo estado y en el fichero exportado:** "Show Remote Branches" (casilla de la barra de control, `showRemoteBranchesV2`) [O7] `main.ts:94-97`, el orden de commits (`commitOrdering`: `default`, `date`, `author-date`, `topo`) [O9] `types.ts:533-538` y la vista de ficheros (`fileViewType`).
- **Ojo por remoto** (en la tabla de remotos): "Click to hide/show branches of this remote." Guarda la lista `hideRemotes` y recarga [O2] `settingsWidget.ts:192, 438-452`. Al cargar el repo se quitan de la lista los remotos que ya no existen [O7] `main.ts:276-281`.

### User Details

- **Lectura.** `git config --list -z --includes` tres veces: combinado, `--local` y `--global` (con `--includes` desde 1.28.0, #281) [O4] `dataSource.ts:281-330, 1396-1420`, [O11] CHANGELOG 1.28.0. Si no existe el `.gitconfig` global, devuelve una lista vacía en vez de fallar (#376, 1.26.0).
- **Vista.** Si hay algún valor (local o global): tabla "User Name:" / "User Email:" con el valor efectivo (`local ?? global`, o "Not Set") y "(Local)" o "(Global)" en el *tooltip*; botones Edit y Remove. Si no hay ninguno: el texto "User Details (such as name and email) are used by Git to record the Author and Committer of commit objects." y el botón "Add User Details" [O2] `settingsWidget.ts:165-182`.
- **Editar.** Diálogo "Set the user name and email used by Git…" con User Name, User Email (rellenos con el valor efectivo) y la casilla **"Use Globally"** (ⓘ "Use the "User Name" and "User Email" globally for all Git repositories (it can be overridden per repository)."). La casilla sale **marcada si no hay valores locales**, también cuando no hay ninguno [O2] `settingsWidget.ts:342-362`.
  - Sin "Use Globally": `git config --local user.name <v>` y `git config --local user.email <v>`.
  - Con "Use Globally": lo mismo con `--global` y, **si los dos comandos van bien**, `git config --local --unset-all` de los locales que existieran [O5] `gitGraphView.ts:364-381`, [O4] `dataSource.ts:1136-1149`.
  - No hay validación: un campo vacío escribe una cadena vacía (inferencia por el código: se pasa tal cual).
- **Remove.** Confirmación "Are you sure you want to remove the **locally/globally configured** user name and email…?". Es *global* solo si no hay ningún valor local. Borra con `--unset-all`, en ese nivel, **solo las claves que tienen valor** en él. Por ejemplo, con nombre local y correo solo global se borra únicamente el nombre local [O2] `settingsWidget.ts:364-380`, [O5] `gitGraphView.ts:333-345`.
- Tras editar o borrar se vuelve a leer la configuración; los errores salen como "Unable to Save Git User Details" o "Unable to Remove Git User Details" [O7] `main.ts:3271-3285`.

### Remotos

- **Tabla.** Dos filas por remoto: Fetch URL y Push URL ("Not Set" si no hay; la push muestra la fetch si no tiene propia). Botones: fetch, prune, editar y borrar. Sin remotos: "There are no remotes configured for this repository." [O2] `settingsWidget.ts:185-200`. Las URLs salen **solo de la configuración local** (`remote.<n>.url` / `.pushurl`) [O4] `dataSource.ts:316-320`.
- **Añadir.** Diálogo "Add a new remote to this repository:" con Name, Fetch URL, Push URL (*placeholder* "Leave blank to use the Fetch URL") y "Fetch Immediately" (marcada). Ejecuta `git remote add <n> <url>`, luego `git remote set-url <n> --push <push>` si se dio y, si se marcó, `git fetch <n>` **sin prune** [O2] `settingsWidget.ts:382-393`, [O4] `dataSource.ts:621-633`. No valida el nombre ni la URL: los errores de git salen en "Unable to Add Remote" [O7] `main.ts:3195-3197`.
- **Editar.** Diálogo "Edit the remote <nombre>:" con Name, Fetch URL y Push URL [O2] `settingsWidget.ts:395-406`. Ejecuta, en orden y parando en el primer error [O4] `dataSource.ts:654-683`:
  1. Si cambia el nombre: `git remote rename <viejo> <nuevo>` (git mueve también las ramas remotas y el *upstream* de las ramas que lo siguen).
  2. Si cambia la fetch URL: `git remote set-url <n> <nueva> <vieja>` (sustituye la que casa con la vieja); vaciarla hace `--delete <vieja>`; si no había, `--add`.
  3. Lo mismo para la push URL con `--push`.
  - **No actualiza** `hideRemotes` (se limpia en la siguiente carga, así que el remoto renombrado vuelve a verse) ni la configuración de PR, que se queda con el nombre viejo. *Inferencia por el código:* "Create Pull Request" en las ramas remotas deja de aparecer, porque compara con `sourceRemote`/`destRemote` [O7] `main.ts:1290-1291`.
- **Borrar.** Confirmación "Are you sure you want to delete the remote <nombre>?" → `git remote remove <n>` [O2] `settingsWidget.ts:408-415`, [O4] `dataSource.ts:639-641`. **No avisa** de ramas locales que lo siguen (git les quita el *upstream*) ni de la configuración de PR que lo use.
- **Fetch.** Diálogo "Are you sure you want to fetch from the remote <nombre>?" con dos casillas [O2] `settingsWidget.ts:417-427`:
  - "Prune" (ⓘ "Before fetching, remove any remote-tracking references that no longer exist on the remote."), por defecto `git-graph.dialog.fetchRemote.prune` (false).
  - "Prune Tags" (ⓘ "…remove any local tags that no longer exist on the remote. Requires Git >= 2.17.0, and "Prune" to be enabled."), por defecto `…pruneTags` (false) [O10] `package.json:589-598`.
  - Ejecuta `git fetch <n> [--prune] [--prune-tags]`. Prune Tags sin Prune da el error "In order to Prune Tags, pruning must also be enabled when fetching from a remote."; con git < 2.17, un error de versión [O4] `dataSource.ts:746-764`.
  - Aparte, el botón Fetch de la barra de control usa `git fetch --all` con los ajustes `repository.fetchAndPrune(Tags)`. La descripción de `fetchAndPruneTags` desaconseja usarlo con varios remotos y remite a este diálogo [O10] `package.json:1031-1040`.
- **Prune.** Confirmación "Are you sure you want to prune remote-tracking references that no longer exist on the remote <nombre>?" → `git remote prune <n>` [O2] `settingsWidget.ts:429-436`, [O4] `dataSource.ts:689-691`.
- Todas estas acciones recargan el grafo al acabar y muestran los errores en un diálogo "Unable to …" [O7] `main.ts:3195-3335`.

### Issue linking

**Configuración.**

- **Vista.** Si hay configuración (`repo.issueLinkingConfig || global`): "Issue Regex:" / "Issue URL:" con Edit y Remove. Si no: "Issue Linking converts issue numbers in commit & tag messages into hyperlinks, that open the issue in your issue tracking system. If a branch's name contains an issue number, the issue can be viewed via the branch's context menu." y el botón "Add Issue Linking" [O2] `settingsWidget.ts:203-213`. **No indica** si la configuración que muestra es la del repo o la global.
- **Diálogo** "Add/Edit Issue Linking for this Repository", con un ejemplo fijo (`#(\d+)` → `https://github.com/mhutchie/repo/issues/$1`) y tres campos [O2] `settingsWidget.ts:580-596`:
  - **Issue Regex** (ⓘ "…with one or more capturing groups ( ) that will be substituted into the "Issue URL".").
  - **Issue URL** (ⓘ "…with placeholders ($1, $2, etc.) for the groups captured ( ) in the "Issue Regex".").
  - **Use Globally** (ⓘ "…for all repositories by default (it can be overridden per repository). Note: "Use Globally" is only suitable if identical Issue Linking applies to the majority of your repositories (e.g. when using JIRA or Pivotal Tracker)."). Al editar sale marcada si lo que se ve es la global (el repo no tiene propia).
- **Propuesta automática** (solo al **añadir** y si no hay nada) [O2] `settingsWidget.ts:585-590, 819-833`:
  - Prueba cuatro patrones sobre `commit.message` de los commits **cargados en la vista**, que es el **asunto** (`%s`) [O4] `dataSource.ts:116`: `#(\d+)`, `^(\d+)\.(?=\s|$)`, `^(\d+):(?=\s|$)` y `([A-Za-z]+-\d+)`.
  - Cuenta en cuántos commits casa cada uno y se queda con el más frecuente **si casa en más del 10 % de los cargados**. Si no, el campo queda vacío.
  - Rellena solo la regex, **nunca la URL**, y añade el aviso "The prefilled Issue Regex was detected in commit messages in this repository. Review and/or correct it if necessary."
  - *Comprobado con Node:* el cuarto patrón también casa con `utf-8` o `UTF-16`, así que en repos sin tickets puede proponer algo absurdo.
- **Validación al guardar** (los dos campos con `trim()`) [O2] `settingsWidget.ts:597-619`:
  1. La regex debe contener los caracteres `(` y `)`; si no, "Invalid Issue Regex: The regular expression does not contain a capturing group ( ).". Es una comprobación de texto: `(?:x)` o `\(` la pasan sin tener grupo.
  2. Debe compilar con `new RegExp(…, 'gu')`; si no, el mismo título con el mensaje del motor.
  3. La URL debe casar con `\$([1-9][0-9]*)`; si no, "Invalid Issue URL: The Issue URL does not contain any placeholders ($1, $2, etc.)…".
  - Cada error tiene "Go Back", que vuelve al diálogo con lo escrito. No se comprueba que el número de `$n` coincida con el de grupos.
- **Guardar** [O2] `settingsWidget.ts:547-561`: con "Use Globally", borra la del repo (si tenía) y escribe la global; sin la casilla, escribe solo la del repo y la global sigue igual. Después recarga el grafo para repintar los enlaces.
- **Remove** [O2] `settingsWidget.ts:465-473`: si el repo tiene propia, la borra ("…remove **the locally configured** Issue Linking from this repository?" cuando además hay global, que pasa a aplicarse); si solo hay global, borra **la global** ("…remove the **globally configured** Issue Linking in Git Graph?").
- La configuración global **no se exporta** al fichero del repo (solo `state.issueLinkingConfig`) [O3] `repoManager.ts:873-875`.

**Uso.**

- **Qué configuración se usa:** la del repo y, si no hay, la global [O8] `textFormatter.ts:134-144`. La regex se compila con `gu`; si no compila (por ejemplo, venía mal del fichero importado), no hay enlaces y no se avisa [O8] `textFormatter.ts:600-611`.
- **Sustitución** [O8] `textFormatter.ts:593, 618-625`: cada `$n` (n ≥ 1) se cambia por el grupo n. Si el grupo no existe, el `$n` se queda literal. Si la regex no tiene grupos, la URL se usa tal cual. Un grupo que no participa da la cadena `undefined` (*inferencia*: JavaScript devuelve `undefined` en `match[i]`).
- **Dónde se pinta** (todo con el mismo formateador):
  - en el **mensaje de la fila del grafo** (con emoji y markdown, sin URLs ni hashes) [O7] `main.ts:815-819`;
  - en el **detalle de commit** (con URLs y hashes) [O7] `main.ts:2542-2549`;
  - en el **detalle de tag** [O7] `main.ts:945-951`.
- **Prioridad cuando se solapan:** primero URLs, luego issues, luego hashes; un trozo que ya es URL no se vuelve issue (`insertIntoTreeIfNoOverlap`) [O8] `textFormatter.ts:229-279`. Un enlace de issue muestra el texto casado (`match[0]`).
- **Aspecto:** `<a class="externalUrl" href="…">`, como cualquier URL [O8] `textFormatter.ts:434-435`. El clic abre el navegador. El clic derecho da "Open URL" y "Copy URL to Clipboard" (#404, 1.29.0) [O7] `main.ts:2135-2190`, [O11].
- **"View Issue"** en el menú de rama local y de rama remota [O7] `main.ts:1058, 1287, 1523-1550`:
  - Aplica la regex al **nombre de la rama** (`refName`; en una remota, el nombre completo con el remoto) y junta todas las coincidencias.
  - Sin coincidencias, la acción no aparece. Con una, se llama "View Issue" y abre la URL. Con varias, se llama "View Issue…" y abre el selector "Select which issue you want to view for this branch:" con el texto casado de cada una y el botón "View Issue".
  - **Fallo:** pasa `gitRepos[repo].issueLinkingConfig` directamente a `parseIssueLinkingConfig`, **sin la global**. Con una configuración solo global, los mensajes tienen enlaces, pero "View Issue" nunca aparece.
  - Se puede ocultar con `contextMenuActionsVisibility.branch.viewIssue` / `.remoteBranch.viewIssue` [O10] (definidos en `src/config.ts:84-87`).

### Pull Request creation

**Asistente** (botón "Configure "Pull Request Creation" Integration" o Edit) [O2] `settingsWidget.ts:476-519`:

- **Sin remotos:** error "Unable to configure the "Pull Request Creation" Integration: The repository must have at least one remote…".
- **Primera vez:** el proveedor se adivina con la URL de `origin` (o del primer remoto): GitHub si el host contiene `github`, GitLab si contiene `gitlab`, **Bitbucket en cualquier otro caso**, también sin URL.
- **Paso 1/2** [O2] `settingsWidget.ts:626-743`:
  - **Provider:** Bitbucket, GitHub, GitLab y los de `git-graph.customPullRequestProviders`, por orden alfabético. Si la configuración guardada usa un proveedor propio que ya no está en los ajustes, se añade a la lista con su plantilla guardada.
  - **Source Remote:** por defecto el guardado, o `origin`, o el primero.
  - **Destination Remote:** por defecto el guardado, o `upstream`, o `origin`, o el primero, más la opción **"Not a remote"**.
  - Al pulsar "Next":
    - **Host:** si estaba vacío o ha cambiado el proveedor, se saca de la URL del remoto origen (o del destino si el origen no tiene) con `^(https?://|git@)(usuario@)?([^/:]+)` → `https://<host>`.
    - **Owner/repo:** si ha cambiado el remoto, se saca con `^(https?://|git@)[^/:]+[/:]([^/]+)/([^/]*?)(.git|)$`.
    - Si cambia el destino: rama destino = `master` si existe entre `remotes/<destino>/*` (sin `HEAD`); si no, la primera, o vacía.
    - Con "Not a remote", owner, repo y rama de destino quedan vacíos.
    - El project id se vacía si el proveedor no es GitLab o si cambia el destino.
- **Paso 2/2** [O2] `settingsWidget.ts:749-801`:
  - Campos: Host Root URL, Source Owner, Source Repo, Destination Owner, Destination Repo, **Destination Project ID** (solo GitLab) y **Destination Branch**. La rama destino es un desplegable con las ramas de `remotes/<destino>/` (sin `HEAD`) o texto libre si el destino no es un remoto o no tiene ramas.
  - Se quita una `/` final del host. **No valida nada**: se pueden guardar campos vacíos.
  - "Back" vuelve al paso 1 sin perder lo escrito; "Save Configuration" guarda.
- **Vista:** "Provider: GitHub (https://github.com)", "Source Repo: owner/repo (remoto)", "Destination Repo: owner/repo (remoto)", "Destination Branch:", con Edit y Remove (confirmación "Are you sure you want to remove the configured "Pull Request Creation" Integration?") [O2] `settingsWidget.ts:216-239, 512-518`.
- **Dónde se guarda:** solo en el estado del repo (`pullRequestConfig`); **no hay configuración global** de PR. Los proveedores propios sí son un ajuste global de extensión.

**Uso** [O7] `main.ts:1059-1068, 1288-1305`, [O5] `gitGraphView.ts:289-299`:

- **Sin configuración, la acción no aparece** en ningún menú. No hay atajo a "configurar ahora".
- **Rama local** → "Create Pull Request…": pide confirmación "Are you sure you want to create a Pull Request for branch <rama>?" con la casilla "Push branch before creating the Pull Request" (marcada, sin ajuste para cambiarla). Si se marca, hace `git push --set-upstream <sourceRemote> <rama>` y, si va bien, abre la URL con el owner/repo de origen.
- **Rama remota** → "Create Pull Request" (sin "…"): solo aparece si la rama es del remoto de origen o del de destino, y no es `HEAD`. No pide confirmación ni hace push. Si es del remoto destino, usa el **owner/repo de destino como origen** (PR dentro del mismo repo).
- **La rama de origen** es el nombre de la rama tal cual. **La de destino es siempre la guardada**: no se pregunta.
- La URL se abre con el navegador del sistema; los errores salen en "Unable to Create Pull Request" [O7] `main.ts:3252-3253`.

**Plantillas** (variables `$1`-`$8` como en [O12]):

| Proveedor | Plantilla real del código [O6] `utils.ts:312-339` |
|---|---|
| Bitbucket | `$1/$2/$3/pull-requests/new?source=$2/$3::$4&dest=$5/$6::$8` |
| GitHub | `$1/$5/$6/compare/$8...$2:$4` |
| GitLab | `$1/$2/$3/-/merge_requests/new?merge_request[source_branch]=$4&merge_request[target_branch]=$8` y, **solo si hay project id**, `&merge_request[target_project_id]=$7` (la wiki no lo dice) |
| Propio | `custom.templateUrl` guardado en la configuración del repo (copia del ajuste en el momento de configurar) |

- La sustitución es `replace(/\$([1-8])/g, …)` con los valores **tal cual, sin `encodeURIComponent`**. *Comprobado con Node:* la rama `feat/a b#1` da `…/compare/main...me:feat/a b#1`, y el `#` corta la URL. `$9` y siguientes se quedan literales.
- GitHub ignora `$2`/`$3` salvo en la parte `owner:rama`. Para un PR dentro del mismo repo funciona igual porque `owner:rama` es válido.

### URLs de remotos: qué saca el original

Resultado de aplicar las regex del asistente (`settingsWidget.ts:490-495, 698-699, 715, 727`) a URLs de ejemplo, ejecutadas con Node 26. "(vacío)" = el campo queda en blanco y hay que escribirlo a mano.

| URL del remoto | Proveedor adivinado | Host Root URL | Owner / Repo |
|---|---|---|---|
| `https://github.com/fcohermoso/ramal.git` | GitHub | `https://github.com` | `fcohermoso` / `ramal` |
| `https://github.com/fcohermoso/ramal` | GitHub | `https://github.com` | `fcohermoso` / `ramal` |
| `https://user@github.com/fcohermoso/ramal.git` | GitHub | `https://github.com` | `fcohermoso` / `ramal` |
| `https://user:token@github.com/fcohermoso/ramal.git` | GitHub | `https://github.com` | (vacío) |
| `git@github.com:fcohermoso/ramal.git` (SSH scp) | GitHub | `https://github.com` | `fcohermoso` / `ramal` |
| `ssh://git@github.com/fcohermoso/ramal.git` | **Bitbucket** | (vacío) | (vacío) |
| `ssh://git@github.com:22/fcohermoso/ramal.git` | **Bitbucket** | (vacío) | (vacío) |
| `https://gitlab.com/grupo/proyecto.git` | GitLab | `https://gitlab.com` | `grupo` / `proyecto` |
| `https://gitlab.com/grupo/subgrupo/proyecto.git` | GitLab | `https://gitlab.com` | (vacío) |
| `git@gitlab.com:grupo/subgrupo/proyecto.git` | GitLab | `https://gitlab.com` | (vacío) |
| `https://bitbucket.org/equipo/repo.git` | Bitbucket | `https://bitbucket.org` | `equipo` / `repo` |
| `https://usuario@bitbucket.org/equipo/repo.git` | Bitbucket | `https://bitbucket.org` | `equipo` / `repo` |
| `git@bitbucket.org:equipo/repo.git` | Bitbucket | `https://bitbucket.org` | `equipo` / `repo` |
| `https://github.example.com:8443/org/repo.git` | GitHub | `https://github.example.com` (pierde el puerto) | (vacío) |
| `https://dev.azure.com/org/proyecto/_git/repo` | **Bitbucket** | `https://dev.azure.com` | (vacío) |
| `git@ssh.dev.azure.com:v3/org/proyecto/repo` | **Bitbucket** | `https://ssh.dev.azure.com` | (vacío) |
| `C:/repos/otro` (ruta local) | **Bitbucket** | (vacío) | (vacío) |

- Para un subgrupo de GitLab, rellenar a mano owner = `grupo/subgrupo` y repo = `proyecto` da una URL correcta con la plantilla de GitLab, porque solo concatena.
- El `.git` de la regex tiene el punto sin escapar. *Inferencia por la regex:* un repo llamado `foo_git` se queda en `foo`.
- Un remoto `http://` sale como `https://`.

### Exportar e importar `.vscode/vscode-git-graph.json`

**Esquema exacto** (interfaz `ExternalRepoConfig.File`, `repoManager.ts:746-801`; todos los campos son opcionales):

```jsonc
{
  "commitOrdering": "date" | "author-date" | "topo",      // nunca "default"
  "fileViewType": "tree" | "list",
  "hideRemotes": ["<remoto>", ...],
  "includeCommitsMentionedByReflogs": true | false,
  "issueLinkingConfig": { "issue": "<regex>", "url": "<url con $n>" },
  "name": "<nombre visible>",                              // el validador acepta solo string
  "onlyFollowFirstParent": true | false,
  "onRepoLoadShowCheckedOutBranch": true | false,
  "onRepoLoadShowSpecificBranches": ["<rama | remotes/x/y | --glob=…>", ...],
  "pullRequestConfig": {
    "provider": "bitbucket" | "github" | "gitlab" | "custom",
    "custom": null | { "name": "<nombre>", "templateUrl": "<plantilla $1..$8>" },
    "hostRootUrl": "<https://host>",
    "sourceRemote": "<remoto>",
    "sourceOwner": "<owner>",
    "sourceRepo": "<repo>",
    "destRemote": "<remoto>" | null,
    "destOwner": "<owner>",
    "destRepo": "<repo>",
    "destProjectId": "<id o vacío>",
    "destBranch": "<rama>"
  },
  "showRemoteBranches": true | false,
  "showStashes": true | false,
  "showTags": true | false,
  "exportedAt": 1608000000000                              // ms Unix; hace de versión
}
```

- **Escritura** ("Export Repository Configuration", con la confirmación "Exporting the Git Graph Repository Configuration will generate a file that can be committed in this repository. It allows others working in this repository to use the same configuration.") [O2] `settingsWidget.ts:525-530`, [O3] `repoManager.ts:688-700, 827-922`:
  - Crea `.vscode/` si hace falta y escribe `JSON.stringify(file, null, 4)`, sobrescribiendo sin preguntar.
  - Solo escribe los campos **que no están en `Default`**: tres estados a `Enabled`/`Disabled` → `true`/`false`; listas no vacías; `null` → ausente.
  - `pullRequestConfig` va entero con el proveedor como texto y, si es propio, con su `templateUrl` copiada.
  - Pone `lastImportAt = exportedAt` en el estado del repo, para no ofrecerse a importar su propia exportación.
  - Mensaje: "Successfully exported the Git Graph Repository Configuration to "<ruta>"."
  - **No exporta:** User Details ni remotos (son de git), la configuración de issues global, anchos de columna, tamaño del detalle ni revisiones de código.
- **Sin número de versión de formato.** No hay campo `version`; `exportedAt` solo ordena exportaciones. Los campos desconocidos se ignoran (el validador solo mira los conocidos).
- **Cuándo se lee** [O3] `repoManager.ts:56-58, 155-166, 307-320, 634-686`:
  - **Al arrancar** la extensión, para todos los repos conocidos (`checkReposForNewConfig`): si hay una exportación más nueva, **pregunta**.
  - **Al añadir un repo** (descubierto en el workspace): se aplica **sin preguntar** (`isRepoNew`).
  - **Vigilancia:** un `FileSystemWatcher` de VS Code sobre `**/.vscode/vscode-git-graph.json`, solo para **crear y cambiar**. Borrar el fichero no hace nada. Solo ve los ficheros dentro de las carpetas del workspace.
- **Condición y diálogo:**
  - Solo se considera si `exportedAt` es un número **mayor que `lastImportAt`** del repo. Un fichero sin `exportedAt`, o escrito a mano sin subirlo, **no se aplica nunca**.
  - Pregunta: "A newer Git Graph Repository Configuration File has been detected for the repository "<nombre>". Would you like to override your current repository configuration with the new changes?" (Yes / No).
  - Con **Yes** o **No**, `lastImportAt = exportedAt`: decir "No" deja de preguntar por esa exportación. Cerrar el aviso sin elegir no guarda nada y volverá a preguntar.
  - Tras "Yes": "Git Graph Repository Configuration was successfully imported for the repository "<nombre>"."
- **Validación:** el primer campo con tipo o valor incorrecto da el error "The value for "<campo>" in the configuration file "<ruta>" is invalid." y **no se aplica nada**. Un JSON que no se puede leer se ignora en silencio [O3] `repoManager.ts:804-825, 925-988`.
- **Cómo se combina:** **no hay capas ni prioridad en tiempo de lectura.** La importación **copia** cada campo presente sobre el `GitRepoState` guardado (los `true`/`false` pasan a `Enabled`/`Disabled`) y deja los ausentes como estaban [O3] `repoManager.ts:991-1055`. Después, el estado del repo manda; lo que esté en `Default` sigue heredando el ajuste de extensión. Así que, en la práctica, la prioridad es: estado del repo (local o importado) > ajuste global, y el fichero solo **escribe** en el estado local cuando se acepta. Un cambio local posterior no se pierde hasta la siguiente exportación más nueva que se acepte. Como la importación nunca pone un campo en `Default`, quitar un campo del fichero no deshace nada en quien ya lo importó.

## Para Ramal

Recomendaciones para las preguntas abiertas del mapa #137 (los números entre paréntesis son los suyos).

1. **Sección General (3, 4, 5).**
   - Compartir el estado que ya existe en `RepoState` (`hide_remotes`, `hide_tags`, `hide_stashes`, `first_parent`, `order`, `filter`; `crates/ramal-core/src/state.rs:78-109`) en vez de duplicarlo: el panel es otra puerta a los mismos valores que el menú Ver.
   - Si se quiere "volver a lo global", usar `Option<bool>` (equivale al tres estados del original) y dar un modo de **restablecer**, que el original no tiene.
   - "Ramas al cargar" es distinto del filtro persistido: el original guarda "qué mostrar al abrir" aparte del filtro actual. Si `filter` ya se restaura al abrir, sobra.
   - Reflogs: es función nueva de log (`--reflog`) y solo vale "con todas las ramas"; se puede dejar fuera sin perder nada del PRD.
   - El ojo por remoto (`hideRemotes` como lista) es otra granularidad que Ramal no tiene (`hide_remotes` es un bool): decidir si entra.
   - Nombre visible: `Option<String>` en `RepoState`, vacío = carpeta.
2. **User Details (6).**
   - Mostrar los dos niveles a la vez (local y global, con cuál se aplica) en vez del *tooltip*.
   - El "Use Globally" del original **borra los locales sin decirlo**: en Ramal, decir qué se borrará o separar "guardar en este repo" de "guardar para todos".
   - Vaciar un campo debe hacer `--unset`, no guardar la cadena vacía.
   - Leer con `--includes`, como el original desde 1.28.0.
3. **Remotos (7).**
   - Editar con renombrado (`git remote rename`) está bien y es lo esperado.
   - Al renombrar o borrar, **actualizar o avisar** de la configuración de PR (y de `hide_remotes`) que lo nombre.
   - Al borrar, avisar de las ramas locales que lo siguen; git les quita el *upstream* sin decir nada.
   - "Fetch inmediato" sin prune y el diálogo de fetch con Prune / Prune Tags (Prune Tags requiere Prune) se pueden copiar; Ramal ya tiene `FetchChoices.prune/prune_tags` para los valores por defecto.
4. **Enlazado de issues (8, 9).**
   - Pintar enlaces en el detalle de commit y de tag; en la fila del grafo es opcional (el original lo hace).
   - "Ver issue" en el menú de rama **usando también la configuración global** (no copiar el fallo); con varias coincidencias, un selector.
   - Propuesta de regex: copiar la idea (4 patrones, >10 % de los asuntos cargados) quitando el falso positivo de `utf-8`, por ejemplo exigiendo mayúsculas en `[A-Z][A-Z0-9]+-\d+`. Proponer también la URL cuando el remoto es GitHub o GitLab conocido (`#(\d+)` → `<host>/<owner>/<repo>/issues/$1`), cosa que el original no hace.
   - Validar de verdad: compilar con `regex` de Rust, exigir `captures_len() > 1` y que cada `$n` de la URL tenga su grupo.
   - Mostrar si la configuración visible es "de este repo" o "global".
5. **Global de issues y proveedores propios (10).** En el original son las dos únicas piezas globales (una en el estado global, otra en ajustes). En Ramal, las dos en `settings` globales, con una sección en Preferencias.
6. **Configuración de PRs (11, 12, 13).**
   - Un formulario basta: el paso 1 del original solo existe para rellenar el 2.
   - **Parsear las URLs mejor que el original:** `ssh://` (con puerto), `usuario:token@` (sin guardar nunca el token), subgrupos de GitLab (todo lo que hay entre host y repo es el owner) y Azure DevOps, si entra. Probar con la tabla de arriba como casos de test.
   - Proveedor desconocido = "Propio" o pedir elegir, nunca Bitbucket por defecto.
   - **Codificar** rama y owner/repo al sustituir (por segmento de ruta o de *query*).
   - GitLab: añadir `target_project_id` solo si hay id.
   - Sin configurar: mostrar la acción y llevar al panel, en vez de esconderla.
   - Push previo opcional, como el original.
   - Rama destino guardada con opción de cambiarla al crear: el original no la pregunta nunca.
7. **Fichero compartido (14, 15, 16).**
   - **Contenido de `.ramal.toml`:** los mismos datos que el original exporta: nombre, ramas al cargar, casillas, orden, issues del repo y PR **sin** remotos locales, o con ellos como pista. Nunca User Details ni nada de git.
   - **Precedencia:** el original no tiene capas: **importa una vez y copia**. La precedencia del PRD (local > `.ramal.toml` > global) es **por campo y en tiempo de lectura**, más limpia y sin diálogo. Con capas no hace falta `exportedAt` ni `lastImportAt`, pero sí un modo de "quitar el ajuste local" para volver a ver el del fichero.
   - **Vigilancia:** si se vigila, basta releer el fichero con el vigilante de `.git` y del árbol que Ramal ya tenga; no hace falta preguntar, porque lo local sigue mandando.
   - **Compatibilidad con `.vscode/vscode-git-graph.json`:** leer el esquema de arriba: tres estados como `true`/`false` y proveedor en minúsculas. Validar campo a campo e **ignorar solo el campo malo**: el original descarta todo el fichero. Ignorar `exportedAt`. No escribirlo nunca.
   - **Exportar:** escribir solo los valores que difieren de lo global, como el original, y avisar si el fichero ya existe.

## Fuentes

- [O1] Git Graph, commit `d7f43f429a9e024e896bac9fc65fdc530935c812` (versión 1.30.0 en `package.json:4`): https://github.com/mhutchie/vscode-git-graph/tree/d7f43f429a9e024e896bac9fc65fdc530935c812
- [O2] `web/settingsWidget.ts` (apertura 27-68; render 134-245; General 249-339; User Details 342-380; remotos 382-452; issues 455-473, 547-561, 580-620; PR 476-519, 567-571, 626-801; exportar 525-530; `autoDetectIssueRegex` 819-833): https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/web/settingsWidget.ts
- [O3] `src/repoManager.ts` (vigilante 56-58; arranque 155-166; `addRepo` 307-320; `setRepoState` 428-431; importación 634-686; `exportRepoConfig` 688-700; `ExternalRepoConfig` 746-801; leer/escribir 804-850; `generateExternalConfigFile` 852-922; `validateExternalConfigFile` 925-988; `applyExternalConfigFile` 991-1055): https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/src/repoManager.ts
- [O4] `src/dataSource.ts` (formato del log, asunto `%s` 116; `getConfig` 281-330; `addRemote` 621-633; `deleteRemote` 639-641; `editRemote` 654-683; `pruneRemote` 689-691; `fetch` 746-764; `setConfigValue`/`unsetConfigValue` 1136-1149; `getConfigList` 1396-1420): https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/src/dataSource.ts
- [O5] `src/gitGraphView.ts` (`addRemote` 175-180; `createPullRequest` 289-299; `deleteRemote` 315-320; `deleteUserDetails` 333-345; `editRemote` 358-363; `editUserDetails` 364-381; `exportRepoConfig` 385-389; `fetch` 391-396; `loadConfig` 415-420; `pruneRemote` 491-496): https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/src/gitGraphView.ts
- [O6] `src/utils.ts` (`createPullRequest`, plantillas y sustitución, 312-339): https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/src/utils.ts
- [O7] `web/main.ts` (casilla de remotas 94-97; botón de ajustes 155; limpieza de `hideRemotes` 276-281; formateador en filas 815-819 y tags 945-951; "Create Pull Request" 1059-1068 y 1288-1305; `getViewIssueAction` 1523-1550; menú de enlaces 2135-2190; detalle 2542-2549; respuestas 3195-3339; tres estados 3761-3801): https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/web/main.ts
- [O8] `web/textFormatter.ts` (constructor con la global 134-144; URLs/issues/hashes 229-279; HTML del enlace 434-435; `parseIssueLinkingConfig` y `generateIssueLinkFromMatch` 588-625): https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/web/textFormatter.ts
- [O9] `src/extensionState.ts` (claves 8-18; `DEFAULT_REPO_STATE` 20-40; estado global 42-46; `saveRepos` 132-134; `getGlobalViewState`/`setGlobalViewState` 161-172) y `src/types.ts` (`GitConfigLocation` 62-66; `PullRequestProvider` 178-183; `GitRepoState` 200-220; `BooleanOverride` 327-331; `RepoCommitOrdering` 533-538): https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/src/extensionState.ts
- [O10] `package.json` (`customPullRequestProviders` 465-489; `dialog.fetchRemote.*` 589-598; `repository.*` 1031-1094) y `src/config.ts:84-87` (`viewIssue`, `createPullRequest` en `contextMenuActionsVisibility`): https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/package.json
- [O11] `CHANGELOG.md` (1.29.0 #404 menú de enlaces; 1.28.0 #414 exportar, #281 `--includes`, #429 stashes; 1.27.0 #318 ramas al cargar, #341, #357 nombre, fetch con prune; 1.26.0 #376; 1.22.0 #250 PR creation, #262 varios grupos; 1.21.0 #225 User Details; 1.20.0 #223 Use Globally; 1.19.0 #220 Issue Linking; 1.17.0 #190 ocultar remotos) y `README.md:45-51, 85`: https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/CHANGELOG.md
- [O12] Wiki, *Configuring a custom Pull Request Provider* (commit `fcc678e885c56fb52bb09200dd32ba576eb29fc5`, 2021-12-30): https://github.com/mhutchie/vscode-git-graph/wiki/Configuring-a-custom-Pull-Request-Provider
- Prueba propia de las regex con Node 26.13.1 sobre las URLs de la tabla (script en el *scratchpad*, no en el repo).
- Ramal: `docs/research/catalogo-funciones.md` §1, §7.3, §8.2, §8.3; `docs/prd/04-configuracion-e-integraciones.md`; `crates/ramal-core/src/state.rs`.
