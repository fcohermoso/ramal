# Catálogo de funciones de referencia: neo-git-graph y Git Graph original

Ticket: fcohermoso/ramal#2 · Mapa: fcohermoso/ramal#1 · Fecha: 2026-12-14

## Pregunta

¿Qué comportamiento exacto tiene que reproducir Ramal? Inventario de menús contextuales, diálogos y opciones, detalle de commit y diff, comparación, buscador y filtros, atajos, ajustes, varios repos, seguimiento de revisión de código e integración con issues/PRs. Cada función va marcada como **neo** (está en neo-git-graph, por tanto entra en el MVP de paridad) o **solo original** (solo en el Git Graph original, fase posterior).

## Respuesta corta

- **neo-git-graph 0.6.0 es un subconjunto pequeño**: grafo con carga incremental, un único filtro de rama (todas o una) más la casilla de ramas remotas, detalle de commit en línea con árbol de ficheros y diff por fichero, 4 menús contextuales (commit, rama local, rama remota, tag) con unas 17 acciones en total, 12 ajustes, varios repos con un desplegable y refresco automático vigilando `.git`. **No tiene** stashes, push, pull ni fetch, comparación de commits, buscador, atajos de teclado (salvo Esc y las flechas en diálogos, menús y desplegables), menú de cambios sin confirmar, menú de fichero, revisión de código ni enlaces a issues o PRs.
- **El Git Graph original 1.30.0** añade unas 60 acciones en 9 menús contextuales, unos 25 checkboxes de diálogo configurables, comparación de commits, el *Find Widget*, 5 atajos configurables, el *Repository Settings Widget* (remotos, usuario, issue linking, PR creation, exportar configuración) y unos 55 ajustes.
- **Revisión de código (solo original)**: es **100 % local**. Marca los ficheros como revisados dentro de la vista de detalle o de comparación, se guarda en el estado del workspace y caduca tras 90 días sin actividad. No habla con ningún servidor.
- **Issue linking y PR creation (solo original)**: **solo construyen URLs**, no llaman a ninguna API ni piden autenticación. Issue linking es una regex con grupos más una URL con `$1..$n`. PR creation es una plantilla de URL con `$1..$8` (GitHub, GitLab y Bitbucket ya vienen incluidos, y se pueden añadir proveedores propios) que se abre en el navegador con el formulario de PR prerrellenado. La única llamada de red del original son los avatares, que están fuera de alcance.

## Fuentes

| Id | Fuente | Versión leída |
|---|---|---|
| N-src | Código de neo-git-graph, `src/` (el antiguo `web/` hoy es `src/webview/`) — https://github.com/asispts/neo-git-graph | commit `f8ed5df` (2026-09-08), v0.6.0 |
| N-readme | README y `package.json` (`contributes`) de neo | ídem |
| N-issues | Issue tracker de neo (#8, #11, #53, #59, #61, #63, #88…) | 2026-12-14 |
| O-readme | README del original, sección *Features* — https://github.com/mhutchie/vscode-git-graph | commit `d7f43f4` (2021-09-19), v1.30.0 |
| O-pkg | `package.json` del original: `contributes.commands`, `configuration` (incluidos `dialog.*` y `contextMenuActionsVisibility`) | ídem |
| O-chlog | `CHANGELOG.md` del original | ídem |
| O-wiki | Wiki del original: *Context-Menus*, *Configuring-a-custom-Pull-Request-Provider*, *Extension-Settings*, *Git-Executable-Detection* | HEAD de la wiki, 2026-12-14 |
| O-ui | Etiquetas visibles de la interfaz del original (títulos de menú y de diálogo, nombres de campos), consultadas solo para describir el comportamiento observable. **No se ha copiado código.** | v1.30.0 |
| O-issues | Issue tracker del original (#313, #680) | 2026-12-14 |

> Licencias: neo es MIT y su código se puede portar. Del original solo se describe el comportamiento. Este documento no contiene código suyo.

---

## 1. Vista del grafo y barra de control

| Función | Marca | Notas / fuente |
|---|---|---|
| Grafo de commits con ramas, tags, HEAD y nodo de cambios sin confirmar | neo | `git log --date-order` sobre `--branches --tags [--remotes]` más `show-ref` (N-src `backend/queries/loadCommits.ts`) |
| Columnas: grafo, descripción, fecha, autor, commit | neo | N-src `webview/constants.ts` |
| Redimensionar columnas (también con ← →), anchos guardados por repo | neo | N-src `useColumnResize.ts`, `saveRepoState` |
| Mostrar u ocultar las columnas Fecha, Autor y Commit (menú contextual de la cabecera) | solo original | O-wiki *Column Visibility Context Menu*; ajuste `defaultColumnVisibility` |
| Fila de HEAD resaltada y rama actual en negrita | neo | N-src CHANGELOG 0.5.0 y 0.6.0 |
| Fila "Uncommitted Changes (n)" con el número de ficheros | neo | Sin menú y sin detalle en neo (N-src `CommitRow.tsx`) |
| Cambios sin confirmar: ver detalle y compararlos con cualquier commit | solo original | O-readme |
| Botón **Refresh** | neo | N-src `MainHeader.tsx` |
| Refresco automático cuando cambian ficheros del repo o `.git/{HEAD,config,index,packed-refs,refs}`, con debounce de 250 ms y silenciado mientras corre una acción propia | neo | N-src `extension/watchers/git-repo.watcher.ts` |
| Botón **Load More** (+`loadMoreCommits`) | neo | N-src `GraphView.tsx` |
| Cargar más automáticamente al llegar al final del scroll | solo original | O-pkg `repository.commits.loadMoreAutomatically` |
| Botón **Fetch from Remote(s)** en la barra, con prune y prune tags opcionales | solo original | O-readme; O-pkg `repository.fetchAndPrune(Tags)` |
| Tooltip sobre un vértice: si el commit está en HEAD y qué ramas, tags o stashes lo contienen | solo original | O-readme |
| Mostrar stashes en el grafo con un dibujo propio | solo original | O-chlog #48, #237 (neo #11 sigue abierto) |
| Atenuar los commits de merge y los que no son ancestros de HEAD | solo original | O-pkg `repository.commits.mute.*` |
| Etiquetas de ref: alineación configurable y local y remota combinadas si coinciden | solo original | O-pkg `referenceLabels.*` |
| Shortcodes de emoji (gitmoji) y Markdown en línea en los mensajes | solo original | O-readme; O-pkg `markdown`, `customEmojiShortcodeMappings` (neo #53 abierto) |
| URLs http/https del cuerpo del commit clicables | solo original | O-readme |
| Vista para repos sin commits | neo | N-src CHANGELOG 0.6.0, `NoRepoPage.tsx` |
| Doble clic en una etiqueta de rama para hacer checkout | neo | N-src `RefLabel.tsx` (en la local, checkout directo; en la remota, diálogo de nombre) |
| Validar los nombres de ref en los diálogos con las reglas de `git check-ref-format` | neo | N-src `webview/utils/ref.ts` |
| Sustituir los espacios por `-` o `_` en los campos de nombre de ref | solo original | O-pkg `dialog.general.referenceInputSpaceSubstitution` |
| Diálogo "running" durante las acciones largas y diálogo de error con la salida de git | neo | N-src `actions.ts` (`openRunningDialog`, `openErrorDialog`) |

## 2. Filtros y buscador

| Función | Marca | Notas |
|---|---|---|
| Desplegable **Branch**: "Show All" o una sola rama | neo | N-src `MainHeader.tsx` |
| Casilla **Show Remote Branches** | neo | Añade `--remotes` y lista las ramas remotas (N-src) |
| Selección **múltiple** de ramas en el desplegable | solo original | O-readme; neo #8 y #61 abiertos |
| Patrones glob propios en el desplegable (`{"name","glob"}`) | solo original | O-pkg `customBranchGlobPatterns` |
| Al abrir: mostrar solo la rama actual | neo (`showCurrentBranchByDefault`) | En el original es `repository.onLoad.showCheckedOutBranch` más `showSpecificBranches` |
| Ocultar tags, stashes y cabeceras remotas (`origin/HEAD`); commits solo referenciados por tags; commits solo del reflog; `--first-parent` | solo original | O-pkg `repository.*` (algunos se pueden cambiar por repo en el Settings Widget) |
| Orden de commits: date, author-date o topo | solo original | O-pkg `repository.commits.order` (neo fija `--date-order`) |
| **Find Widget**: busca en el mensaje, la fecha, el autor, el hash y los nombres de rama o tag; siguiente y anterior (Enter / Shift+Enter); modo que abre el detalle de cada coincidencia | solo original | O-readme, O-chlog #31, #402 (neo #59 abierto) |

## 3. Menús contextuales

### 3.1 Commit (clic derecho en una fila)

| Acción | Marca | Diálogo y opciones (neo / original) |
|---|---|---|
| Add Tag… | neo | Nombre, tipo Annotated/Lightweight y mensaje opcional. El original añade **Push to remote**, avisa si el nombre ya existe (reemplazar u otro nombre) y su tooltip muestra el tag más reciente |
| Create Branch… | neo | Nombre. El original añade la casilla **Check out** (`dialog.createBranch.checkOut`) y el aviso de nombre ya existente |
| Checkout… | neo | Confirmación. El original añade **Always Proceed** |
| Cherry Pick… | neo | Si es un merge, selector del padre (`-m n`). El original añade **Record Origin** (`-x`) y **No Commit** |
| Revert… | neo | Selector del padre si es un merge. Siempre `--no-edit` |
| Drop… (si es topológicamente posible) | solo original | Quita el commit de la historia |
| Merge into current branch… | neo | **Create a new commit even if fast-forward is possible** (`--no-ff`, marcado por defecto). El original añade **Squash Commits** y **No Commit** |
| Rebase current branch on this Commit… | solo original | **Launch Interactive Rebase in new Terminal** e **Ignore Date** |
| Reset current branch to this Commit… | neo | Soft / Mixed (por defecto) / Hard |
| Copy Commit Hash | neo | |
| Copy Commit Subject | solo original | |

### 3.2 Rama local

| Acción | Marca | Diálogo y opciones |
|---|---|---|
| Checkout Branch (si no es la actual) | neo | Sin diálogo |
| Rename Branch… | neo | Nombre nuevo (`branch -m`) |
| Delete Branch… (si no es la actual) | neo | **Force Delete** (`-D`). El original añade **Delete this branch on the remote** (si existe allí) y, si falla por no estar fusionada, un segundo diálogo para forzar con un clic |
| Merge into current branch… (si no es la actual) | neo | `--no-ff` como en commit. El original añade Squash y No Commit |
| Rebase current branch on Branch… | solo original | Igual que en commit (neo #63 abierto) |
| Push Branch… (si hay remotos) | solo original | Remotos (varios), **Set Upstream**, **Push Mode**: Normal / Force With Lease / Force |
| View Issue (si la rama casa con la regex de issue) | solo original | Ver §8 |
| Create Pull Request… (si está configurado) | solo original | Ver §8 |
| Create Archive | solo original | `.zip` o `.tar` de la rama |
| Select / Unselect in Branches Dropdown | solo original | |
| Copy Branch Name | neo | |

### 3.3 Rama remota

| Acción | Marca | Diálogo y opciones |
|---|---|---|
| Checkout Branch… | neo | Nombre de la rama local que la sigue (propone la última parte). El original, si ese nombre ya existe, ofrece "Checkout the existing branch & pull changes" u otro nombre |
| Delete Remote Branch… | solo original | |
| Fetch into local branch… (si existe una local con el mismo nombre y no es la actual) | solo original | **Force Fetch** |
| Pull into current branch… | solo original | `--no-ff`, Squash Commits |
| View Issue / Create Pull Request / Create Archive / Select–Unselect | solo original | |
| Copy Branch Name | neo | |

### 3.4 Tag

| Acción | Marca | Diálogo y opciones |
|---|---|---|
| View Details (si es anotado: nombre, email, fecha y mensaje) | solo original | |
| Delete Tag… | neo | Confirmación. El original permite además borrarlo en un remoto |
| Push Tag… | neo | neo hace push siempre a `origin`. El original deja elegir uno o varios remotos (por defecto `origin`) |
| Create Archive | solo original | |
| Copy Tag Name | neo | |

### 3.5 Stash (solo original)

Apply Stash… (**Reinstate Index**), Create Branch from Stash…, Pop Stash… (**Reinstate Index**), Drop Stash…, Copy Stash Name, Copy Stash Hash. En neo no existen los stashes (issue #11 abierto).

### 3.6 Cambios sin confirmar (solo original)

Stash uncommitted changes… (**Message**, **Include Untracked**, marcado por defecto), Reset uncommitted changes… (Mixed / Hard), Clean untracked files… (**Clean untracked directories**), Open Source Control View. En neo la fila no tiene menú.

### 3.7 Fichero en la vista de detalle o comparación (solo original)

View Diff, View File at this Revision, View Diff with Working File, Open File, Mark as Reviewed / Mark as Not Reviewed (con una revisión en curso), Reset File to this Revision, Copy Absolute / Relative File Path. En neo solo existe **clic en el fichero → diff** (neo).

### 3.8 Otros menús (solo original)

- **Cabecera de columnas**: visibilidad de Fecha, Autor y Commit.
- **Enlace externo** (issue, URL o email): Open URL y Copy URL.
- **Enlace interno** (hash de un padre): Follow Internal Link.

Todas las acciones del original se pueden ocultar una a una con `contextMenuActionsVisibility` (claves `branch`, `commit`, `commitDetailsViewFile`, `remoteBranch`, `stash`, `tag`, `uncommittedChanges`).

## 4. Detalle de commit, diff y comparación

| Función | Marca | Notas |
|---|---|---|
| Clic en un commit: el detalle se abre en línea bajo la fila (alto fijo) y un segundo clic lo cierra; botón ✕ | neo | N-src `CommitDetails.tsx` |
| Centrar el detalle al abrirlo | neo | `autoCenterCommitDetailsView` |
| Resumen: hash, padres, autor con enlace `mailto:`, fecha, committer y cuerpo seleccionable | neo | |
| Árbol de ficheros plegable con A/M/D/R, `+n/−n` (numstat), binarios y renombrados | neo | `diff-tree --name-status --numstat --find-renames --diff-filter=AMDR --root` |
| Clic en un fichero: diff `commit^ ↔ commit` en el editor de diffs de VS Code | neo | N-src `messageHandler.ts`. **En Ramal hay que decidir un visor propio** (ver "Not yet specified") |
| Vista de lista además del árbol, carpetas compactadas y detalle acoplado abajo | solo original | O-pkg `commitDetailsView.*` |
| Padres como enlaces internos, firma GPG/X.509, indicadores accesibles | solo original | O-pkg `showSignatureStatus`, `enhancedAccessibility` |
| Indicador 👁 del último fichero visto | solo original | O-chlog #122 |
| Navegar con el detalle abierto: ↑/↓ (fila contigua), Ctrl/Cmd+↑/↓ (padre o hijo en la misma rama), con Shift sigue la rama alternativa | solo original | O-readme |
| **Comparar dos commits**: con el detalle abierto, Ctrl/Cmd+clic en otro commit. Muestra los ficheros que cambian entre ambos con el mismo diff, abrir y copiar | solo original | O-readme, O-chlog #29 |
| Comparar con los cambios sin confirmar | solo original | O-chlog |

## 5. Atajos de teclado

| Atajo | Marca |
|---|---|
| Esc cierra el diálogo o menú; Tab queda atrapado en el diálogo; ↑/↓ en los desplegables; ←/→ en los separadores de columna | neo |
| Enter envía el diálogo con la acción principal | neo (formulario HTML) / original lo documenta |
| Esc también cierra el detalle de commit | solo original |
| Ctrl/Cmd+F buscar · Ctrl/Cmd+H ir a HEAD · Ctrl/Cmd+R refrescar · Ctrl/Cmd+S y Shift+S stash siguiente o anterior | solo original; se pueden reasignar (`keyboardShortcut.*`, de A a Z o sin asignar) |
| ↑/↓ y Ctrl/Cmd(+Shift)+↑/↓ en el detalle | solo original |

## 6. Varios repositorios

| Función | Marca | Notas |
|---|---|---|
| Descubrir los repos del workspace hasta la profundidad `maxDepthOfRepoSearch` (0 por defecto) | neo | N-src `repoSearch.ts` |
| Vigilar la aparición de repos nuevos | neo | N-src `watchForRepos.ts` |
| Desplegable **Repo** (solo si hay más de uno) | neo | |
| Estado por repo guardado (anchos de columna) | neo | `saveRepoState` |
| Añadir o quitar repos a mano (comandos), nombre visible propio y orden del desplegable | solo original | O-pkg `addGitRepository`, `removeGitRepository`, `repositoryDropdownOrder` |
| Abrir en el repo del documento activo | solo original | `openToTheRepoOfTheActiveTextEditorDocument` |
| Recordar la casilla de remotas por repo | solo original | O-chlog #123 |

Para Ramal, que no tiene workspace, esto se traduce en **abrir carpeta + repos recientes + selector**. Hay que decidirlo en la UX.

## 7. Ajustes

### 7.1 neo (todos con el prefijo `neo-git-graph.`) — 12

`autoCenterCommitDetailsView` (true), `dateFormat` (Date & Time | Date Only | Relative), `dateType` (Author | Commit), `fetchAvatars` (obsoleto, fuera de alcance), `graphColours` (12 colores), `graphStyle` (rounded | angular), `initialLoadCommits` (300), `loadMoreCommits` (100), `maxDepthOfRepoSearch` (0), `showCurrentBranchByDefault` (false), `showUncommittedChanges` (true), `tabIconColourTheme` (colour | grey). El ejecutable de git sale del `git.path` de VS Code (N-src `gitClient.ts`). Idiomas: en, zh-CN y zh-TW.

### 7.2 Solo original (`git-graph.*`, además de los equivalentes de arriba)

- **Fechas**: añade los formatos ISO Date & Time e ISO Date Only.
- **Grafo**: `graph.uncommittedChanges` (dónde se dibuja el círculo abierto).
- **Detalle**: `commitDetailsView.location` (Inline | Docked to Bottom), `fileView.type`, `fileTree.compactFolders`.
- **Repositorio**: `commits.loadMoreAutomatically`, `commits.order`, `commits.mute.*`, `commits.showSignatureStatus`, `fetchAndPrune(Tags)`, `includeCommitsMentionedByReflogs`, `onLoad.scrollToHead`, `onLoad.showCheckedOutBranch`, `onLoad.showSpecificBranches`, `onlyFollowFirstParent`, `showCommitsOnlyReferencedByTags`, `showRemoteBranches`, `showRemoteHeads`, `showStashes`, `showTags`, `showUntrackedFiles`, `sign.commits`, `sign.tags`, `useMailmap`.
- **Diálogos** (valor por defecto de cada casilla): `addTag.pushToRemote`, `addTag.type`, `applyStash.reinstateIndex`, `cherryPick.noCommit`, `cherryPick.recordOrigin`, `createBranch.checkOut`, `deleteBranch.forceDelete`, `fetchIntoLocalBranch.forceFetch`, `fetchRemote.prune`, `fetchRemote.pruneTags`, `general.referenceInputSpaceSubstitution`, `merge.noCommit`, `merge.noFastForward` (true), `merge.squashCommits`, `merge.squashMessageFormat`, `popStash.reinstateIndex`, `pullBranch.noFastForward`, `pullBranch.squashCommits`, `pullBranch.squashMessageFormat`, `rebase.ignoreDate` (true), `rebase.launchInteractiveRebase`, `resetCurrentBranchToCommit.mode`, `resetUncommittedChanges.mode`, `stashUncommittedChanges.includeUntracked` (true).
- **Otros**: `contextMenuActionsVisibility`, `customBranchGlobPatterns`, `customEmojiShortcodeMappings`, `customPullRequestProviders`, `defaultColumnVisibility`, `enhancedAccessibility`, `fileEncoding`, `keyboardShortcut.*`, `markdown`, `referenceLabels.*`, `repositoryDropdownOrder`, `integratedTerminalShell`, más otros propios de VS Code que no aplican a Ramal (`openNewTabEditorGroup`, `retainContextWhenHidden`, `showStatusBarItem`, `sourceCodeProviderIntegrationLocation`, `openToTheRepoOfTheActiveTextEditorDocument`).

### 7.3 Repository Settings Widget (solo original, configuración por repo)

Se abre desde la barra de control y tiene estas secciones:

- **General**: nombre visible del repo; ramas que se muestran al cargar (la rama actual o ramas concretas); casillas de remotas, stashes, tags, reflogs y first parent.
- **User Details**: `user.name` y `user.email` (local, o global con "Use Globally").
- **Remote Configuration**: añadir (Fetch URL, Push URL y "Fetch Immediately"), editar, borrar, hacer fetch con prune o prune tags y hacer prune.
- **Issue Linking** y **Pull Request Creation** (ver §8).
- **Git Graph Configuration**: "Export Repository Configuration" escribe `.vscode/vscode-git-graph.json` en el repo, para que el equipo comparta la configuración. El fichero se vigila y se lee al abrir el repo (O-chlog #414).

## 8. Integraciones (solo original): revisión de código, issues y PRs

### 8.1 Seguimiento de revisión de código

- **Qué es**: una lista de "ficheros pendientes de revisar" asociada a un commit o a un par de commits (comparación). **No** se puede hacer sobre los cambios sin confirmar.
- **Cómo se usa**: un botón a la derecha de la vista de detalle o comparación empieza o termina la revisión. Al empezar, todos los ficheros aparecen en **negrita**. Al ver el diff o abrir un fichero, deja de estar en negrita. El menú de fichero tiene "Mark as Reviewed / Not Reviewed" (O-chlog #482). Un icono 👁 marca el último fichero visto.
- **Persistencia**: en el estado del workspace de VS Code, por repo y por id de revisión (el commit o el par de commits). Sobrevive entre sesiones. Las revisiones sin actividad en **90 días** se borran solas.
- **Comandos**: "End All Code Reviews in Workspace", "End a specific Code Review in Workspace…", "Resume a specific Code Review in Workspace…".
- **Red o API**: ninguna. Es estado local y no publica comentarios en ningún proveedor.
- **Para Ramal**: hace falta guardar el estado por repo en el almacenamiento de la app, con la misma caducidad.

### 8.2 Issue linking

- **Qué hace**: convierte en hiperenlaces los números de issue de los mensajes de commit (y de los nombres de rama, para "View Issue").
- **Configuración**: en Repository Settings Widget → Issue Linking, con dos campos:
  - **Issue Regex**: una regex con uno o más grupos de captura. Si no tiene ninguno, el diálogo da error.
  - **Issue URL**: una URL con `$1`, `$2`… para cada grupo. Ejemplo: `#(\d+)` → `https://github.com/<owner>/<repo>/issues/$1`.
  - Casilla **Use Globally**: aplica la configuración a todos los repos (cada repo puede sobrescribirla). Pensada para Jira o Pivotal.
  - Al añadirla, propone una regex que detecta en los mensajes de los commits ya cargados (marcada como "prefilled… review").
  - Se guarda en el estado del repo o en el global, y se puede exportar al `.vscode/vscode-git-graph.json`.
- **Uso**: los enlaces del detalle de commit se abren en el navegador y tienen menú "Open URL / Copy URL". En el menú de rama, "View Issue" abre el issue (o pide elegir si la rama casa con varios).
- **API**: **ninguna**. Es una sustitución de texto en el cliente y no consulta el estado ni el título del issue. Hay una petición abierta para ampliarlo (O-issues #313).

### 8.3 Pull Request creation

- **Qué hace**: en el menú de rama local o remota, "Create Pull Request…" abre en el navegador el formulario de *nuevo PR* del proveedor, con la rama origen y destino ya puestas.
- **Configuración** (Repository Settings Widget, asistente de dos pasos):
  1. **Provider** (Bitbucket, GitHub, GitLab o uno propio), **Source Remote** y **Destination Remote**.
  2. **Host Root URL** (p. ej. `https://github.com`), **Source Owner/Repo**, **Destination Owner/Repo**, **Destination Project ID** (solo GitLab; en blanco usa el destino por defecto que tenga GitLab configurado) y **Destination Branch** (un selector con las ramas del remoto destino, o texto libre).
  - Los valores salen de la URL del remoto, pero se pueden editar. No se consulta ninguna API para obtenerlos.
- **Plantillas** (O-wiki): variables `$1` host, `$2` y `$3` owner y repo de origen, `$4` rama de origen, `$5` y `$6` owner y repo de destino, `$7` id de proyecto de GitLab, `$8` rama de destino. Plantillas incluidas:
  - GitHub: `$1/$5/$6/compare/$8...$2:$4`
  - GitLab: `$1/$2/$3/-/merge_requests/new?merge_request[source_branch]=$4&merge_request[target_branch]=$8`
  - Bitbucket: `$1/$2/$3/pull-requests/new?source=$2/$3::$4&dest=$5/$6::$8`
  - Los proveedores propios (GitHub Enterprise, GitLab self-hosted…) se añaden con `customPullRequestProviders: [{name, templateUrl}]`.
- **API y autenticación**: **ninguna**. Solo construye la URL y la abre en el navegador. El usuario inicia sesión en el proveedor como siempre. No muestra los PRs existentes ni su estado (hay una petición abierta para enlazar ramas con su PR, O-issues #680).

## 9. Funciones propias de neo que no vienen del original

- i18n (en, zh-CN y zh-TW) con `vscode.l10n`.
- Soporte de devcontainers y entornos remotos (fuera de alcance para Ramal).
- Webview en Preact y protocolo RPC entre la extensión y la webview (v0.7 en curso). Es arquitectura, no comportamiento.
- Botón en la barra de título de Source Control y un item en la barra de estado que indica si hay repos ("watching" o activo).

## 10. Integración con VS Code que no aplica a Ramal

Lanzarse desde la barra de estado, la paleta de comandos o el título de SCM; `retainContextWhenHidden`; grupo de editor donde se abren las pestañas; abrir la vista de Source Control; terminal integrado para el rebase interactivo (en Ramal habría que abrir un terminal externo o hacer el rebase dentro de la app). El original busca git así: el último ejecutable conocido, luego `git.path`, luego `which git` en macOS y las rutas típicas más `PATH` en Windows (O-wiki *Git-Executable-Detection*). Es una buena referencia para Ramal.

## Lagunas y salvedades

- El original lleva sin publicar versiones desde 1.30.0 (sep. 2021). Su wiki *Context-Menus* está algo desfasada (no incluye View Issue, Mark as Reviewed ni Reset File), así que se ha completado con `contextMenuActionsVisibility` y las etiquetas de la UI.
- neo está en plena refactorización (hacia v0.7 y v0.8, con rediseño de la UI). El catálogo de neo es una foto de la v0.6.0 (commit `f8ed5df`). Si neo añade funciones antes de cerrar la spec, la paridad del MVP debería fijarse a esa versión.
- No se ha ejecutado ninguna de las dos extensiones. Lo descrito sale del código (neo) y de la documentación y las etiquetas de la UI (original).
