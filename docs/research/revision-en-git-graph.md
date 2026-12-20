# Revisión de código en el Git Graph original

Ticket: #127. Fecha de corte: 20 de diciembre de 2026.
Código leído: `mhutchie/vscode-git-graph`, versión 1.30.0, commit `d7f43f4` (rama `develop`) [O1]-[O9]. La wiki del proyecto no dice nada de la revisión de código [O10]. Solo se ha leído el código; no se ha ejecutado nada de él. Las líneas citadas son las de ese commit.

## Pregunta

¿Cómo funciona exactamente el seguimiento de revisión de código del Git Graph original, más allá de lo resumido en `docs/research/catalogo-funciones.md` §8.1?

- Id de revisión de un commit y de una comparación; si invertir la comparación es otra revisión; si se admiten stashes, merges y los cambios sin confirmar.
- Qué marca un fichero como revisado y cómo se identifica (ruta, renombrados).
- Si la revisión termina sola al no quedar pendientes y qué aviso da.
- Qué se guarda, cuándo se purgan las caducadas (90 días) y cuándo se escribe.
- Qué hacen los tres comandos de la paleta.
- Dónde están el botón, la negrita y el icono del último visto, y qué pasa al refrescar, al cambiar de commit o al cerrar la vista.

## Resumen

**Hechos (leídos en el código):**

- **Id de un commit:** su hash completo. **Id de una comparación:** `"<desde>-<hasta>"`, los dos hashes completos unidos por un guion, con *desde* = la fila más antigua (más abajo en el grafo) y *hasta* = la más nueva [O7] `main.ts:2664-2665`, `getCommitOrder` `main.ts:2843-2849`. Como el orden sale de las filas y no del orden en que se eligieron, **comparar A con B o B con A es la misma revisión**. El original no tiene botón para invertir la comparación.
- **Cambios sin confirmar: no.** El botón no aparece si el extremo nuevo es *Uncommitted Changes*, ni solo ni en comparación [O7] `main.ts:2520`, y el backend tampoco busca revisión en ese caso [O3] `gitGraphView.ts:250, 260`. **Stashes: sí** (id = hash del commit de stash; los ficheros son los del stash contra su base). **Merges: sí**, con los ficheros del diff contra el **primer padre** (`<hash>^`) [O4] `dataSource.ts:347-359`.
- **Un fichero se identifica por su ruta nueva** (`newFilePath`, relativa al repo, con `/`). En un renombrado cuenta solo la ruta de destino; la de origen no se guarda [O7] `getFilesInTree` `main.ts:3714-3729`, `createFileTree` `main.ts:2439`.
- **Lo marcan como revisado:** clic en el nombre (abre el diff), "View Diff", "View File at this Revision" y "Open File", tanto desde el menú como desde sus iconos, y "Mark as Reviewed" del menú. **No lo marca** "View Diff with Working File": solo lo hace último visto. "Mark as Not Reviewed" lo devuelve a pendiente. Los dos últimos llegaron en 1.30.0 (#482) [O9] y se pueden ocultar con `git-graph.contextMenuActionsVisibility` [O8].
- **Sí, termina sola.** Cuando no quedan pendientes, el backend borra la revisión [O2] `extensionState.ts:383-391` y la vista apaga el botón [O7] `main.ts:2826-2829`. **No hay ningún aviso**: ni mensaje ni diálogo.
- **Qué se guarda:** en el `workspaceState` de VS Code (por workspace, no global), clave `codeReviews`, un mapa `{ [ruta del repo]: { [id]: { lastActive, lastViewedFile, remainingFiles } } }` [O2] `extensionState.ts:12, 54-59`. `lastActive` son milisegundos Unix. **Solo se guardan los pendientes**, no los revisados. El último visto **sin revisión** no se guarda: vive en el estado de la webview y se pierde al cerrar el detalle.
- **Cuándo se escribe:** en cada cambio (empezar, marcar, desmarcar, ver un fichero, terminar) y **también al abrir** el detalle o la comparación de un commit con revisión, porque eso actualiza `lastActive` [O2] `extensionState.ts:357-366`. No hay agrupación ni retardo. Las caducadas (`lastActive` de hace más de 90 días) **se purgan solo al activar la extensión** [O5] `extension.ts:84`, `extensionState.ts:399-411`.
- **"End All Code Reviews in Workspace"** borra todo sin confirmar y muestra "Ended All Code Reviews in Workspace". **"End a specific…"** y **"Resume a specific…"** muestran la misma lista (orden por `lastActive`, la más reciente arriba). Cada entrada: etiqueta `<repo>: <hash corto>` (o `<repo>: <desde> ↔ <hasta>`), descripción con el tiempo relativo ("2 hours ago") y detalle con el asunto del commit (o los dos asuntos, cortados a 50 caracteres) [O6] `commands.ts:356-399`.
- **Retomar** abre la vista Git Graph en ese repo y abre el detalle o la comparación con la revisión cargada (negritas e icono del último visto). **No abre ningún diff.** Si el commit no está entre los cargados, muestra "Unable to resume Code Review, it could not be found in the latest N commits that were loaded in this repository." y no borra la revisión [O7] `main.ts:415-431`. Si el commit ya no existe, la lista lo muestra con el asunto `<Unknown Commit Subject>` y retomar falla igual. Las revisiones de repos que Git Graph ya no conoce **no salen en la lista**, pero siguen guardadas hasta caducar.
- **Interfaz:** el botón está en la columna de controles a la derecha del detalle, debajo de la X de cerrar; su título cambia entre "Start Code Review" y "End Code Review" y se resalta (fondo gris) mientras está activa [O7] `main.ts:2579, 3162-3170`, [O8] `main.css:340-349`. La negrita (`font-weight:700`) va en los ficheros pendientes y en las carpetas con algún pendiente, en árbol y en lista [O8] `main.css:627-629`. El icono del ojo ("Last File Viewed") va detrás del nombre y de los `+n|-n`, antes de los iconos de acción [O7] `main.ts:3592`.
- **Refrescar** no vuelve a leer la revisión: la vista reutiliza la que tiene en memoria. **Cambiar de commit** relee la del nuevo (y actualiza su `lastActive`). **Cerrar el detalle** no termina la revisión; solo pierde el último visto si no hay revisión.

**Fallos del original que conviene no copiar:**

- Terminar revisiones desde la paleta (una o todas) **no avisa a la vista abierta.** El botón sigue activo; al marcar el siguiente fichero sale "Unable to update Code Review: The Code Review could not be found." [O2] `extensionState.ts:379-381`, [O7] `main.ts:3398-3402`.
- Antes de "Mark as Reviewed" (1.30.0) un fichero binario borrado no se podía revisar (sin diff ni "Open File"). Ahora solo con el menú.
- La purga solo al arrancar la extensión: una sesión de VS Code abierta meses no purga nada.

**Recomendaciones para Ramal** (ver [Qué copiar y qué no](#qué-copiar-y-qué-no)):

- Guardar las revisiones en `RepoState` de `state.json` (ya va por repo), con la misma forma: id → último activo, último visto y pendientes. Purgar las de más de 90 días al cargar `state.json`.
- Mismo id: hash del commit o `desde-hasta` con `desde` = fila más antigua, **sin tener en cuenta ⇄**. Con ⇄, usar como ruta del fichero la del extremo nuevo para que un renombrado no cambie de identidad.
- Como el diff de Ramal muestra todos los ficheros en un solo scroll (ADR 0003), **no marcar por desplazarse**. Marcar al elegir el fichero en la lista de la vista de diff (el equivalente del clic del original), al abrirlo o verlo en su revisión, y con una casilla o acción "Revisado" explícita.
- Avisar a la vista abierta al terminar desde la paleta, y dar un aviso breve al terminar sola.

## Detalle

### Id de la revisión

| Caso | Id | Dónde |
|---|---|---|
| Un commit | `<hash>` (40 caracteres) | `main.ts:2665`; backend `gitGraphView.ts:250` (`msg.commitHash`) |
| Un stash | `<hash del commit de stash>` | mismo camino que un commit |
| Comparación | `<desde>-<hasta>`, `desde` = fila más antigua | `main.ts:2664-2665`; backend `gitGraphView.ts:260` (`msg.fromHash + '-' + msg.toHash`), con `fromHash`/`toHash` de `getCommitOrder` (`main.ts:676-685`) |
| Sin confirmar (solo o en comparación) | no hay | `main.ts:2520` (`codeReviewPossible`), `gitGraphView.ts:250, 260` |

- `getCommitOrder(hash1, hash2)` compara las posiciones en `commitLookup` (el índice de fila): el de índice mayor es `from` [O7] `main.ts:2843-2849`. No mira ascendencia ni fechas. *Inferencia:* si un cambio de orden del grafo (fecha/topológico) cambia qué fila queda debajo, el mismo par daría otro id. Entre un commit y su antecesor no pasa nunca.
- Al retomar se deshace el id con `split('-')`: `commitHash` = el segundo (el nuevo) y `compareWithHash` = el primero [O6] `commands.ts:293-299`.
- No hay comprobación de que los ficheros sigan siendo los mismos. El id solo depende de los hashes, que son inmutables, así que los ficheros de un commit no cambian. La lista de pendientes se toma al empezar.

### Qué ficheros entran

- Al empezar, la vista manda **todos** los ficheros del árbol (`getFilesInTree`, por `newFilePath`) [O7] `main.ts:2666-2673`, `3714-3729`. Entran binarios y borrados.
- Merge: los del diff contra el primer padre (`getCommitDetails` usa `commitHash^` si tiene padres) [O4] `dataSource.ts:347-359`.
- Stash: los del stash contra su base (`getStashDetails`, `dataSource.ts:371-372`), más los no seguidos si los hay.
- Al empezar se pasa también el último visto actual de la vista (`lastViewedFile`), así que el ojo sobrevive al empezar [O7] `main.ts:2672`.
- Si el backend falla al empezar: diálogo "Unable to Start Code Review" [O7] `main.ts:3384-3389`.

### Qué marca un fichero

Todas las acciones pasan por `cdvUpdateFileState(file, elem, isReviewed, fileWasViewed)` [O7] `main.ts:2791-2832`:

| Acción | `isReviewed` | `fileWasViewed` | Efecto |
|---|---|---|---|
| Clic en el nombre / "View Diff" (`triggerViewFileDiff`, `main.ts:2888-2922`) | `true` | `true` | revisado + último visto |
| "View File at this Revision" (menú o icono, `main.ts:2944-2950`) | `true` | `true` | revisado + último visto |
| "Open File" (menú o icono, `main.ts:2960-2966`) | `true` | `true` | revisado + último visto |
| "View Diff with Working File" (`main.ts:2952-2958`) | `null` | `true` | solo último visto |
| "Mark as Reviewed" (`main.ts:3069-3073`) | `true` | `false` | solo revisado |
| "Mark as Not Reviewed" (`main.ts:3074-3078`) | `false` | `false` | vuelve a pendiente (se añade al final de la lista) |
| Copiar ruta, "Reset File to this Revision" | — | — | nada |

- "Mark as Reviewed" solo sale si hay revisión y el fichero está pendiente; "Mark as Not Reviewed" solo si hay revisión y el fichero ya está revisado [O7] `main.ts:3043, 3071-3077`.
- Sin revisión, las acciones solo mueven el ojo. Con revisión, **cada** acción con `fileWasViewed` manda `updateCodeReview` aunque `isReviewed` sea `null`, para guardar el último visto [O7] `main.ts:2806-2824`.
- Al marcar, se recalculan las carpetas que llevan al fichero (`alterFileTreeFileReviewed`, `main.ts:3616-3643`) y se cambia solo la clase `pendingReview` de esos nodos (`updateFileTreeHtmlFileReviewed`, `main.ts:3689-3710`); no se repinta la lista.
- Identidad: el filtro compara cadenas exactas de `newFilePath` (`main.ts:2809`). En un renombrado `a.txt → b.txt` se guarda `b.txt`.

### Fin automático

- `updateCodeReview` en el backend: si `remainingFiles` queda vacío, borra la revisión (y el repo del mapa si no le quedan revisiones) en vez de guardarla [O2] `extensionState.ts:376-394`, `475-491`.
- En la vista: tras mandar el mensaje, si no quedan pendientes, pone `codeReview = null` y llama a `renderCodeReviewBtn()`, que quita el resaltado y cambia el título a "Start Code Review" [O7] `main.ts:2826-2829`. **No muestra mensaje.**
- Terminar con el botón: manda `endCodeReview` (sin respuesta) y pone todos los ficheros como revisados, o sea, quita las negritas [O7] `main.ts:2659-2661`, `3146-3159`; [O3] `gitGraphView.ts:382-384`.
- Un error al guardar sale como diálogo "Unable to update Code Review" [O7] `main.ts:3398-3402`.

### Qué se guarda y cuándo

```ts
// src/extensionState.ts:54-59
export interface CodeReviewData {
	lastActive: number;              // ms Unix (Date.getTime())
	lastViewedFile: string | null;   // newFilePath
	remainingFiles: string[];        // newFilePath, solo pendientes
}
export type CodeReviews = { [repo: string]: { [id: string]: CodeReviewData } };
```

- Va en `context.workspaceState` con la clave `'codeReviews'` [O2] `extensionState.ts:12, 424-434`. Es por workspace de VS Code: el mismo repo abierto en otro workspace no ve las revisiones.
- La clave de repo es la ruta del repo tal como la tiene Git Graph. Si el repo se mueve, `transferRepo` pasa sus revisiones a la ruta nueva [O2] `extensionState.ts:141-151`.
- `lastViewedFile` solo se actualiza si viene distinto de `null` [O2] `extensionState.ts:386-388`.

Momentos en que se escribe:

| Momento | Función | Toca `lastActive` |
|---|---|---|
| Empezar | `startCodeReview` (`extensionState.ts:330-338`) | sí (crea) |
| Abrir detalle o comparación con revisión | `getCodeReview` (`extensionState.ts:357-366`) | sí |
| Marcar, desmarcar o ver un fichero | `updateCodeReview` (`extensionState.ts:376-394`) | sí, si quedan pendientes |
| Terminar (botón o "End a specific…") | `endCodeReview` (`extensionState.ts:345-349`) | — (borra) |
| "End All…" | `endAllWorkspaceCodeReviews` (`extensionState.ts:416-418`) | — (vacía todo) |
| Activar la extensión | `expireOldCodeReviews` (`extensionState.ts:399-411`, llamada en `extension.ts:84`) | — (borra las de `lastActive < ahora − 7 776 000 000 ms`) |

- Cada vez se reescribe el mapa entero; no hay retardo ni agrupación.
- La purga es la única limpieza automática. Una revisión de un repo quitado de Git Graph o de un commit desaparecido queda hasta los 90 días.

### Comandos de la paleta

Registrados en `commands.ts:54-56`, títulos en `package.json:65-86` [O6] [O8].

**"Git Graph: End All Code Reviews in Workspace"** (`commands.ts:245-248`): `setCodeReviews({})` y mensaje informativo "Ended All Code Reviews in Workspace". Sin confirmación, y lo muestra aunque no hubiera ninguna.

**"Git Graph: End a specific Code Review in Workspace…"** (`commands.ts:253-276`):

1. Si no hay ninguna: error "There are no Code Reviews in progress within the current workspace."
2. Quick Pick con el texto "Select the Code Review you want to end:".
3. Al elegir: la borra y muestra "Successfully ended Code Review "<etiqueta>"."

**"Git Graph: Resume a specific Code Review in Workspace…"** (`commands.ts:281-305`):

1. Mismo error si no hay ninguna; Quick Pick con "Select the Code Review you want to resume:".
2. Al elegir: `GitGraphView.createOrShow(..., { repo, commitDetails: { commitHash: <hasta>, compareWithHash: <desde> o null } })`.
3. La vista, al terminar de cargar el repo, busca las filas de los dos commits. Si están, abre la comparación o el detalle; el backend devuelve la revisión con su último visto [O7] `main.ts:415-431`, `3226`, `3234`. Si no: "Unable to resume Code Review, it could not be found in the latest <maxCommits> commits that were loaded in this repository." No carga más commits para buscarlo.
4. Si el repo no está en Git Graph: "Unable to load the Git Graph View for the repository "<repo>". It is not currently included in Git Graph." [O7] `main.ts:187-193`. En la práctica no pasa, porque la lista los filtra.

La lista (`getCodeReviewQuickPickItems`, `commands.ts:356-399`):

- Salta los repos que Git Graph no conoce (`commands.ts:362`). Si todos están así, la lista sale vacía (el aviso de "no hay" mira el mapa crudo).
- Pide el asunto de cada hash con `git log --format=%s -n 1 <hash> --` [O4] `dataSource.ts:461-465`. Si falla (commit desaparecido): `<Unknown Commit Subject>`.
- Orden: `lastActive` descendente.
- `label`: `<nombre del repo>: <hash corto desde>` y, si es comparación, ` ↔ <hash corto hasta>`. El nombre es el personalizado del repo o el de la carpeta.
- `description`: tiempo relativo de `lastActive`.
- `detail`: asunto del commit, o `<asunto desde, 50> ↔ <asunto hasta, 50>`.

### Interfaz y ciclo de vida en la vista

- **Botón** `#cdvCodeReview` en `#cdvControls`, después de la X (`#cdvClose`) y antes de los botones de árbol/lista y del diff externo [O7] `main.ts:2578-2582`. Icono `SVG_ICONS.review`. Clase `active` (fondo `rgba(128,128,128,0.25)`) mientras hay revisión; título "Start Code Review" / "End Code Review" [O7] `main.ts:3162-3170`, [O8] `main.css:340-349`. No aparece mientras el detalle carga ni para sin confirmar.
- **Negrita:** clase `pendingReview` en `.fileTreeFile` y `.fileTreeFolder` → `font-weight:700` en el nombre [O8] `main.css:627-629`. La carpeta está en negrita si tiene algún pendiente dentro (`calcFileTreeFoldersReviewed`, `main.ts:3658-3668`). Sin revisión, todo cuenta como revisado: nada en negrita.
- **Ojo:** `<span id="cdvLastFileViewed" title="Last File Viewed">` con `SVG_ICONS.eyeOpen`, detrás del nombre y de `(+n|-n)`, antes de los iconos de acción; cursor `help` [O7] `main.ts:3592`, `2795-2803`, [O8] `main.css:558-561`. Hay uno solo (va por `id`).
- **Refrescar:** al recargar los commits, si el detalle sigue abierto, se repinta con `expandedCommit.codeReview` y `lastViewedFile` en memoria (`refresh = true`); no se pide la revisión otra vez. Solo se vuelve a pedir si el extremo es sin confirmar, que no tiene revisión [O7] `main.ts:890-918`. Con `refresh = true` el último visto no se pisa (`main.ts:2407-2409`, `2500-2502`).
- **Cambiar de commit:** se pide el detalle del nuevo y el backend devuelve su revisión, si hay, y actualiza su `lastActive`. El último visto pasa a ser el guardado de esa revisión, o ninguno.
- **Cerrar el detalle:** `closeCommitDetails` pone `expandedCommit = null` [O7] `main.ts:2363-2381`. La revisión sigue guardada; el último visto sin revisión se pierde.
- **Cerrar u ocultar la pestaña:** la webview guarda `expandedCommit` (con revisión y ojo) en su estado (`vscode.setState`) y lo restaura al volver a mostrarse [O7] `main.ts:120-126`. Al cerrar el panel del todo, ese estado se pierde y solo queda lo de `workspaceState`.

## Qué copiar y qué no

**Copiar tal cual:**

- El modelo: lista de **pendientes** por id, último activo y último visto. Es pequeño y basta.
- Id = hash completo, o `desde-hasta` con `desde` = fila más antigua. Encaja con `compare::ends` de Ramal, que ya decide `older`/`newer` por fila (`crates/ramal-core/src/compare.rs:31-50`).
- Sin revisión para los cambios sin confirmar; sí para stashes y merges (Ramal ya compara un merge con su primer padre, `crates/ramal-git/tests/detail.rs:89`).
- Fin automático al no quedar pendientes.
- Caducidad de 90 días por `last_active`.
- Los tres comandos y la lista ordenada por actividad, con etiqueta `repo: hash` / `hash ↔ hash` y asuntos.

**Adaptar a Ramal:**

- **Dónde se guarda.** En `RepoState` de `state.json` (`crates/ramal-core/src/state.rs:68-98`), que ya va por `repo_key`. Algo como `reviews: BTreeMap<String, Review>` con `last_active` (segundos Unix bastan), `last_viewed: Option<String>` y `remaining: Vec<String>`. No hace falta el nivel de repo del original. Purgar al cargar `state.json`, no solo una vez por sesión larga; si Ramal queda abierto días, purgar también al abrir el repo.
- **⇄ (comparación invertida).** El original no la tiene. Ramal sí (`ends(…, reversed)`). Propuesta: misma revisión con o sin ⇄ (id siempre `older-newer`). Los ficheros son los mismos, pero en un renombrado la ruta nueva pasa a ser la vieja. Por eso conviene identificar el fichero **siempre por su ruta en el extremo nuevo** (sin ⇄), aunque la vista lo muestre al revés.
- **Qué marca un fichero.** En Ramal el diff muestra todos los ficheros en un solo scroll (ADR 0003), así que "abrir el diff" no es por fichero. Desplazarse por un fichero no debe marcarlo: sería implícito y marcaría ficheros que solo se han pasado. Propuesta:
  - Elegir un fichero en la lista de la vista de diff (salta a él) = el clic del original: revisado + último visto.
  - "Abrir fichero" y "Ver fichero en esta revisión": revisado + último visto, como el original.
  - "Diff con el fichero de trabajo": solo último visto.
  - "Marcar como revisado / no revisado" en el menú del fichero, tanto en el detalle como en la vista de diff. Una casilla "Revisado" en la cabecera de cada fichero del scroll (al estilo de "Viewed" de GitHub) encaja bien con el scroll único.
- **Negrita y ojo.** En la lista de ficheros del detalle en línea y en la lista de la vista de diff. Carpetas en negrita si tienen pendientes.
- **Escritura.** El original escribe en cada clic. En Ramal basta con escribir `state.json` como ya lo haga para el resto del estado; si escribe en cada cambio, no hace falta más.

**No copiar:**

- Terminar desde la paleta sin avisar a la vista abierta. En Ramal la vista debe leer el mismo estado y apagar el botón al momento.
- El silencio al terminar sola. Un aviso breve ("Revisión terminada: no quedan ficheros") ayuda a entender por qué se apaga el botón.
- Retomar que falla si el commit no está entre los cargados. Ramal puede cargar hasta encontrarlo (o ir al commit como hace "ir a commit"), y si el commit ya no existe, ofrecer terminar la revisión.
- Guardar revisiones de repos o commits que ya no existen sin enseñarlas. La lista debería mostrarlas (marcadas) para poder terminarlas.
- "End All" sin confirmación: en Ramal, pedir confirmación si hay más de una.

## Fuentes

- [O1] Git Graph, commit `d7f43f429a9e024e896bac9fc65fdc530935c812` (versión 1.30.0 en `package.json:4`): https://github.com/mhutchie/vscode-git-graph/tree/d7f43f429a9e024e896bac9fc65fdc530935c812
- [O2] `src/extensionState.ts` (`CODE_REVIEWS` 12; `CodeReviewData`/`CodeReviews` 54-59; `transferRepo` 141-151; `startCodeReview` 330-338; `endCodeReview` 345-349; `getCodeReview` 357-366; `updateCodeReview` 376-394; `expireOldCodeReviews` 399-411; `endAllWorkspaceCodeReviews` 416-418; `getCodeReviews`/`setCodeReviews` 424-434; `removeCodeReview`/`removeCodeReviewRepoIfEmpty` 475-491): https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/src/extensionState.ts
- [O3] `src/gitGraphView.ts` (`commitDetails` 250, `compareCommits` 260, `endCodeReview` 382-384, `startCodeReview` 581-588, `updateCodeReview` 597-602): https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/src/gitGraphView.ts
- [O4] `src/dataSource.ts` (`getCommitDetails` contra `<hash>^` 347-359; `getStashDetails` 371-372; `getCommitSubject` 461-465): https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/src/dataSource.ts
- [O5] `src/extension.ts` (`expireOldCodeReviews()` en la activación, 84): https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/src/extension.ts
- [O6] `src/commands.ts` (registro 54-56; `endAllWorkspaceCodeReviews` 245-248; `endSpecificWorkspaceCodeReview` 253-276; `resumeWorkspaceCodeReview` 281-305; `getCodeReviewQuickPickItems` 356-399): https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/src/commands.ts
- [O7] `web/main.ts` (restaurar estado 120-126; `loadViewTo` 187-193 y 415-431; refresco 890-918; `requestCommitComparison` 676-685; `closeCommitDetails` 2363-2381; `showCommitDetails` 2390-2414; `createFileTree` 2417-2443; `showCommitComparison` 2490-2510; `codeReviewPossible` 2520; controles 2578-2582; botón 2653-2676; `cdvUpdateFileState` 2791-2832; `getCommitOrder` 2843-2849; acciones de fichero 2888-2966; menú 3036-3100; `startCodeReview`/`endCodeReview`/`renderCodeReviewBtn` 3141-3170; mensajes 3226, 3234, 3384-3402; HTML del fichero y ojo 3582-3600; recálculo de carpetas 3616-3710; `getFilesInTree` 3714-3729) y `web/global.d.ts` (`ExpandedCommit.codeReview`/`lastViewedFile` 34-35; `reviewed` 77, 92): https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/web/main.ts
- [O8] `web/styles/main.css` (`.cdvControlBtn.active` 340-349; `#cdvLastFileViewed` 558-561; `.pendingReview` 627-629) y `package.json` (comandos 65-86; `contextMenuActionsVisibility.commitDetailsViewFile.markAsReviewed`/`markAsNotReviewed` 266-272): https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/package.json
- [O9] `CHANGELOG.md` (1.30.0 #482 Mark as Reviewed; 1.22.0 #231 Resume y #253 End specific; 1.14.0 #122 Code Review, "last file viewed… only remembered while the view is open, or until a Code Review is finished") y `README.md:31-34, 153-157`: https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/CHANGELOG.md
- [O10] Wiki de Git Graph (sin páginas sobre revisión de código): https://github.com/mhutchie/vscode-git-graph/wiki
- Ramal: `docs/research/catalogo-funciones.md` §8.1, `docs/adr/0003-visor-de-diff-con-el-componente-de-gpui-kit.md`, `crates/ramal-core/src/state.rs`, `crates/ramal-core/src/compare.rs`.
