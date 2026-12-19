# Orden, first parent y ocultar refs con filas estables

Ticket: [#84](https://github.com/fcohermoso/ramal/issues/84) (mapa [#80](https://github.com/fcohermoso/ramal/issues/80)). Bloquea a #90 y #95. Fecha de corte: 18 de diciembre de 2026.
Código de git leído: `master` en `2b8f67cf0` (13-12-2026) y `v2.39.1`, que es la versión medida [G0]. Las funciones citadas del recorrido topológico son iguales en las dos, salvo un argumento de `process_parents`.

## Pregunta

¿Qué hacen `--topo-order`, `--author-date-order`, `--first-parent` y ocultar tags, stashes y remotas con el layout por *filas estables* ([ADR 0001](../adr/0001-layout-del-grafo-por-filas-estables.md)) y con el tiempo hasta pintar, con y sin commit-graph? ¿Algún orden obliga a esperar a todo el historial antes de pintar? ¿Cómo afecta un filtro de varias ramas o con globs a `LogScope` y a la intercalación de stashes?

## Conclusiones

**Hechos** (medidos en CPython o leídos en el código de git):

1. **Los tres órdenes sirven al layout tal cual.** `--date-order`, `--author-date-order` y `--topo-order` garantizan que ningún padre sale antes que todos sus hijos [D2]. En CPython hubo 0 violaciones con los tres, con y sin commit-graph. El orden por defecto tuvo 983, y con él `ramal-graph` deja 983 flechas ↓ que nunca llegan a su ↑.
2. **Sin commit-graph, ningún orden evita esperar a todo el historial.** git marca el recorrido como `limited` y ordena la lista entera antes de emitir el primer commit [G1][G6]. En CPython, el primer bloque tarda ≈ 1,05–1,17 s con los tres órdenes, y la carga completa ≈ 1,5–1,7 s. Solo el orden por defecto pinta en ≈ 35 ms, y no vale (punto 1).
3. **Con commit-graph, `--date-order` y `--topo-order` son incrementales (≈ 150 ms). `--author-date-order` no lo es en la práctica: ≈ 1,1–1,2 s.** El recorrido incremental explora hasta la menor generación de las puntas, y en modo autor lee el objeto de cada commit explorado para sacar su fecha de autor, que el commit-graph no guarda [G2][G3][G7]. En CPython la punta más antigua es el tag `v0.9.8` (1993), así que se exploran 173.825 commits (trace2). Sin `--tags` se exploran 869 y el primer bloque baja a ≈ 39 ms también con fecha de autor.
4. **`--tags` encarece el primer bloque incluso con `--date-order`.** En CPython pasa de ≈ 29 ms sin tags a ≈ 155 ms con ellos, por el mismo motivo: un tag viejo obliga a calcular grados de entrada hasta casi la raíz. Además, los tags aportan 22.214 commits que no alcanza ninguna rama (175.008 frente a 152.794).
5. **`--first-parent` no reescribe `%P`.** Cada merge sigue listando todos sus padres, y 1.822 segundos padres no aparecen nunca en el flujo. El orden solo garantiza hijos antes que padres sobre las aristas de primer padre. Con commit-graph, el recorrido incremental ignora los demás padres al contar grados [G4], y salen 4.457–6.460 "violaciones" en segundos padres. Si se dan al layout solo los primeros padres, hay 0 violaciones, las flechas cuadran (681 ↓ = 681 ↑ en `--date-order`) y el grafo cabe en 7 carriles en vez de 55. Si se le dan todos, quedan 9.700 ↓ para 2.687 ↑.
6. **Ocultar refs cambia el conjunto de commits, no la estabilidad.** Quitar `--tags`, `--remotes` o las bases de stash (`also`) cambia qué filas hay, y obliga a una carga nueva con otra generación. Dentro de cada carga, las filas siguen siendo estables con cualquiera de los tres órdenes. Ocultar `origin/HEAD` no cambia nada en el recorrido, porque apunta al mismo commit que `origin/main`: es solo una etiqueta.
7. **Los globs y las listas de ramas cuestan lo mismo que `--branches`.** Con commit-graph, `--branches=3.1*`, `--glob=refs/remotes/origin/3.*`, dos ramas explícitas o una sola salen en ≈ 27–30 ms. Sin él, en ≈ 0,8–0,95 s. `--exclude` solo afecta a la siguiente pseudo-opción, con reglas de prefijo distintas para `--branches`/`--tags`/`--remotes` y para `--glob`/`--all` [D1].

**Recomendaciones para Ramal:**

- **Admitir los tres órdenes** en la vista, sin tocar `ramal-graph`. El valor por defecto sigue siendo `--date-order`.
- **`--author-date-order` debe usar el mismo esqueleto de carga que el caso sin commit-graph.** Puede tardar ≈ 1 s con commit-graph en repos con tags antiguos. No hay que buscarle un atajo: no existe sin cambiar git.
- **Sin commit-graph, mantener la decisión del ADR 0001** (esperar al orden pedido y ofrecer escribir el commit-graph). La medida dice que vale igual para los tres órdenes.
- **En modo first parent, `ramal-core` pasa al layout y al modelo de columnas solo el primer padre.** El detalle del commit sigue mostrando todos los padres (vienen en `%P`).
- **Ocultar tags, remotas o stashes = quitarlos de las puntas del `git log`** (como ya hace la casilla de remotas), no solo esconder etiquetas. Cada cambio es una carga nueva anclada por hash. `origin/HEAD` se oculta solo en el `RefIndex`, sin recargar.
- **Cambiar `LogScope` a una lista de puntas resuelta por Ramal.** Los globs propios del PRD 02 se resuelven contra el `RefIndex`, y se pasan nombres completos de refs por `--stdin`, no por la línea de órdenes. Los stashes se filtran con una sola consulta `--contains` por stash. Ver [Filtros de varias ramas](#filtros-de-varias-ramas-y-globs).

## Entorno de medida

- AMD Ryzen 7 6800H (8 núcleos/16 hilos), 16 GB, Windows 11 Pro. git 2.39.1.windows.1. Caché del sistema caliente (cada caso repetido 2–3 veces; se da el rango).
- CPython: espejo local (`git clone --mirror`) del clon que usa `ramal-bench` (`main` en `bc1de6f`, 14-12-2026). Tiene 175.008 commits, 688 tags (365 anotados) y 7 remotas. Para los globs se crearon en el espejo `refs/heads/3.11` … `3.15` desde las remotas. "Sin commit-graph" quiere decir que se quitó `objects/info/commit-graph` (10 MB) del espejo.
- Herramienta: un binario Rust de usar y tirar. Lanza `git log -z --no-show-signature --format=<LOG_FORMAT de log.rs> <orden> <puntas> --` con `std::process::Command` y lee el pipe como `LogReader`. Mide el 1.er registro, el 300.º y el final. Comprueba si algún padre salió antes que un hijo y pasa cada commit por `ramal_graph::GraphLayout` (`cut_after = 100`) para contar carriles y flechas. Ramal pinta su primer bloque tras 300 filas más la ventana de 100, que en estas medidas son 1–2 ms más que la columna "300".

## Tiempos

### Por orden (puntas `--branches --tags --remotes`, como `LogScope` hoy)

| Orden | First parent | Con commit-graph: 300 commits | Con commit-graph: completo | Sin commit-graph: 300 commits | Sin commit-graph: completo | Violaciones hijo→padre |
|---|---|---|---|---|---|---|
| `--date-order` | no | **150–154 ms** | 1,82–1,85 s | 1,12–1,17 s | 1,62–1,68 s | 0 |
| `--date-order` | sí | 153–172 ms | 1,84–1,96 s | 1,06–1,09 s | 1,52–1,56 s | 0 en primer padre |
| `--author-date-order` | no | **1,13–1,23 s** | 2,76–2,96 s | 1,12–1,15 s | 1,60–1,65 s | 0 |
| `--author-date-order` | sí | 1,07–1,13 s | 2,64–2,79 s | 1,11–1,13 s | 1,57–1,59 s | 0 en primer padre |
| `--topo-order` | no | **153–157 ms** | 1,79–1,87 s | 1,07 s | 1,55 s | 0 |
| `--topo-order` | sí | 155–168 ms | 1,76–2,00 s | 1,04 s | 1,51 s | 0 en primer padre |
| por defecto (referencia) | no | 37–38 ms | 1,77–1,86 s | 35–36 ms | 1,71–1,78 s | **983** (178 en primer padre) |
| por defecto (referencia) | sí | 37–39 ms | 1,72–1,93 s | 36–37 ms | 1,77 s | 20 en primer padre |

Commits: 175.008 sin first parent y 170.264 con él. Casi todo el historial sigue alcanzable por primer padre, porque muchos tags apuntan a ramas de mantenimiento ya borradas.

### Por puntas (`--date-order`)

| Puntas | Commits | Con commit-graph: 300 | Con commit-graph: completo | Sin commit-graph: 300 | Sin commit-graph: completo |
|---|---|---|---|---|---|
| `--branches --tags --remotes` | 175.008 | 155 ms | 1,82 s | 1,08 s | 1,55 s |
| `--branches --remotes` (ocultar tags) | 152.794 | **29 ms** | 1,56 s | 0,93 s | 1,34 s |
| `--branches` (ocultar tags y remotas) | 152.794 | 30 ms | 1,63 s | 0,95 s | 1,38 s |
| `--branches=3.1*` | 149.327 | 30 ms | 1,60 s | 0,92 s | 1,33 s |
| `--glob=refs/remotes/origin/3.*` | 149.327 | 29 ms | 1,56 s | 0,93 s | 1,38 s |
| `--exclude=refs/remotes/origin/HEAD --remotes --branches --tags` | 175.008 | 158 ms | 1,79 s | 1,17 s | 1,68 s |
| `--exclude=v* --tags --branches` | 175.008 | 89 ms | 1,75 s | — | — |
| `refs/heads/main refs/heads/3.14` | 138.844 | 28 ms | 1,34 s | 0,86 s | 1,26 s |
| `refs/heads/main` | 134.767 | 27 ms | 1,27 s | 0,81 s | 1,19 s |

Con commit-graph y sin tags, `--author-date-order` da 39 ms / 2,30 s (`--branches --remotes`) y 30 ms / 1,96 s (`main`). `--topo-order` da 31 ms / 1,64 s.

Trace2 (`GIT_TRACE2_EVENT`, estadística `topo_walk` [G5]) para el primer bloque con commit-graph:

| Puntas | Orden | `count_explore_walked` | `count_indegree_walked` | `count_topo_walked` |
|---|---|---|---|---|
| con `--tags` | `--date-order` | 173.825 | 173.825 | 326 |
| con `--tags` | `--author-date-order` | 173.825 | 173.825 | 658 |
| sin `--tags` | `--date-order` | 869 | 869 | 333 |
| sin `--tags` | `--author-date-order` | 869 | 869 | 331 |

### Otras consultas (desde Git Bash, con ≈ 37 ms de arranque incluidos)

| Consulta | Con commit-graph | Sin commit-graph |
|---|---|---|
| `git merge-base --is-ancestor <base> refs/heads/main` | 76–79 ms | 645–655 ms |
| `git for-each-ref --contains <base> --count=1 <refs…>` | 84–86 ms | 621–665 ms |
| `git log --stdin --date-order` (2 refs por stdin), 300 commits | 66 ms | — |

## Layout con cada orden

`GraphLayout` ([layout.rs](../../crates/ramal-graph/src/layout.rs)) supone que cada padre llega **después** de todos sus hijos. Cuando coloca un commit, mira dónde está cada padre (`parent_at`):

- si está en la ventana, le reserva un carril (`Near`);
- si queda más lejos, corta la línea con ↓ y apunta una llegada (`Far`);
- si no está y la ventana no está llena, el carril espera hasta el final (`Missing`).

Si un padre ya salió antes que el hijo, deja de estar en `position`. Entonces el hijo lo trata como `Far` (una ↓ cuya ↑ no llega nunca) o como `Missing` (un carril abierto hasta la última fila). La fila no cambia después, así que la estabilidad formal se mantiene, pero el dibujo es falso.

| Caso (con commit-graph, historial completo) | Carriles máx. | ↓ cortes | ↑ llegadas |
|---|---|---|---|
| `--date-order` | 55 | 5.824 | 5.824 |
| `--author-date-order` | 55 | 6.216 | 6.216 |
| `--topo-order` | 34 | 8.462 | 8.462 |
| por defecto | 14 | 1.887 | **904** |
| `--date-order --first-parent`, todos los padres al layout | 42 | 9.700 | **2.687** |
| `--date-order --first-parent`, solo el primer padre | 7 | 681 | 681 |
| `--author-date-order --first-parent`, solo el primer padre | 7 | 567 | 567 |
| `--topo-order --first-parent`, solo el primer padre | 2 | 97 | 97 |

Sin commit-graph y con first parent, git ordena la lista entera contando **todos** los padres de los commits que hay en ella (`sort_in_topological_order` [G6]). Por eso salen 0 violaciones también en los segundos padres, y el resultado difiere un poco del caso con commit-graph (730 cortes en vez de 681). Las dos variantes son válidas para el layout si solo recibe primeros padres.

`--topo-order` reduce los carriles (34 frente a 55), porque no intercala líneas paralelas [D2]. A cambio tiene más cortes: una rama larga se muestra entera antes de volver a la principal.

## Detalle

### Por qué sin commit-graph hay que esperar

`prepare_revision_walk` activa `revs->limited = 1` cuando hay orden topológico y no hay números de generación [G1]. Con `limited`, `limit_list` recorre todo y después `sort_in_topological_order` ordena la lista completa [G6]. Los tres órdenes (`--date-order`, `--author-date-order` y `--topo-order`) activan `topo_order` y solo difieren en el comparador de la cola. Por eso tardan lo mismo sin commit-graph. Con commit-graph se usa `init_topo_walk`, que es incremental [G2]: el orden por generación está disponible desde git 2.20 [R1], y las fechas corregidas desde 2.31 [R2].

### Por qué `--author-date-order` es caro aunque haya commit-graph

`init_topo_walk` calcula `min_generation`, la menor generación de las puntas, y llama a `compute_indegrees_to_depth(revs, min_generation)` antes de emitir nada [G2]. Ese cálculo recorre la cola de grados de entrada y, a la vez, la de exploración, hasta esa generación [G3]. En la exploración, si el orden es por autor, `explore_walk_step` llama a `record_author_date`. Esta función lee el buffer completo del commit (`repo_get_commit_buffer`) y parsea la línea `author` [G3][G7]. El commit-graph guarda padres, árbol, fecha de commit y generación, pero no la fecha de autor. Con un tag de 1993 entre las puntas, eso son unos 174.000 objetos leídos antes del primer commit, el mismo trabajo que una carga completa. Con `--date-order` el recorrido es igual de largo, pero solo lee el commit-graph: ≈ 150 ms.

### `--first-parent`

La documentación dice "When finding commits to include, follow only the first parent commit upon seeing a merge commit" [D1]. Solo cambia qué commits se incluyen. `%P` sigue imprimiendo los padres del objeto (comprobado: 1.822 padres nunca aparecen). Con commit-graph, `indegree_walk_step` y `expand_topo_walk` salen del bucle tras el primer padre (`if (revs->first_parent_only) return;`) [G4]. Por eso el orden solo respeta las aristas de primer padre.

### Ocultar tags, remotas, stashes y `origin/HEAD`

- **Tags:** en CPython quitarlos elimina 22.214 commits y baja el primer bloque de ≈ 155 a ≈ 29 ms (de ≈ 1,2 s a ≈ 39 ms con fecha de autor). Si solo se escondieran las etiquetas, el coste y los commits seguirían ahí.
- **Remotas:** en CPython las remotas coinciden con las ramas (152.794 en los dos casos). En un repo con ramas remotas que no existen en local, quitar `--remotes` quita sus commits. Hoy ya lo hace `LogScope.remotes`.
- **Stashes:** sin ellos no se leen los stashes ni se pasan sus bases en `also`. Desaparecen sus filas y los commits que solo alcanzaba una base (raro: una rama borrada).
- **`origin/HEAD`:** apunta al mismo commit que `origin/main` (`bc1de6f`), y con `--exclude` el resultado es idéntico (175.008, mismos tiempos). Es una etiqueta.

En todos los casos, cada combinación da otro conjunto de filas, que el loader carga como un historial nuevo (generación nueva, ADR 0004). La estabilidad de filas es por carga: una fila no cambia al añadir commits a *esa* carga [ADR 0001]. Cambiar un filtro no la rompe, pero la posición de un commit puede cambiar entre cargas, y por eso se ancla por hash.

### Stashes con otros órdenes

`place_stashes` ([loader.rs](../../crates/ramal-core/src/loader.rs)) coloca cada stash antes del primer commit con `commit_time` menor y, en todo caso, antes de su base. La segunda regla garantiza el orden hijo→padre que pide `push_stash` en cualquier orden. La primera solo tiene sentido en `--date-order`:

- En `--author-date-order` las fechas del flujo son las de autor, y hay que comparar con `author_time` del stash.
- En `--topo-order` las fechas no son monótonas: la comparación coloca el stash en el primer hueco "más viejo", que puede caer dentro de otra línea.

En los dos casos el resultado sigue siendo estable, porque solo depende del prefijo leído.

Con first parent, la base de un stash puede quedar fuera del flujo si está en una rama fusionada. Con todas las ramas no pasa, porque la base va en `also` como punta. Con filtro, el stash se filtra (ver la sección siguiente).

### Filtros de varias ramas y globs

Hoy `LogScope` admite "todas" (`--branches --tags [--remotes] <bases de stash>`) o una rama (`branch: Option<String>`). Con una rama, `read_stashes` lanza un `is_ancestor(base, rama)` por stash, en paralelo.

- `git log` acepta varias puntas y pseudo-opciones mezcladas, con `--exclude` que se acumula hasta la siguiente pseudo-opción [D1]. Las reglas de patrón no son uniformes: en `--branches`, `--tags` y `--remotes`, sin `refs/heads` delante y con `/*` implícito si no hay comodines; en `--glob` y `--all`, con `refs/` delante. Ramal define sus propios globs (PRD 02).
- En Windows, la línea de órdenes tiene un límite de 32.767 caracteres. Una lista explícita de refs puede pasarse: los 688 tags de CPython ocupan unos 17.000. `git log --stdin` lee las puntas de la entrada estándar [D1], y en la medida arrancó igual de rápido (66 ms desde Git Bash).
- Para los stashes con varias ramas, `git for-each-ref --contains <base> --count=1 <refs…>` responde "¿alguna de estas ramas contiene la base?" con un proceso por stash (≈ 85 ms con commit-graph, ≈ 0,65 s sin él). Con `merge-base --is-ancestor` haría falta un proceso por stash y por rama.

## Recomendaciones (detalle)

1. **`LogOrder { Date, AuthorDate, Topo }` en `ramal-git`**, aplicado en `log_command`. El texto de la orden en los errores debe decir el orden real (hoy pone siempre `--date-order`).
2. **Esqueleto de carga** cuando el primer bloque tarde: sin commit-graph (cualquier orden) y con `--author-date-order` (siempre). El aviso de "escribir commit-graph" solo se muestra cuando falta el commit-graph: con fecha de autor no resuelve nada.
3. **First parent en `ramal-core`:** añadir `--first-parent` al `git log` y quedarse con `parents[..1]` al empujar al layout y al guardar las ranuras de padre. Así el modelo no deja padres "no cargados" que nunca llegarán. El detalle pide sus padres por su cuenta y los sigue mostrando todos.
4. **`LogScope` como lista de puntas:** `All { tags, remotes, stash_bases }`, igual que hoy, o `Refs(Vec<String>)`, con nombres completos resueltos por Ramal desde el `RefIndex` a partir de los globs propios. `Refs` se pasa por `--stdin`, así que no depende del límite de la línea de órdenes ni de las reglas de prefijo de `--exclude`. Las pseudo-opciones se quedan para "todas las de un tipo".
5. **Ocultar = quitar puntas:** tags y stashes se suman a la casilla de remotas como campos de `All`. `origin/HEAD` se filtra en el `RefIndex` sin recargar.
6. **Stashes con filtro:** un `for-each-ref --contains <base> --count=1 <refs del filtro>` por stash, en paralelo, como hoy `is_ancestor`. Con una sola rama equivale al código actual. Para colocarlos, comparar con `author_time` en `--author-date-order`. En `--topo-order`, colocar cada stash justo antes de su base (solo la regla forzada), para no partir otra línea.
7. **Tests:** el generador (`ramal-test-support/src/generate.rs`) escribe la misma fecha de autor y de commit, así que no distingue `--author-date-order` de `--date-order`. Hace falta un caso con fechas distintas, un test de que first parent no deja ↓ sin ↑, y casos de stash con `--topo-order` y con filtro de varias ramas.
8. **`ramal-bench`:** añadir `--order` y `--first-parent` para seguir estas cifras. La comprobación local "CPython < 1 s con commit-graph" no se cumple con `--author-date-order` y `--tags` (≈ 1,1–1,2 s). El PRD 02 debe aceptarlo como excepción documentada o dejar ese orden sin objetivo de tiempo.

## Riesgos y preguntas abiertas

- **Medido solo con git 2.39.1.** El código del recorrido topológico es el mismo en `master` (diciembre de 2026). No se espera mejora con versiones nuevas, pero no se midió.
- **Caché caliente y un solo repo.** En frío, sin commit-graph, los tiempos subirán. rust-lang/rust (357k commits) ya dio ≈ 2,2 s sin commit-graph en [backend-git](backend-git.md).
- **¿Qué significa "ocultar tags" para el usuario?** Esta nota propone quitarlos del recorrido (más rápido y coherente con las remotas). Si el PRD prefiere "solo esconder las etiquetas", el coste de `--tags` sigue y hay que decirlo en la UI.
- **Ancla al cambiar de filtro:** si el commit anclado desaparece con el filtro nuevo, hay que decidir a dónde va el scroll (HEAD o arriba).

## Fuentes

- [D1] git, `Documentation/rev-list-options.adoc` (`--first-parent`, `--branches`, `--tags`, `--remotes`, `--glob`, `--exclude`, `--stdin`): https://github.com/git/git/blob/2b8f67cf026274450a444a363100d33b45040298/Documentation/rev-list-options.adoc
- [D2] Mismo fichero, `--date-order`, `--author-date-order`, `--topo-order` ("Show no parents before all of its children are shown…"), líneas 893–925: https://github.com/git/git/blob/2b8f67cf026274450a444a363100d33b45040298/Documentation/rev-list-options.adoc#L893-L925
- [G0] git `v2.39.1` y `master` `2b8f67cf0`, `revision.c`: https://github.com/git/git/blob/2b8f67cf026274450a444a363100d33b45040298/revision.c
- [G1] `revision.c`, `if (revs->topo_order && !generation_numbers_enabled(the_repository)) revs->limited = 1;`: https://github.com/git/git/blob/2b8f67cf026274450a444a363100d33b45040298/revision.c#L3198-L3199 , y `prepare_revision_walk` (`limit_list` + `sort_in_topological_order`, o `init_topo_walk`): https://github.com/git/git/blob/2b8f67cf026274450a444a363100d33b45040298/revision.c#L4019-L4062
- [G2] `revision.c`, `init_topo_walk` (`min_generation`, `compute_indegrees_to_depth`): https://github.com/git/git/blob/2b8f67cf026274450a444a363100d33b45040298/revision.c#L3883-L3956
- [G3] `revision.c`, `explore_walk_step` (`record_author_date` en modo autor) y `explore_to_depth`: https://github.com/git/git/blob/2b8f67cf026274450a444a363100d33b45040298/revision.c#L3780-L3818
- [G4] `revision.c`, `indegree_walk_step` y `expand_topo_walk` (`if (revs->first_parent_only) return;`): https://github.com/git/git/blob/2b8f67cf026274450a444a363100d33b45040298/revision.c#L3820-L3853 y https://github.com/git/git/blob/2b8f67cf026274450a444a363100d33b45040298/revision.c#L3972-L4011
- [G5] `revision.c`, `trace2_topo_walk_statistics_atexit` (`count_explore_walked`…): https://github.com/git/git/blob/2b8f67cf026274450a444a363100d33b45040298/revision.c#L3756-L3770
- [G6] `commit.c`, `sort_in_topological_order` (cuenta todos los padres de la lista): https://github.com/git/git/blob/2b8f67cf026274450a444a363100d33b45040298/commit.c#L938
- [G7] `commit.c`, `record_author_date` (`repo_get_commit_buffer` + línea `author`): https://github.com/git/git/blob/2b8f67cf026274450a444a363100d33b45040298/commit.c#L859-L880
- [R1] git `Documentation/RelNotes/2.20.0.adoc` (el revision walker usa los números de generación): https://github.com/git/git/blob/master/Documentation/RelNotes/2.20.0.adoc
- [R2] git `Documentation/RelNotes/2.31.0.adoc` (fechas corregidas en el commit-graph): https://github.com/git/git/blob/master/Documentation/RelNotes/2.31.0.adoc
- Código de Ramal: [log.rs](../../crates/ramal-git/src/log.rs) (`LogScope`, `log_command`), [loader.rs](../../crates/ramal-core/src/loader.rs) (`BranchFilter`, `read_stashes`, `place_stashes`), [layout.rs](../../crates/ramal-graph/src/layout.rs) (`parent_at`, `push_stash`), [generate.rs](../../crates/ramal-test-support/src/generate.rs).
- Medidas previas: [backend-git.md](backend-git.md) (rust-lang/rust, mismas máquina y versión de git).
