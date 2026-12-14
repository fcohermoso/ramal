# Ramal

Visor y gestor de historial git de escritorio: muestra el grafo de commits de un repositorio local y permite actuar sobre él (ramas, tags, commits, stashes).

## Lenguaje

**Grafo**:
La representación visual del historial: una fila por commit con sus líneas de ascendencia en carriles de colores.
_Avoid_: árbol, log

**Fila de cambios sin confirmar**:
La fila sintética en lo alto del grafo que representa los cambios del directorio de trabajo y del índice respecto a HEAD.
_Avoid_: working copy, uncommitted commit

**Detalle de commit**:
El panel que muestra los metadatos y los ficheros cambiados de un commit (o de la fila de cambios sin confirmar). El diff de un fichero se abre en la vista de diff.
_Avoid_: commit view, inspector

**Vista de diff**:
La vista que sustituye el contenido de la pestaña para mostrar los diffs de un commit, de la fila de cambios sin confirmar o de una comparación: lista de ficheros a la izquierda y diffs a la derecha. Esc vuelve al grafo.
_Avoid_: diff viewer, editor de diffs

**Comparación**:
El detalle entre dos commits cualesquiera: los ficheros que cambian de uno a otro.
_Avoid_: diff range, compare view

**Revisión de código**:
El seguimiento local de qué ficheros de un commit o de una comparación ya se han revisado. No publica nada en ningún proveedor.
_Avoid_: code review (cuando se refiera a PRs), review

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

## Operaciones

**Operación en curso**:
Un rebase, merge, cherry-pick o revert que git ha detenido (por conflicto o por un `edit`) y que espera Continuar, Saltar o Abortar; Ramal lo detecta por el estado de `.git`, aunque se haya empezado fuera de la app.
_Avoid_: estado de conflicto, rebase pendiente

**Lista del rebase**:
Los commits de un rebase interactivo con su orden y su acción (pick, reword, squash, fixup, drop, edit), preparada en Ramal antes de lanzar git.
_Avoid_: todo, todo list, rebase plan
