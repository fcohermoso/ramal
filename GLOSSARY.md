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
El panel que muestra los metadatos, los ficheros cambiados y su diff de un commit (o de la fila de cambios sin confirmar).
_Avoid_: commit view, inspector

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
