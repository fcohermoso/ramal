# Algoritmo de layout del grafo de neo-git-graph y su portabilidad a Rust

Ticket: #5 (mapa #1). Bloquea a #7. Fecha de corte: 14 de diciembre de 2026.
Código analizado: `asispts/neo-git-graph` en el commit `f8ed5df` (8-9-2026), licencia MIT [N0].

## Pregunta

¿Cómo calcula neo-git-graph la disposición del grafo (asignación de carriles/columnas, colores, ramas que se cruzan, commits sin confirmar) y cómo se comporta con la carga incremental (añadir commits al final sin recalcular todo)? Documenta el algoritmo a partir del código fuente MIT de neo, su complejidad y qué haría falta para portarlo a Rust como módulo puro y testeable.

## Resumen

- **El layout es una única función pura y pequeña:** `computeGraphLayout(commits, head) → { branches, vertices, lanes }`, en `src/webview/graph/layout.ts` (202 líneas) más `utils.ts`, `vertex.ts` y `branchColours.ts` [N1–N4]. No depende del DOM ni de VS Code. Recibe la lista de commits en el orden de `git log --date-order` y devuelve coordenadas de rejilla (carril, fila), no píxeles. Portarla a Rust es directo (unas 300 líneas).
- **Idea central:** recorre las filas de arriba abajo y busca el primer commit con trabajo pendiente. Desde ahí "camina" hacia abajo siguiendo primeros padres. Cada caminata es una *rama visual* que reserva un color y ocupa un carril en cada fila que cruza. Las aristas de merge hacia un padre que ya tiene rama se trazan aparte (`traceMerge`). El carril de cada línea en cada fila es simplemente el primer hueco libre de esa fila (`nextX`).
- **No es incremental.** neo recalcula el layout completo cada vez que cambia la lista (`useMemo` sobre `commits`), y "Cargar más" vuelve a pedir `git log --max-count=N+75` entero [N5][N6]. Además, **el resultado no es estable por prefijo**: medido sobre git/git, en 77 de 77 ampliaciones de 75 commits cambiaron carril o color filas ya visibles, a veces desde la fila 108 (ver [Medidas](#medidas)).
- **Complejidad:** O(n·T + S). T es el número de caminatas y S el número de segmentos (uno por fila cruzada por cada rama). El término n·T viene de `findStart`, que reescanea desde la fila 0. En git/git completo (86.643 commits, `--all --date-order`) tarda unos 7,7 s en Node 26 y genera 10,6 millones de segmentos y 282 carriles. Con un cursor monótono en `findStart` (salida idéntica, verificada) baja a unos 3,3 s. El resto es O(S) más presión del GC.
- **Para Ramal (100k+ commits con carga incremental), portar neo tal cual no basta.** Recomendación: un módulo Rust puro con dos implementaciones detrás del mismo tipo de salida. La primera, `neo_compat`, es un port fiel con el cursor y datos planos; sirve de oráculo de paridad visual. La segunda, `streaming`, es un algoritmo por filas estilo `git log --graph`, estable por prefijo y apto para append. Elegir cuál usar es una pregunta nueva para el mapa.

## El algoritmo paso a paso

Referencias de línea al commit `f8ed5df` de `src/webview/graph/` [N1–N4].

### Entrada

`GitCommitNode[]` en orden `git log --date-order` (hijos siempre antes que padres) y el hash de `HEAD` [N6]. Si hay cambios sin confirmar, el backend inserta en la posición 0 un commit sintético con hash `"*"` y padre `HEAD` (`loadCommits.ts` L141–160) [N6].

### Estructuras de trabajo (`types.ts` L50–73)

- `Vertex` por fila: `y` (fila), `parents` (punteros a otros `Vertex`), `nextParent` (cuántos padres ya se trazaron), `branch` (la primera rama que lo alcanza), `x` (su carril), `nextX` (primer carril libre de esa fila), `connections[x]` (qué rama y hacia qué padre va la línea que ocupa el carril `x` en esa fila), `isCommitted` e `isCurrent`.
- `Branch`: `colour`, `lines: GraphLine[]` y `uncommitted` (cuántas líneas iniciales pertenecen a la fila sin confirmar).
- `GraphLine`: `p1`, `p2` (puntos de rejilla), `isCommitted` y `lockedFirst` (si el codo del cambio de carril va al principio o al final del segmento).

**Propiedad clave:** cada `GraphLine` une siempre la fila `i` con la fila `i+1`. Una rama larga es una cadena de segmentos de una fila de alto. Eso facilita virtualizar el dibujo (ver diseño Rust).

### 1. `buildVertices` (L38–63)

Crea un `Vertex` por commit y un `Map hash → índice`, y resuelve los padres a punteros. **Un padre que no está en la lista se descarta sin dejar rastro.** Esto ocurre cuando el padre queda fuera de la ventana cargada, en clones *shallow* o en commits raíz (el backend parsea `%P` vacío como `[""]`). Si la fila 0 es `"*"`, se marca `isCommitted=false, isCurrent=true`. Si no, se marca `isCurrent` en el commit de `HEAD`.

### 2. Bucle principal (`computeGraphLayout`, L170–202)

```
startAt = findStart()          // primera fila con padre pendiente o sin rama
mientras startAt != -1:
    v = vertices[startAt]; p = siguiente padre pendiente de v
    si v tiene >1 padre, v ya tiene rama y p ya tiene rama:  traceMerge(startAt)
    si no:                                                    branches.push(traceBranch(startAt))
    startAt = findStart()
lanes = max(nextX) de todas las filas
```

`findStart` (L65–67) es un `findIndex` desde la fila 0 en cada iteración.

### 3. `traceBranch`: una rama visual (L101–143)

1. Reclama un color con `colours.claim(startAt)` (ver paso 5).
2. Punto de partida: si `v` aún no tiene rama, el primer hueco libre de su fila (`nextPointOf`, es decir, `x = nextX`). Si ya la tiene, su propio punto (`pointOf`). `joinBranch` asigna la rama al vértice solo si no tenía ninguna ("el primero que llega se lo queda", `utils.ts` L69–75).
3. Para cada fila `i` desde `startAt+1`:
   - Si la fila `i` es el padre esperado y ya tiene rama, la línea termina en su punto. Si no, termina en el primer hueco libre de esa fila (`nextPointOf`).
   - Añade el segmento `(lastPoint → curPoint)` con `lockedFirst = lastPoint.x < curPoint.x`.
   - `takePoint` reserva el hueco: si `x == nextX`, hace `nextX++` y anota `connections[x]` (`utils.ts` L56–67).
   - Si la fila es el padre: avanza `v.nextParent`, une el padre a la rama, y sigue desde el padre por **su** primer padre pendiente. Si el padre ya estaba en otra rama, la caminata termina (se ha unido a ella).
4. Si nunca encuentra al padre (raíz, o padre no cargado), **la línea sigue hasta la última fila**.
5. `colours.release(colour, i)` libera el color a partir de la fila donde acabó.

### 4. `traceMerge`: arista de merge entre ramas existentes (L69–99)

Se usa cuando el commit y su padre pendiente ya tienen rama. La línea se **añade a la rama del padre** (hereda su color, no reclama uno nuevo). Baja fila a fila: en cada fila intermedia busca con `connectionTo` un carril que ya vaya hacia ese mismo padre por esa misma rama. Si lo encuentra, se funde con él y termina (así varias aristas que convergen comparten carril). Si no, ocupa el primer hueco libre. `nextParent++` se hace siempre, aunque no se llegue al padre, para que `findStart` no se quede en bucle (comentario L96–97).

### 5. Colores (`branchColours.ts`)

`takenUntil[c]` guarda la fila hasta la que el color `c` está ocupado. `claim(startAt)` devuelve el primer color cuyo `takenUntil < startAt`; si no hay ninguno, crea un índice nuevo. `release` fija el final. El índice se pinta con `palette[i % palette.length]`; la paleta por defecto tiene 6 colores (`config.ts` L12–13) [N7]. Es una asignación voraz por intervalos: colores estables dentro de un layout, pero dependientes del orden de las caminatas.

### 6. Salida y dibujo

`toGraphBranch` marca como `isCommitted=false` las `uncommitted` primeras líneas de cada rama. `toGraphVertex` da `(x, y, colour, isCommitted, isCurrent)`. `strokes.ts` convierte a píxeles (`LANE_WIDTH=16`, `ROW_HEIGHT=24`), funde los tramos verticales consecutivos, corta la rama en varios `path` cuando cambia entre confirmado y sin confirmar (gris `#808080`), y dibuja curvas Bézier (`rounded`) o codos (`angular`) según `lockedFirst`. También estira el grafo bajo el panel de detalles abierto (`placeLine`) [N8]. `CommitGraph.tsx` pinta **un único `<svg>` con todas las filas**, sin virtualizar [N9].

## Casos límite (verificados ejecutando el código)

Ejecuté el `layout.ts` original (solo se cambiaron los `import`) con Node 26 sobre casos sintéticos.

| Caso | Comportamiento de neo |
|---|---|
| **Merge normal** (2 padres) | El primer padre continúa el carril de la rama. El segundo padre: si aún no tiene rama, `traceBranch` crea una rama nueva con color nuevo que baja hasta él. Si ya la tiene, `traceMerge` dibuja la arista con el color de la rama del padre, reutilizando un carril que ya vaya hacia él. |
| **Octopus** (`M → A,B,C`) | Cada padre extra es una iteración más del bucle sobre la misma fila (`nextParent` 0, 1, 2). Resultado: 3 ramas y 3 carriles, con A en el carril 0, B en el 1 y C en el 2, que confluyen en la raíz. No hay tratamiento especial. En git/git hay 38 octopus y se dibujan sin errores. |
| **Cambios sin confirmar** | Fila 0 sintética `"*"` con padre `HEAD`, círculo hueco y color gris. Las líneas desde esa fila hasta el commit `HEAD` salen grises, **incluidas las filas intermedias** si `HEAD` no es el commit más reciente (caso verificado: `* → H` cruzando la fila de otro commit F). Solo aparece si `HEAD` está dentro de la ventana cargada y `git status` tiene ficheros. |
| **Stashes** | **neo no los muestra.** No hay ninguna referencia a "stash" en `src/` fuera de `old-extension/`, y `git log` no incluye `refs/stash`. Si Ramal los quiere, es funcionalidad nueva; no se debe tomar de vscode-git-graph posterior a 2019 por su licencia. Un stash es un commit con padres `[base, índice, (untracked)]`. Lo natural es tratarlo como vértice con solo el primer padre visible. |
| **Padre fuera de la ventana** (primer padre) | `parents` queda vacío y la línea se prolonga hasta la última fila cargada (indica "sigue abajo"). |
| **Padre fuera de la ventana** (segundo padre de un merge) | **Se pierde la arista**: el merge se dibuja como un commit normal. Al cargar más, la arista aparece y reordena carriles. Es la causa principal de la inestabilidad por prefijo. |
| **Raíz huérfana a mitad de lista** (p. ej. rama `todo` o `gh-pages`) | Indistinguible del caso anterior: **su línea baja hasta el final** aunque no tenga padre (verificado). Es un defecto visual menor. |
| **Orden no topológico** | Si un padre apareciera antes que su hijo, la caminata nunca lo encuentra y la línea baja hasta el final. `--date-order` lo evita. |
| **Ancho** | No hay límite de carriles ni compactación: git/git con `--all --date-order` llega a 145 carriles en los primeros 1.000 commits y a 282 en total. gitk, en cambio, corta las líneas largas con flechas (`uparrowlen`/`downarrowlen`/`maxwidth` en `layoutrows`) [G2]. |

## Comportamiento con carga incremental

- **Cómo lo hace neo:** `initialLoadCommits=300` y `loadMoreCommits=75` [N7]. "Cargar más" sube `maxCommits` y relanza `git log --max-count=maxCommits+1` **desde cero** [N5][N6]. El webview reemplaza `commitList` y `useMemo` recalcula `computeGraphLayout` sobre toda la lista [N9]. No hay append.
- **¿Se podría hacer append con este algoritmo?** No sin cambiar la salida. El layout de una fila depende de commits que todavía no se han cargado, porque cada caminata mira hacia abajo hasta encontrar a su padre. Al añadir commits pasan tres cosas. Aristas de merge antes descartadas pasan a existir y ocupan huecos (`nextX`) en filas intermedias. Líneas que antes bajaban hasta el final ahora acaban antes y liberan colores antes. Y `traceMerge` sustituye a `traceBranch`, con otro color. Como los carriles se asignan por orden de llegada, todo lo que se procesa después se desplaza.
- **Medido:** ver la tabla siguiente. En todas las ampliaciones hubo filas ya visibles que cambiaron. El usuario vería el grafo "saltar" al hacer scroll si se recalculara al vuelo.
- **Contraste:** el `graph.c` de git (GPLv2; solo se cita el concepto) es *streaming*: mantiene el estado de columnas "antes" y "después" de cada commit y lo actualiza commit a commit en `graph_update` [G1]. La fila `i` depende solo de los commits `0..i` y es estable por prefijo por construcción. gitk calcula el layout por rangos de filas bajo demanda (`layoutrows row endrow`, `layoutmore`) [G2]. Ese es el modelo que necesita Ramal para 100k+ con scroll fluido.

## Medidas

Método: copia de `layout.ts`, `utils.ts`, `vertex.ts`, `branchColours.ts` y `types.ts` con solo los `import` reescritos, ejecutada con Node 26.13 sobre la salida de `git log --all --date-order --format="%H %P"` de git/git (86.643 commits, 38 octopus; clon *bare* `--filter=blob:none`, `master` en `effcdde`). Windows 11. Son tiempos de pared orientativos con variación de ±30 % entre ejecuciones.

| n | tiempo | ramas | segmentos | carriles |
|---|---|---|---|---|
| 1.000 | 29 ms | 207 | 107.481 | 145 |
| 10.000 | 0,5 s | 2.003 | 1,2 M | 209 |
| 20.000 | 0,7–1,3 s | 3.981 | 2,4 M | 209 |
| 40.000 | 4,6 s | 7.768 | 5,5 M | 239 |
| 86.643 | 7,6–7,9 s (17 s en la primera ejecución) | 13.614 | 10,6 M | 282 |

- **Perfil a 86k:** `findStart` + `nextParentOf` ≈ 60 % del tiempo, GC ≈ 17 %, `takePoint` ≈ 6 %.
- **Con un cursor monótono en `findStart`:** 3,0–3,6 s, con salida idéntica (comparada en n=20.000). Es válido porque ninguna operación "reabre" una fila anterior a `startAt`.
- **Estabilidad por prefijo** (layout(n) frente a layout(n+75), n = 300…6.000): inestable en 77/77 casos. Primera fila distinta: típicamente la 108, a veces la 622 o la 655. Con n=300, 101 filas cambian de carril y 95 de color.
- Los ~120 segmentos por fila se deben a que git/git es un repo extremo (muchos *topic branches* en `--date-order`). En repos lineales S ≈ n.

## Complejidad

- `buildVertices`: O(n + E), con E = número de aristas padre.
- Bucle principal: T = ramas + aristas de merge trazadas. Cada `findStart` cuesta O(n), así que en total es **O(n·T)**. En el peor caso es cuadrático; con cursor baja a O(n).
- Caminatas: cada fila cruzada crea un segmento y reserva un hueco. Total **O(S)**, con S = Σ carriles activos por fila ≈ n·W̄. `connectionTo` es O(W) por fila en `traceMerge` y `claim` es O(colores).
- Memoria: un objeto por segmento (10,6 M en git/git), más `connections` por fila. En Rust, con structs planos de ~12 bytes por segmento, serían unos 130 MB para git/git completo. Es mejor no materializar segmentos y derivarlos por fila (ver abajo).

## Cómo sería el módulo Rust

### Principios

- **Puro y sin E/S:** recibe índices, no hashes ni `git2`. No depende de UI. Crate o módulo `ramal-graph` con `#![forbid(unsafe_code)]` y sin dependencias (opcionalmente `smallvec`).
- **Datos planos e índices en vez de punteros:** `Vec` por fila y padres en formato CSR. Sin `Rc<RefCell>`; la estructura `Vertex ↔ Branch` de neo se traduce a `u32`.
- **Salida consultable por filas** para dibujar solo lo visible. Como cada segmento une la fila `y` con la `y+1`, basta con `segments_in_row(y)`.

### API propuesta (boceto)

```rust
pub type Row = u32;   // índice en la lista (orden git log --date-order)
pub type Lane = u16;

pub struct CommitIn<'a> {
    pub parents: &'a [Row],           // ya resueltos; padres ausentes se indican aparte
    pub missing_parents: u8,          // padres que no están en la ventana (para dibujar "sigue abajo")
    pub kind: VertexKind,             // Normal | Uncommitted | Stash (futuro)
}

pub struct VertexOut { pub lane: Lane, pub colour: u16, pub committed: bool, pub current: bool }

pub struct Segment {                  // de (lane_top, y) a (lane_bottom, y+1)
    pub lane_top: Lane, pub lane_bottom: Lane,
    pub colour: u16, pub committed: bool, pub locked_first: bool,
}

pub trait GraphLayout {
    fn vertex(&self, row: Row) -> VertexOut;
    fn segments_between(&self, row: Row) -> &[Segment]; // filas row → row+1
    fn lanes(&self) -> Lane;
}

/// Port fiel de neo (oráculo de paridad). Recalcula todo.
pub fn layout_neo(commits: &[CommitIn], head: Option<Row>) -> NeoLayout;

/// Algoritmo por filas, estable por prefijo: append sin tocar filas ya emitidas.
pub struct StreamingLayout { /* carriles activos: Vec<Option<(Row /*padre esperado*/, u16 /*color*/)>> */ }
impl StreamingLayout {
    pub fn new() -> Self;
    pub fn append(&mut self, commits: &[CommitIn]);   // O(k·W) para k commits nuevos
}
```

### Port fiel (`layout_neo`): cambios respecto a neo

1. Cursor monótono en `findStart`: de O(n·T) a O(n), con salida idéntica.
2. `connections` por fila como `SmallVec<[(parent: Row, branch: u32); 8]>` y `next_x: Vec<Lane>`.
3. Segmentos agrupados por fila origen (`Vec<Segment>` con índice `row_start: Vec<u32>`, CSR). La rama se guarda como color; los `path` continuos se reconstruyen en el renderer si hacen falta.
4. Mantener el comportamiento observable de neo, incluidos los defectos (raíz huérfana, merge truncado), para que sirva de oráculo. Las correcciones van solo en la versión streaming.

### Algoritmo streaming (para producción)

Es el esquema clásico de "carriles activos" (`graph.c`, gitk). Se mantiene `active: Vec<Option<Expect>>`, donde cada carril espera a un commit concreto. Por cada fila nueva:

1. El commit ocupa el primer carril que lo espera (o un hueco nuevo).
2. Los demás carriles que lo esperaban se cierran hacia él (convergen).
3. Su primer padre hereda el carril y el color. Cada padre extra (merge u octopus) abre un carril nuevo con color nuevo, o reutiliza uno que ya espere a ese padre.
4. Se emiten los segmentos fila→fila+1 de todos los carriles activos.

Coste O(W) por fila y estado O(W), sin mirar hacia abajo. Por eso el append es real y lo emitido nunca cambia. Puede reproducir las convenciones visuales de neo (primer padre recto, colores reciclados por intervalo, fila sin confirmar en gris, `lockedFirst`), aunque las posiciones exactas no coincidirán al 100 % con neo. Permite además añadir un límite de ancho con flechas (como gitk) y distinguir una raíz real de un "padre no cargado".

### Pruebas

- **Unitarias de casos límite** con fixtures pequeños escritos como texto, por ejemplo `"M: A B C"`. Cubren lineal, merge, octopus, sin confirmar, HEAD no en la fila 1, raíz huérfana, padre truncado y criss-cross.
- **Snapshots ASCII** (`insta`): un `render_ascii(&layout)` tipo `git log --graph` hace legibles las diferencias en las revisiones.
- **Paridad con neo:** un script Node que ejecuta el `layout.ts` MIT de neo sobre fixtures y repos reales y genera JSON dorado. `layout_neo` debe producir exactamente lo mismo. Es el mismo arnés usado para las medidas de este documento.
- **Propiedades** (`proptest` con DAGs aleatorios en orden topológico):
  - Cada arista padre-hijo cargada es un camino continuo de segmentos.
  - Dos líneas no empiezan en el mismo `(fila, carril)`.
  - `vertex.lane < lanes`.
  - Para `StreamingLayout`: `layout(a ++ b)` en las filas de `a` es igual a `layout(a)` (estabilidad por prefijo).
- **Benchmarks** (`criterion`) con la historia de git/git (86k) y otro repo de 100k+. Objetivo orientativo: append de 1.000 commits en menos de 5 ms y layout completo de 100k en menos de 200 ms.

## Preguntas abiertas para el mapa

- **Paridad exacta frente a estabilidad:** ¿Ramal debe reproducir *exactamente* las posiciones de neo (port fiel que recalcula todo y salta al cargar más) o basta con las mismas *convenciones visuales* usando un algoritmo streaming estable por prefijo? Recomendación de este informe: streaming en producción y `layout_neo` solo como oráculo y referencia.
- **Stashes:** neo no los muestra. ¿Entran en el alcance? Si entran, ¿cómo se dibujan (vértice lateral con un solo padre)? Hay que diseñarlos sin tomar nada de vscode-git-graph posterior a 2019.
- **Límite de ancho:** en repos como git/git salen 200–280 carriles. ¿Hace falta un límite con flechas o colapso (estilo gitk), o basta con el scroll horizontal o el recorte de columna de neo?
- **Orden de commits:** neo usa `--date-order`. Con `--topo-order` el grafo es más estrecho, pero git tarda más en emitir el primer commit. ¿Debe ser una opción? Afecta a #7 y al backend de carga.
- **Padres fuera de ventana:** ¿se dibuja una indicación explícita de "merge con padre aún no cargado"? (neo la pierde.)

## Fuentes

Permalinks base: `https://github.com/asispts/neo-git-graph/blob/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd/`

- [N0] neo-git-graph, `LICENSE` (MIT, "Copyright (c) 2019 mhutchie. Fork (c) 2026-present asispts"): https://github.com/asispts/neo-git-graph/blob/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd/LICENSE
- [N1] `src/webview/graph/layout.ts` (algoritmo completo): https://github.com/asispts/neo-git-graph/blob/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd/src/webview/graph/layout.ts
- [N2] `src/webview/graph/utils.ts` (`nextPointOf`, `takePoint`, `connectionTo`, `joinBranch`): https://github.com/asispts/neo-git-graph/blob/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd/src/webview/graph/utils.ts
- [N3] `src/webview/graph/types.ts` y `vertex.ts`: https://github.com/asispts/neo-git-graph/blob/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd/src/webview/graph/types.ts
- [N4] `src/webview/graph/branchColours.ts`: https://github.com/asispts/neo-git-graph/blob/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd/src/webview/graph/branchColours.ts
- [N5] `src/webview/lib/actions.ts` (`loadMoreCommits`, L147–148) y `src/webview/lib/handler/load-commits.ts` (reemplaza `commitList`): https://github.com/asispts/neo-git-graph/blob/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd/src/webview/lib/actions.ts
- [N6] `src/backend/queries/loadCommits.ts` (`git log --date-order --max-count`, fila `"*"` de cambios sin confirmar): https://github.com/asispts/neo-git-graph/blob/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd/src/backend/queries/loadCommits.ts
- [N7] `src/extension/config.ts` (paleta, `graphStyle`, `initialLoadCommits=300`, `loadMoreCommits=75`): https://github.com/asispts/neo-git-graph/blob/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd/src/extension/config.ts
- [N8] `src/webview/graph/strokes.ts` y `constants.ts` (conversión a SVG): https://github.com/asispts/neo-git-graph/blob/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd/src/webview/graph/strokes.ts
- [N9] `src/webview/components/commit/CommitGraph.tsx` y `CommitTable.tsx` (L72, `useMemo(() => computeGraphLayout(...))`): https://github.com/asispts/neo-git-graph/blob/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd/src/webview/components/commit/CommitTable.tsx
- [G1] git, `graph.c` (GPLv2; solo concepto: `columns`/`new_columns`, `graph_update`, `graph_next_line`), `master` en `effcdde`: https://github.com/git/git/blob/master/graph.c
- [G2] gitk, `gitk-git/gitk` (GPLv2; solo concepto: `layoutrows`, `layoutmore`, `optimize_rows`, flechas `uparrowlen`/`downarrowlen`): https://github.com/git/git/blob/master/gitk-git/gitk
- Datos de prueba: historia de https://github.com/git/git (`git log --all --date-order`, 86.643 commits, 14-12-2026).

Nota: no se ha consultado código de mhutchie/vscode-git-graph posterior a su cambio de licencia de 2019. Todo lo descrito procede del fork MIT de neo.
