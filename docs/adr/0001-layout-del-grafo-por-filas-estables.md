# El layout del grafo es por filas estables, no una copia exacta de neo

El MVP iguala a neo-git-graph v0.6.0, pero el grafo **no** reproduce exactamente sus posiciones. El layout de neo recalcula todo el grafo en cada "cargar más" y mueve filas ya visibles: en 77 de 77 ampliaciones medidas sobre git/git cambiaron carriles o colores. Eso es incompatible con la carga automática al hacer scroll y con el objetivo de más de 100.000 commits. Por eso el layout de producción se calcula fila a fila, al estilo de `git log --graph`: una fila depende solo de las anteriores y no cambia al añadir commits. Conserva las convenciones visuales de neo (primer padre recto, paleta de 12 colores, fila de cambios sin confirmar en gris). El port exacto de neo (MIT) se mantiene solo como oráculo en los tests.

## Consequences

- Por la misma razón, un repo grande sin commit-graph espera a `--date-order` en lugar de pintar en el orden por defecto de git y reordenar después.
- El límite de anchura (cortar líneas largas con flechas) usa una ventana de anticipación fija para no romper la estabilidad.

Ver [Algoritmo de layout del grafo](https://github.com/fcohermoso/ramal/issues/5) y [Comportamiento del grafo](https://github.com/fcohermoso/ramal/issues/11).
