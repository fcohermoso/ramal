# Ramal

Cliente git de escritorio centrado en el historial: muestra el grafo de commits de un repositorio local, permite actuar sobre él (ramas, tags, commits, stashes) y crear commits con los cambios del directorio de trabajo.

## Lenguaje

**Grafo**:
La representación visual del historial: una fila por commit con sus líneas de ascendencia en carriles de colores.
_Avoid_: árbol, log

**Fila de cambios sin commit**:
La fila sintética en lo alto del grafo que representa los cambios del directorio de trabajo y del índice respecto a HEAD.
_Avoid_: working copy, uncommitted commit

**Panel de cambios**:
El panel a la izquierda del grafo que lista los ficheros con cambios sin commit y desde el que se hace stage y commit. Convive con la fila de cambios sin commit.
_Avoid_: columna (reservada para las del grafo), sidebar, working copy

**Detalle de commit**:
El panel que muestra los metadatos y los ficheros cambiados de un commit (o de la fila de cambios sin commit). Se abre en línea, bajo su fila, o anclado abajo, siguiendo a la fila seleccionada. El diff de un fichero se abre en la vista de diff.
_Avoid_: commit view, inspector

**Estado de firma**:
Lo que el detalle de commit dice de la firma GPG, X.509 o SSH de un commit: verificada, caducada, revocada, no válida o firmado sin verificar (con el motivo).
_Avoid_: firma (por el resultado de verificarla), signature status

**Vista de diff**:
La vista que ocupa el sitio del grafo para mostrar los diffs de un commit, de la fila de cambios sin commit o de una comparación: lista de ficheros a la izquierda y diffs a la derecha. Con los cambios sin commit, el panel de cambios hace de lista. Esc vuelve al grafo.
_Avoid_: diff viewer, editor de diffs

**Comparación**:
El detalle entre dos commits cualesquiera (o un commit y la fila de cambios sin commit): los ficheros que cambian del más antiguo al más nuevo, sin pasar por su merge-base.
_Avoid_: diff range, compare view

**Revisión de código**:
El seguimiento local de qué ficheros de un commit, de un stash o de una comparación ya se han revisado. Se empieza y se termina a mano y termina sola cuando no quedan ficheros pendientes. No publica nada en ningún proveedor.
_Avoid_: code review (cuando se refiera a PRs), review

**Fichero pendiente**:
Un fichero de una revisión de código que aún no se ha marcado como revisado. Sale en negrita, igual que las carpetas que contienen alguno.
_Avoid_: unreviewed, sin leer

**Último visto**:
El último fichero de una revisión de código que se pulsó, se abrió o se marcó. Lleva un ojo detrás del nombre.
_Avoid_: fichero actual (fuera de la vista de diff), last viewed

## Alcance

**Paridad de referencia**:
El comportamiento de neo-git-graph v0.6.0 (commit `f8ed5df`), que el MVP reproduce.
_Avoid_: paridad con neo (sin versión)

**Fase**:
Un bloque de funciones posterior al MVP, numerado y entregable por separado.
_Avoid_: release, milestone

## Grafo

**Carril**:
Una columna vertical del grafo que sigue la ascendencia de una rama visual.
_Avoid_: lane, columna (en el grafo), track

**Filas estables**:
Propiedad del layout por la que una fila ya mostrada no cambia de posición ni de color al cargar más commits.
_Avoid_: prefix-stable, layout incremental

**Padre no cargado**:
Un padre de un commit visible que aún no está entre los commits cargados; se distingue de una raíz, que no tiene padres.
_Avoid_: padre truncado, padre fuera de ventana

**Etiqueta combinada**:
Una sola etiqueta para una rama local y su upstream cuando apuntan al mismo commit.
_Avoid_: etiqueta fusionada, merged label

**Filtro de ramas**:
Las ramas y patrones cuyos commits muestra el grafo; sin ninguno, todas.
_Avoid_: branch filter, selector de rama

**Patrón de ramas**:
Un glob guardado en el repo (`release/*`) que el filtro de ramas resuelve, en cada carga, contra los nombres cortos de las ramas locales y remotas.
_Avoid_: glob, máscara

**First parent**:
Modo del grafo que de cada merge sigue solo el primer padre, de modo que solo se ve la línea principal de cada rama.
_Avoid_: primer padre (como nombre del modo), línea principal

## Navegación

**Buscador**:
La barra que busca entre los commits del grafo por asunto, fecha, autor, hash, ramas, tags y stashes, y salta de una coincidencia a otra.
_Avoid_: find widget, búsqueda

**Paleta de comandos**:
La lista filtrable con la que se lanza por su nombre cualquier comando de Ramal sin pasar por menús.
_Avoid_: command palette, lanzador

## Operaciones

**Acción**:
Una escritura que Ramal lanza sobre un repo con git (checkout, merge, push…). Cada repo ejecuta una sola a la vez.
_Avoid_: operación (reservada para la operación en curso), comando, tarea

**Acción de red**:
Una acción que habla con un remoto (fetch, pull, push, borrar rama remota, prune de un remoto). Muestra su progreso y se puede cancelar.
_Avoid_: operación de red, sincronización

**Staged**:
Los cambios que están en el índice y que entrarán en el próximo commit. Ponerlos ahí es hacer *stage*; sacarlos, *unstage*.
_Avoid_: preparados, preparar, índice (en la interfaz)

**Changes**:
En el panel de cambios, los cambios de ficheros con seguimiento que aún no están staged. Un fichero cambiado después de su stage está en Staged y en Changes a la vez.
_Avoid_: sin preparar, unstaged

**Untracked**:
Los ficheros que git aún no sigue.
_Avoid_: sin seguimiento, no seguidos

**Discard**:
Perder los cambios de un fichero que no están staged; lo staged se conserva.
_Avoid_: descartar, revertir

**Amend**:
Rehacer el último commit con lo que está staged y, si se quiere, otro mensaje.
_Avoid_: enmendar, corregir

**Stash**:
Cambios sin commit guardados aparte con un mensaje, para recuperarlos más tarde. En el grafo es un vértice cuadrado unido solo a su commit base.
_Avoid_: alijo, cambios guardados, shelve

**Commit base** (de un stash):
El commit en el que estaba HEAD cuando se creó el stash; sus cambios se miden respecto a él.
_Avoid_: padre del stash, origen

**Upstream**:
La rama remota que sigue una rama local; es contra la que actúan Pull y Push de la barra.
_Avoid_: tracking branch, rama de seguimiento, rama remota (cuando se habla de la que sigue una local)

**Fetch periódico**:
El fetch que Ramal lanza solo, cada cierto tiempo, en la pestaña activa con la ventana enfocada. Es silencioso y cede ante cualquier acción del usuario.
_Avoid_: auto-fetch, fetch en segundo plano

**Operación en curso**:
Un rebase, `git am`, merge, squash, cherry-pick o revert que se ha quedado a medias (por un conflicto, por un `edit` o porque se pidió sin commit) y que espera Continuar, Saltar o Abortar; Ramal lo detecta por el estado de `.git`, aunque se haya empezado fuera de la app.
_Avoid_: estado de conflicto, rebase pendiente

**Lista del rebase**:
Los commits de un rebase interactivo con su orden y su acción (pick, reword, squash, fixup, drop, edit), preparada en Ramal antes de lanzar git.
_Avoid_: todo, todo list, rebase plan

**Drop**:
Quitar un commit de la historia de una rama, reescribiendo los commits posteriores.
_Avoid_: borrar commit, eliminar commit

**Squash**:
Juntar los cambios de varios commits en un único commit nuevo.
_Avoid_: aplastar, combinar

## Configuración e integraciones

**Ajustes del repo**:
El diálogo con la configuración de un repo: nombre visible, opciones de vista, identidad, remotos, enlazado de issues, pull requests y configuración compartida. Lo global va en Preferencias.
_Avoid_: repository settings, configuración del repo (por el `.git/config`), propiedades

**Nombre visible**:
El nombre con que Ramal muestra un repo en la pestaña, en los recientes y en el título de la ventana. Vacío, es el nombre de la carpeta.
_Avoid_: alias, display name, nombre del repo (por la carpeta)

**Enlazado de issues**:
La regex con grupos y la URL con `$1..$n` que convierten los números de issue de los mensajes en enlaces y dan "Ver issue" en el menú de rama. Solo construye URLs; no consulta al proveedor.
_Avoid_: issue linking, integración con el tracker

**Proveedor de PR**:
El servicio cuya página de nuevo pull request abre "Crear pull request…": GitHub, GitLab, Bitbucket o uno propio, definido por un nombre y una plantilla de URL con `$1..$8`.
_Avoid_: forge, host (por el host de la URL), integración

**Configuración compartida**:
El fichero `.ramal.toml` de la raíz del repo, commiteable, con el enlazado de issues y los pull requests del equipo. Sin él, hace su papel `.vscode/vscode-git-graph.json` del Git Graph original, solo de lectura.
_Avoid_: config del repo, fichero exportado, importación

**Capa de configuración**:
Cada sitio del que puede salir una integración, de más a menos prioridad: lo local del repo, la configuración compartida y lo global. Cada integración toma entera la primera capa que la tiene.
_Avoid_: nivel (reservado para local y global de git), override, scope

## Distribución

**Canal**:
Por dónde se instaló una copia de Ramal y, por tanto, quién la actualiza: GitHub (el instalador NSIS, con el actualizador de Ramal) o la Microsoft Store (el MSIX, que actualiza la Store). Ramal lo sabe al arrancar, por la identidad de paquete del proceso.
_Avoid_: edición, sabor, build

**Copia NSIS**:
Ramal instalado con el instalador de GitHub en `%LOCALAPPDATA%\Ramal`. Guarda sus datos en `%APPDATA%\Ramal` y se actualiza con el actualizador de Ramal.
_Avoid_: versión de escritorio, versión clásica

**Copia de la Store**:
Ramal instalado desde la Microsoft Store (o cualquier copia con identidad de paquete). Guarda sus datos en la carpeta del paquete, tiene su propia instancia única y no tiene actualizador.
_Avoid_: versión MSIX, app de la Store (por la ficha)

**Manifiesto de actualización**:
El `latest.json` firmado de la última release estable, que dice qué versión hay, de dónde se baja su instalador y su firma.
_Avoid_: feed, appcast, latest
