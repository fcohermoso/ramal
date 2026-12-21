# PRD 03 — Fase 3 (v0.4): revisión de código

Mapa de planificación: [Mapa: Ramal v0.4, revisión de código](https://github.com/fcohermoso/ramal/issues/125). Parte del [PRD del MVP](00-mvp.md), del [PRD 01](01-sincronizar-y-stash.md) y del [PRD 02](02-historial-avanzado.md), cuyas decisiones siguen vigentes. Términos en cursiva o en negrita salen del [glosario](../../GLOSSARY.md).

## Problema

Al revisar un commit o una *comparación* con muchos ficheros es fácil perder la cuenta de qué se ha mirado ya. La *vista de diff* enseña todos los ficheros en un solo scroll, y no deja constancia de cuáles se han leído ni conserva nada al cerrarla.

## Solución

La **v0.4.0** trae la *revisión de código*: un seguimiento **100 % local** de qué ficheros de un commit, de un stash o de una comparación quedan por revisar.
- **Empezar y terminar:** se empieza con un botón sobre la lista de ficheros del *detalle de commit* o de la comparación, o desde la barra de la vista de diff. Los *ficheros pendientes* salen en negrita y un ojo marca el *último visto*.
- **Marcar:** una casilla "Revisado" en la cabecera de cada fichero de la vista de diff, que también lo pliega. También marcan pulsar o abrir un fichero y el menú de fichero. Hacer scroll no marca nada ([ADR 0007](../adr/0007-revision-de-codigo-guarda-revisados-y-no-marca-por-scroll.md)).
- **Teclado:** Alt+R marca el fichero y salta al siguiente pendiente; Alt+↓ y Alt+↑ recorren los pendientes.
- **Varias revisiones:** "Retomar una revisión…", "Terminar una revisión…" y "Terminar todas las revisiones" desde la paleta, y un icono en la fila del *grafo* de cada commit o stash con una revisión en curso.
- **Persistencia:** se guarda en `state.json` por repo y caduca a los 90 días sin actividad ([#14](https://github.com/fcohermoso/ramal/issues/14)).

Sale **solo para Windows** (macOS y Linux en pausa), como la v0.3. Toda la fase sale junta como v0.4.0; entretanto solo hay parches 0.3.x.

Investigaciones:
- [diff-para-revision](../research/diff-para-revision.md): qué da el `Diff` de GPUI Kit 1.0.0 ([#126](https://github.com/fcohermoso/ramal/issues/126));
- [revision-en-git-graph](../research/revision-en-git-graph.md): cómo lo hace el Git Graph original ([#127](https://github.com/fcohermoso/ramal/issues/127)).

## Historias de usuario

### Empezar y terminar

1. Como usuario, quiero empezar una revisión de código con "Empezar revisión". El botón está:
   - sobre la lista de ficheros del detalle de un commit o de un stash;
   - sobre la lista de ficheros de una comparación entre dos commits o stashes;
   - en la barra de la vista de diff de cualquiera de ellos.

   Con la *fila de cambios sin confirmar*, sola o en una comparación, el botón no sale.
2. Como usuario, quiero que al empezar todos los ficheros queden pendientes:
   - salen en negrita, igual que las carpetas que contengan alguno, tanto en el detalle (árbol o lista) como en la lista de la vista de diff;
   - el botón pasa a "Revisión: 0 de 12 · Terminar".
3. Como usuario, quiero que "Terminar" acabe la revisión sin preguntar: desaparecen las negritas, el ojo y el icono del grafo.
4. Como usuario, quiero que la revisión termine sola cuando no quede ningún pendiente, con un aviso discreto, "Revisión terminada: 12 ficheros", que ofrezca "Deshacer" durante unos segundos. Deshacer recupera la revisión tal como estaba antes del último marcado.
5. Como usuario, quiero que la revisión siga ahí al cerrar el detalle o la vista de diff, al cambiar de commit, al cerrar la pestaña y al cerrar Ramal. Al volver a abrir ese commit, ese stash o esa comparación, en cualquiera de los dos sentidos, la veo como la dejé.

### Marcar ficheros

6. Como usuario, quiero que un fichero quede revisado al:
   - pulsarlo en el detalle o en la comparación (se abre la vista de diff con él a la vista);
   - pulsarlo en la lista de la vista de diff;
   - usar "Ver el fichero en esta revisión" o "Abrir";
   - usar "Marcar como revisado".

   "Diff con el fichero de trabajo" solo lo deja como último visto. Hacer scroll por la vista de diff no marca nada.
7. Como usuario, quiero una casilla "Revisado" en la cabecera de cada fichero de la vista de diff mientras hay una revisión en curso:
   - marcarla lo marca como revisado y pliega su diff;
   - desmarcarla lo devuelve a pendiente y despliega su diff.

   Al abrir la vista de diff con una revisión en curso, los revisados empiezan plegados. Marcar un fichero de otra forma (pulsarlo, abrirlo, el menú) no lo pliega.
8. Como usuario, quiero que el menú de fichero del detalle, de la comparación y de la vista de diff tenga "Marcar como revisado" o "Marcar como no revisado", según el estado del fichero. Solo salen con una revisión en curso.
9. Como usuario, quiero ver un ojo detrás del nombre del último fichero visto, en el detalle y en la lista de la vista de diff. Es el último fichero que se pulsó, se abrió o se marcó, incluido "Diff con el fichero de trabajo".
10. Como usuario, quiero estos atajos en la vista de diff durante una revisión:
    - **Alt+R:** marca como revisado el fichero actual (el seleccionado en la lista, que es el último visto), lo pliega y salta al siguiente pendiente. Si ya estaba revisado, lo desmarca y lo despliega.
    - **Alt+↓ y Alt+↑:** van al pendiente siguiente o anterior sin marcar nada, y dan la vuelta al llegar al final.

    Sin pendientes, Alt+↓ y Alt+↑ no hacen nada. Los tres comandos también están en la paleta.

### Varias revisiones

11. Como usuario, quiero "Retomar una revisión…" en la paleta. Lista las revisiones del repo de la pestaña, la más reciente arriba. Cada una muestra:
    - el hash corto, o "a1b2c3d4 ↔ e5f6a7b8" si es una comparación;
    - el asunto, o los dos;
    - "3 de 12";
    - la última actividad ("hace 2 horas").

    Al elegir una se abre su vista de diff en el primer pendiente, aunque el commit no esté cargado o lo oculte el filtro. Si el commit ya no existe (por ejemplo, tras un rebase o un gc), lo dice y ofrece terminarla.
12. Como usuario, quiero "Terminar una revisión…" en la paleta, con la misma lista. Elegir una la termina sin preguntar.
13. Como usuario, quiero "Terminar todas las revisiones" en la paleta. Pide confirmación: "Se terminarán 4 revisiones de este repo". Sin revisiones en el repo, los tres comandos salen atenuados con el motivo "No hay revisiones en curso".
14. Como usuario, quiero un icono en la fila del grafo de cada commit o stash con una revisión propia en curso, con "Revisión: 3 de 12" en el tooltip. Las revisiones de comparaciones no ponen icono.
15. Como usuario, quiero que terminar o retomar desde la paleta se refleje al momento en el detalle, en la vista de diff abierta y en el grafo.
16. Como usuario, quiero que una revisión sin actividad durante 90 días se borre sola al arrancar Ramal. Cuentan como actividad empezarla, marcar o desmarcar un fichero, ver un fichero y abrir el detalle, la comparación o la vista de diff que la muestran.

## Decisiones de implementación

### Modelo y persistencia

Según el [ADR 0007](../adr/0007-revision-de-codigo-guarda-revisados-y-no-marca-por-scroll.md).

- **Dónde vive:** `ramal-core/src/review.rs`, sin gpui. Sus piezas:
  - `ReviewId`: `Commit(ObjectId)`, que vale también para los stashes, o `Compare { from, to }`.
  - `Review`:
    - `id`;
    - `total`;
    - `reviewed: BTreeSet<String>`;
    - `last_viewed: Option<String>`;
    - `last_active`, en segundos Unix;
    - `subjects`, el asunto o los dos, para listarla sin leer git.
  - Funciones puras: `start`, `mark`, `unmark`, `viewed`, `pending(&files)`, `is_done(&files)` y `purge(now)`.
- **Clave:** en `RepoState::reviews: BTreeMap<String, Review>` (`#[serde(default)]`), la clave es el hash completo, o `<menor>..<mayor>` en una comparación, con los dos hashes en orden lexicográfico. Así A→B, B→A y ⇄ dan la misma clave. `from` y `to` se guardan tal como estaban al empezar, para abrirla y para elegir el lado nuevo.
- **Fichero:** se identifica por su ruta en el lado `to` de cuando se empezó.
  - En un commit o un stash es la ruta nueva.
  - Si la comparación se ve invertida, el renombrado se busca por la ruta de ese lado.
  - Un revisado que ya no está en el diff se ignora; uno nuevo sale como pendiente.
- **Total y pendientes:** el total sale de la lista de ficheros del detalle al empezar. Los pendientes se calculan como los ficheros del diff menos los revisados. "n de m" usa el total guardado, y se corrige solo si la lista cambia.
- **Quién la tiene:**
  - El `Workspace` carga el estado, purga las caducadas (90 días) una vez al arrancar y pasa las revisiones del repo a la pestaña en `Remembered`.
  - La pestaña es dueña de su copia, que comparten el detalle, la comparación y la vista de diff.
  - Cada cambio emite `RepoViewEvent::Reviews`, y el `Workspace` la copia en `RepoState` y escribe `state.json`.
  - Hay una pestaña por repo, así que no hace falta sincronizar pestañas.
- **Escritura:** en cada cambio, también al actualizar `last_active` cuando se abre algo con revisión. `StateFile::save` ya escribe de forma atómica, y el fichero es pequeño porque solo crece con lo revisado.

**Decidido en el corte 1 ([#129](https://github.com/fcohermoso/ramal/issues/129)):**
- **Funciones del modelo:** además de las del PRD, `Review::progress(&files)` ("n de m" sobre los ficheros del diff), `sync_total`, `touch` (actividad sin marcar) y `expired(now)`. `mark_file` marca y, si ya no queda ningún pendiente, quita la revisión del mapa y devuelve la `Review` de antes del marcado; `undo` la vuelve a poner. Así el fin automático y Deshacer se prueban sin gpui.
- **Caducidad:** "más de 90 días" es estricto: a los 90 días justos sigue; a los 91 se va. La purga del arranque escribe `state.json` en el momento si quita alguna.
- **En `state.json`:** el id se guarda como `{"commit": "<hash>"}` o `{"compare": {"from": "<hash>", "to": "<hash>"}}`, con los hashes completos.
- **Stash:** la revisión incluye sus ficheros sin seguimiento (el grupo aparte del detalle), con su ruta.
- **Total:** se corrige al abrir el detalle o la comparación con la revisión, que es cuando cuenta como actividad. "n de m" se calcula siempre sobre la lista que se ve.

### Interfaz

- **Botón y contador:** una línea sobre la columna de ficheros del detalle (`repo_view/detail.rs`) y de la comparación (`repo_view/compare.rs`), y en la barra de la vista de diff (`diff_view.rs`, `render_toolbar`). No sale con la fila de cambios sin confirmar ni con `DiffSource::Uncommitted` o `Working`, ni en `Compare` con `to: None`.
- **Negrita:** `FontWeight::BOLD` en los ficheros pendientes y en las carpetas con algún pendiente, en el árbol o la lista del detalle (`repo_view/files.rs`) y en la lista de la vista de diff (`diff_view.rs`), que es de Ramal.
- **Ojo:** `IconName::Eye` detrás del nombre del último visto, en las dos listas.
- **Casilla:**
  - Va en `render_header_suffix` del `Diff`, con un `Checkbox` y su `on_click`.
  - El estado de la revisión se captura antes de pintar, porque un hueco no puede leer `DiffState`, y la cabecera se pinta dos veces (la fila y la copia fija).
  - Plegar y desplegar con `set_file_collapsed`. Al cargar el parche, los revisados se pliegan con `set_files_collapsed`.
  - No hace falta escuchar `DiffEvent`.
- **Selección en la lista:** pulsar un fichero de la lista lo selecciona, lo hace último visto y lo marca (historia 6). Alt+↓/↑ y Retomar seleccionan con `scroll_to_file`, sin marcar.
- **Icono del grafo:** un icono pequeño en la columna de descripción, después de las etiquetas de refs y de stash (`repo_view.rs`, `render_row`), con tooltip. La pestaña tiene un `HashSet<ObjectId>` con los commits y stashes que tienen revisión, que se recalcula en cada cambio.
- **Aviso de fin:** una notificación del Kit con `action` (un botón "Deshacer"). Como con `action` deja de ocultarse sola, Ramal la cierra con un temporizador de 8 s. Deshacer restaura la `Review` anterior al último marcado.

**Decidido en el corte 1 ([#129](https://github.com/fcohermoso/ramal/issues/129)):**
- **Botón:** "Empezar revisión" es un botón con borde en su propia línea, encima del título "Ficheros". Con la revisión en curso, la línea dice "Revisión: n de m · Terminar", con "Terminar" como botón fantasma. No sale si el commit no cambia ningún fichero.
- **Ojo:** lleva el tooltip "Último visto".
- **Menú de fichero:** "Marcar como revisado" y "Marcar como no revisado" van arriba del todo, antes de "Ver el fichero en esta revisión", porque son lo que más se usa al revisar. `Facts::review` es un `ReviewFacts { active, file_reviewed: Option<bool> }`, con `None` si el fichero del menú no es de la revisión. No esperan a la operación en curso ni a la acción en marcha: solo escriben `state.json`.
- **La lista de la vista de diff:** su menú pasa por la pestaña, así que ya en este corte "Ver", "Abrir" y "Marcar como revisado" marcan desde ahí los ficheros de la revisión del detalle o la comparación que la abrió. Pulsar en esa lista sigue siendo del corte 2.
- **Pulsar un fichero:** marca antes de abrir la vista de diff. Si era el último, el aviso sale encima de la vista de diff.
- **Aviso de fin:** notificación de tipo éxito. Si sale otro aviso antes de los 8 s, el temporizador del primero no cierra el segundo.
- **`StartReview` y `EndReview` en la paleta:** se dejan para el corte 2, con la barra de la vista de diff. En este corte solo están los botones.

**Decidido en el corte 2 ([#130](https://github.com/fcohermoso/ramal/issues/130)):**
- **Quién manda:** la pestaña sigue siendo la dueña de la revisión. Tras cada cambio le pasa a la vista de diff una foto, `DiffReview` (`None`, `Startable` o `Active` con "n de m", qué ficheros son de la revisión y cuáles están revisados, y el último visto). La vista de diff le devuelve lo que hace el usuario con `DiffViewEvent` (`StartReview`, `EndReview`, `ReviewClicked`, `ReviewChecked`). Así la cabecera del `Diff` solo lee la foto capturada.
- **Qué revisión enseña:** la del detalle o la comparación que la abrió, solo si la vista de diff es de ese mismo commit, stash o comparación. Con "Diff con el fichero de trabajo" no hay barra ni casillas, aunque el commit tenga una revisión en curso.
- **Barra:** "Empezar revisión" o "Revisión: n de m · Terminar" va entre el título y los botones de modo, con los mismos estilos que en el detalle. Abrir la vista de diff de una revisión cuenta como actividad.
- **Casilla:** "Revisado", delante del botón del difftool. Marcar y desmarcar también hacen último visto al fichero, como el menú. No se escucha `DiffEvent`: plegar con el botón del Kit no marca nada.
- **Plegados al abrir:** empiezan plegados los revisados, salvo el fichero con el que se abre la vista de diff, que el clic acaba de marcar.
- **Selección:** el fichero seleccionado de la lista es el último visto, y se resalta con el fondo de fila activa además del ojo. Alt+↓/↑ lo cambian y lo hacen último visto, sin marcar.
- **Fichero actual sin último visto:** Alt+R y Alt+↓/↑ parten del fichero que está arriba en la vista. Si no se sabe (binario o plegado), Alt+R toma el primer pendiente y Alt+↓/↑ empiezan por el primero o el último.
- **Alt+R:** si el siguiente pendiente es el mismo fichero (era el único), la revisión termina con el aviso y no salta. El orden es el de la lista de la vista de diff. La lógica de "siguiente pendiente con vuelta" es `Review::next_pending`, en `ramal-core`.
- **Comandos:** `StartReview` y `EndReview` (etiqueta en la paleta "Terminar revisión") actúan sobre la vista de diff si está abierta, y si no sobre el detalle o la comparación. Ninguno de los cinco espera a la operación en curso ni a la acción en marcha. El grupo "Revisión" va el último en la paleta.
- **Contexto de teclas:** `DiffView` (`menus::DIFF`). Un test comprueba que no hay dos atajos iguales en el mismo contexto entre los comandos de Ramal y el editor del rebase.

### Comandos

Siguen el [ADR 0005](../adr/0005-comandos-como-acciones-de-gpui-con-una-tabla-comun.md): cada uno es una acción de gpui sin parámetros con su fila en `TABLE`.

- **Grupo Fichero** (menú de fichero, no sale en la paleta): `MarkFileReviewed` y `MarkFileNotReviewed`, con `IfApplicable` según el estado del fichero de `file_target`. `Facts` gana `review`, que dice si hay revisión y si el fichero está revisado.
- **Grupo nuevo "Revisión"** (sale en la paleta):
  - `StartReview` y `EndReview`, sobre el detalle, la comparación o la vista de diff abierta;
  - `ToggleReviewedAndNext` (Alt+R), `NextPendingFile` (Alt+↓) y `PreviousPendingFile` (Alt+↑), con contexto `DiffView`, sin chocar con los Alt+↑/↓ del editor del rebase, que tiene otro contexto;
  - `ResumeReview…`, `EndReviewFrom…` y `EndAllReviews`, con repo. Si no hay revisiones, `Bloqueado(SinRevisiones)`.
- **Listas de Retomar y Terminar una:** un segundo paso de la paleta, como "Ir a rama o tag…", con filas a medida y su propio filtro (hash, asunto).
- **Retomar:**
  - Construye el `DiffSource` desde el id sin pasar por el grafo: el commit se resuelve con `rev-parse`, y su padre, o el `base` y `untracked` del stash, se leen con `DetailReader`.
  - Si el objeto no existe, sale un diálogo: "La revisión de a1b2c3d4 ya no se puede abrir: el commit no existe" con "Terminarla" y "Cancelar".
- **Terminar todas:** un diálogo de confirmación del Kit. Solo afecta al repo de la pestaña.

**Decidido en el corte 3 ([#131](https://github.com/fcohermoso/ramal/issues/131)):**
- **Nombres y grupo:** `ResumeReview`, `EndReviewFrom` y `EndAllReviews`, en el grupo `Review` ("Revisión"), que la paleta pone entre "Commit seleccionado" y "Operación en curso". Retomar y Terminar una son de la ventana, como "Ir a rama o tag…": abren la paleta en su segundo paso aunque se lancen con una acción. No esperan a la operación en curso ni a la acción en marcha: solo escriben `state.json`. Sin revisiones, `Blocked::NoReviews` va antes que cualquier otro motivo; lanzados igualmente (acción), dan el aviso de siempre con el motivo.
- **La lista:** `palette::review_choices` y `filter_reviews`, datos sin ventana como las refs. El orden es `review::by_activity` (la actividad más reciente arriba; a igualdad, por clave). El filtro mira los hashes completos y los asuntos, así que un hash más largo que el corto también la encuentra. "n de m" sale de lo guardado (`Review::saved_progress`: los revisados, nunca más que el total), porque la lista no lee git. La fecha es la relativa de siempre ("hace 2 horas").
- **Retomar sin el grafo:** en segundo plano, `Repo::has_commit` (`git cat-file -e <hash>^{commit}`) dice si el commit, o cada extremo de la comparación, sigue existiendo. Un commit que está en `git stash list` se abre como stash (contra su base y con sus sin seguimiento); si no, como commit contra su primer padre. Una comparación se abre en el sentido en que empezó. Se abre en el primer pendiente según el orden de la lista de ficheros; si no queda ninguno, en el primero. Retomar cuenta como actividad y corrige el total.
- **Lo que queda debajo:** si el grafo tiene el commit, Retomar abre también su detalle (Esc vuelve ahí, con la revisión). Si no lo tiene, o es una comparación, cierra el detalle que hubiera, para que el menú de la vista de diff no marque ficheros de otra revisión.
- **Diálogos:** los dos son `AlertDialog` del Kit con su propio pie ("Cancelar" y "Terminarla" o "Terminarlas"). El de una revisión perdida se titula "No se puede abrir la revisión". Si git falla al leerla por otro motivo, sale un aviso de error con su mensaje y la revisión no se toca.
- **Icono:** `IconName::Eye`, el mismo del último visto, después de las etiquetas de refs y de stash. La fila lo busca por su hash en las revisiones de la pestaña, sin un `HashSet` aparte. El tooltip usa el mismo "Revisión: n de m" del detalle, con lo guardado.
- **Al momento:** terminar o retomar desde la paleta emite `RepoViewEvent::Reviews` y repinta la pestaña (detalle, comparación y grafo) y la vista de diff abierta.

## Decisiones de tests

Las del MVP y de los PRD 01 y 02, más:

- **Modelo** (`ramal-core/tests/review.rs`), con tests de tabla:
  - clave de commit, de stash y de comparación en los dos sentidos;
  - marcar, desmarcar, último visto y pendientes con renombrados e inversión;
  - ficheros que desaparecen o aparecen;
  - `is_done`, Deshacer y purga a 89 y 91 días.
- **Persistencia** (`ramal-core/tests/state.rs`): ida y vuelta de `RepoState::reviews`, y que un `state.json` sin `reviews` se sigue leyendo.
- **UI** (`ramal-ui/tests/review.rs`, con `TestRepo` y el `TestAppContext` de gpui):
  - empezar desde el detalle, la comparación y la vista de diff;
  - el botón no sale con los cambios sin confirmar;
  - pulsar marca;
  - la casilla pliega;
  - Alt+R salta al siguiente;
  - fin automático y Deshacer;
  - Retomar con el commit fuera de lo cargado y con un commit que ya no existe;
  - Terminar todas;
  - una vista abierta se entera de lo que se hace desde la paleta.
- **Registro de acciones:** los comandos nuevos tienen etiqueta en los dos idiomas y no hay atajos repetidos en un mismo contexto.
- **Lo visual:** en la [lista de prueba manual](../prueba-manual.md), sección "Fase 3 (v0.4), solo Windows". Cada corte añade su parte.

**Hecho de un corte:** como en el PRD 02:
- tests exigidos en verde;
- CI de la PR en verde;
- criterios de aceptación cumplidos;
- si toca UI, su parte de la lista de prueba manual pasada en Windows.

## Fuera de alcance

- Revisar los cambios sin confirmar, solos o en una comparación.
- Marcar ficheros al hacer scroll.
- Comentarios o anotaciones de texto en los ficheros o las líneas, y publicar nada en un proveedor (GitHub, GitLab…).
- Marcar revisadas partes de un fichero (hunks o líneas).
- Compartir revisiones entre máquinas o usuarios, o exportarlas.
- Virtualizar la lista de ficheros de la vista de diff. Hoy no lo está; si un commit con miles de ficheros va lento, se abre aparte.
- Persistir las opciones de diff por repo y demás ajustes del repo: Fase 4 ([PRD 04](04-configuracion-e-integraciones.md)).
- Instaladores y validación en macOS y Linux.

## Notas

### Plan de cortes de la v0.4

Cortes verticales, cada uno una issue con la etiqueta `slice` en el milestone **Fase 3: revisión de código**. No hay corte 0: GPUI Kit 1.0.0 sigue siendo la última versión. El corte 1 va primero; luego, el 2 y el 3 pueden ir en paralelo.

| # | Corte | Historias | Depende de |
|---|---|---|---|
| [1](https://github.com/fcohermoso/ramal/issues/129) | **Revisión en el detalle:**<br>• modelo `ramal-core::review` y `RepoState::reviews`, con purga<br>• empezar y terminar en el detalle y la comparación<br>• negrita y ojo en el detalle<br>• marcar al pulsar, ver y abrir, y menú de fichero<br>• fin automático con Deshacer | 1–6, 8, 9, 16 | — |
| [2](https://github.com/fcohermoso/ramal/issues/130) | **Revisión en la vista de diff:**<br>• botón y contador en la barra<br>• casilla en la cabecera con plegado<br>• negrita y ojo en la lista<br>• Alt+R y Alt+↑/↓ | 1, 2, 6, 7, 9, 10 | 1 |
| [3](https://github.com/fcohermoso/ramal/issues/131) | **Varias revisiones:**<br>• Retomar, Terminar una y Terminar todas en la paleta<br>• icono en el grafo<br>• vistas abiertas al día | 11–15 | 1 |
| [4](https://github.com/fcohermoso/ramal/issues/132) | **Validación y v0.4.0:** pasada de la lista de prueba manual en Windows y publicación. | — | 1–3 |
