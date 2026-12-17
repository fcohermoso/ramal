# PRD 00 — MVP: paridad con neo-git-graph v0.6.0

Mapa de planificación: [Mapa: Ramal](https://github.com/fcohermoso/ramal/issues/1). Términos en cursiva o en negrita salen del [glosario](../../GLOSSARY.md).

## Problema

Git Graph (y su fork neo-git-graph) es la forma más cómoda de ver y manipular el historial de un repo, pero solo existe dentro de VS Code. Quien no usa VS Code, o quiere el grafo en una ventana propia con varios repos a la vez, no tiene una alternativa ligera, nativa y rápida con repos grandes (más de 100.000 commits) en Windows y macOS.

## Solución

**Ramal** es una app de escritorio en Rust que reproduce el comportamiento de neo-git-graph **v0.6.0 (commit `f8ed5df`)** como *paridad de referencia*, con un puñado de extras baratos y un visor de diff propio. Usa el git del sistema (2.31 o posterior), dibuja el *grafo* con *filas estables* y abre un repo grande en menos de 1 s si tiene commit-graph. Una ventana, una pestaña por repo.

El catálogo exacto de lo que hace neo está en [docs/research/catalogo-funciones.md](../research/catalogo-funciones.md) (filas marcadas **neo**). Las funciones marcadas **solo original** pertenecen a las *fases* 1–4 ([01](01-sincronizar-y-stash.md), [02](02-historial-avanzado.md), [03](03-revision-de-codigo.md), [04](04-configuracion-e-integraciones.md)), salvo los extras citados aquí.

## Historias de usuario

### Abrir repos y sesión

1. Como usuario, quiero abrir un repo con un diálogo "Abrir carpeta…", para empezar a ver su historial.
2. Como usuario, quiero soltar una carpeta en la ventana o en el icono de la app, para abrirla sin pasar por el diálogo.
3. Como usuario, quiero ejecutar `ramal [ruta]` (o `ramal .`) desde la terminal, para abrir el repo en el que estoy.
4. Como usuario, quiero que `ramal ruta` con Ramal ya abierto añada una pestaña a la ventana existente, en vez de abrir otra instancia.
5. Como usuario, quiero que al abrir una carpeta dentro de un repo se abra la raíz de ese repo.
6. Como usuario, quiero que al abrir una carpeta que no es un repo se busquen repos en sus subcarpetas (profundidad 2, configurable) y se me ofrezca un selector para abrir uno o todos en pestañas.
7. Como usuario, quiero ver una pestaña por repo y cambiar entre ellas, para trabajar con varios repos en la misma ventana.
8. Como usuario, quiero que al arrancar se restauren las pestañas y la ventana de la última sesión.
9. Como usuario, quiero una pantalla de bienvenida cuando no hay pestañas, con repos recientes (que puedo fijar o quitar), un botón de abrir y una zona para soltar carpetas.
10. Como usuario, quiero un mensaje claro si abro un repo SHA-256 (no admitido), si git no está instalado o si su versión es anterior a 2.31.
11. Como usuario, quiero una vista específica para un repo sin commits.

### Grafo y lista de commits

12. Como usuario, quiero ver el grafo de commits de `--branches --tags` en `--date-order`, con ramas, tags y HEAD como etiquetas, para entender el historial de un vistazo.
13. Como usuario, quiero que la fila de HEAD esté resaltada y la rama actual en negrita.
14. Como usuario, quiero ver las columnas grafo, descripción, fecha, autor y commit, y redimensionarlas con el ratón (y con ← → sobre el separador); los anchos se recuerdan por repo.
15. Como usuario, quiero mostrar u ocultar las columnas Fecha, Autor y Commit desde el menú contextual de la cabecera *(extra)*.
16. Como usuario, quiero que al llegar al final del scroll se carguen más commits automáticamente (300 al abrir, 100 cada vez, configurables) *(extra; sustituye al botón Load More)*.
17. Como usuario, quiero que los commits ya mostrados no cambien de sitio ni de color al cargar más (*filas estables*).
18. Como usuario, quiero que las líneas que cruzan muchas filas sin commits propios se corten con flechas ↓/↑ (al estilo gitk), para que el grafo no se haga inmanejablemente ancho.
19. Como usuario, quiero distinguir un *padre no cargado* (línea que se difumina hacia abajo) de una raíz (la línea termina en el vértice).
20. Como usuario, quiero elegir el estilo del grafo (redondeado o angular) y sus 12 colores.
21. Como usuario, quiero redimensionar la columna del grafo, con recorte como en neo.
22. Como usuario, quiero un filtro de rama en la barra de la pestaña (todas o una sola) y una casilla "Mostrar ramas remotas" recordada por repo.
23. Como usuario, quiero poder abrir cada repo mostrando solo la rama actual (`showCurrentBranchByDefault`).
24. Como usuario, quiero ver la *fila de cambios sin confirmar* con el número de ficheros, en gris, encima de HEAD (desactivable).
25. Como usuario, quiero que un repo grande sin commit-graph me muestre un esqueleto con progreso mientras carga y un aviso no bloqueante "Acelera este repo" que ejecuta `git commit-graph write --reachable` solo si lo acepto; el aviso se puede descartar para siempre por repo y se respeta `core.commitGraph=false`.
26. Como usuario, quiero hacer doble clic en la etiqueta de una rama para hacer checkout (local: directo; remota: diálogo de nombre).

### Detalle de commit y diff

27. Como usuario, quiero hacer clic en un commit para abrir su *detalle de commit* en línea bajo la fila, y cerrarlo con otro clic, con ✕ o con Esc *(Esc es extra)*.
28. Como usuario, quiero que el detalle se centre al abrirse (desactivable).
29. Como usuario, quiero ver en el detalle el hash, los padres, el autor con enlace `mailto:`, la fecha, el committer y el cuerpo del mensaje seleccionable.
30. Como usuario, quiero ver un árbol plegable de ficheros cambiados con su estado (A/M/D/R), `+n/−n`, binarios y renombrados.
31. Como usuario, quiero abrir el detalle de la fila de cambios sin confirmar, con sus ficheros (incluidos los no seguidos, como añadidos) *(extra)*.
32. Como usuario, quiero hacer clic en un fichero del detalle para abrir la *vista de diff*, que ocupa la pestaña, con la lista de ficheros a la izquierda y todos los diffs en un solo scroll, con ese fichero a la vista; Esc vuelve al grafo.
33. Como usuario, quiero ver el diff lado a lado la primera vez y que después se recuerde el último modo (unificado o lado a lado).
34. Como usuario, quiero que el diff marque los cambios dentro de la línea por palabras (con opción de caracteres o solo líneas) y con resaltado de sintaxis.
35. Como usuario, quiero que los ficheros con más de 2.000 líneas cambiadas empiecen plegados, y que binarios y renombrados muestren su cabecera.
36. Como usuario, quiero un botón "Open in <tool>" en cada fichero que lance mi difftool de git, o una pista para configurarlo si no tengo ninguno.

### Acciones (menús contextuales)

37. Como usuario, quiero que cada acción con riesgo pida confirmación en un diálogo, que el diálogo recuerde mi última elección (global por diálogo) y que Enter ejecute la acción principal y Esc cancele.
38. Como usuario, quiero que los campos de nombre de ref se validen con las reglas de `git check-ref-format`.
39. Como usuario, quiero ver un indicador mientras corre una acción y no poder lanzar otra escritura a la vez en ese repo.
40. Como usuario, quiero que, si git falla, se muestre su salida tal cual junto con la orden que se ejecutó.
41. **Commit:** Add Tag… (nombre, anotado/ligero, mensaje), Create Branch…, Checkout…, Cherry Pick… (selector de padre en merges), Revert… (selector de padre en merges, `--no-edit`), Merge into current branch… (`--no-ff` marcado por defecto), Reset current branch to this Commit… (Soft / Mixed / Hard), Copy Commit Hash y Copy Commit Subject *(extra)*.
42. **Rama local:** Checkout Branch, Rename Branch…, Delete Branch… (Force Delete), Merge into current branch…, Copy Branch Name.
43. **Rama remota:** Checkout Branch… (nombre local propuesto), Copy Branch Name.
44. **Tag:** Delete Tag…, Push Tag… (a `origin`), Copy Tag Name.

### Refresco

45. Como usuario, quiero un botón Refrescar y Ctrl/Cmd+R *(extra)*.
46. Como usuario, quiero que los cambios hechos fuera de Ramal (terminal, IDE) aparezcan solos: los de refs refrescan el grafo; los del directorio de trabajo solo la fila de cambios sin confirmar.
47. Como usuario, quiero que un refresco no me mueva de donde estaba: el scroll se ancla al commit visible arriba y se conservan selección y detalle si el commit sigue existiendo.
48. Como usuario, quiero que las pestañas en segundo plano se marquen como pendientes y se refresquen al activarlas, y que al volver a la ventana se compruebe si algo cambió.

### Preferencias, tema e idioma

49. Como usuario, quiero una ventana de Preferencias (Cmd+, / Ctrl+,) con: formato de fecha (fecha y hora, solo fecha, ISO con hora, ISO sin hora, relativa), tipo de fecha (autor o commit), estilo y colores del grafo, commits iniciales y por carga, centrar detalle, mostrar cambios sin confirmar, mostrar solo la rama actual al abrir, profundidad de búsqueda de repos, columnas visibles por defecto, tema e idioma.
50. Como usuario, quiero que el tema siga al del sistema (claro u oscuro) con la opción de forzar uno.
51. Como usuario, quiero la interfaz en inglés o en español, según el sistema o lo que elija en Preferencias (se aplica al reiniciar).
52. Como usuario avanzado, quiero poder editar `settings.toml` a mano; un valor inválido usa el valor por defecto y me avisa.
53. Como usuario, quiero una barra de menús nativa (Archivo, Ver, Repositorio, Ayuda) con atajos estándar de cada plataforma.

### Instalación

54. Como usuario de Windows 10 22H2/11 x64, quiero un instalador NSIS por usuario, sin permisos de administrador.
55. Como usuario de macOS 13+ en Apple Silicon, quiero una `.app` en un `.dmg`.

## Decisiones de implementación

Las decisiones de fondo están en los ADRs; aquí se resumen y se enlazan.

- **Stack de UI:** gpui a través de GPUI Kit 1.0.x, motor `gpui-pre`, versión exacta fijada ([ADR 0002](../adr/0002-stack-de-ui-gpui-con-gpui-kit.md)). macOS es condición de revisión: [Validar gpui + GPUI Kit en macOS](https://github.com/fcohermoso/ramal/issues/16) debe estar cerrado antes de empezar los cortes de UI.
- **Crates** ([ADR 0004](../adr/0004-nucleo-sin-gpui-e-historial-por-columnas.md)):
  - `ramal-git`: localiza git (PATH; en macOS también `/usr/bin/git` y Homebrew; en Windows las rutas típicas de Git for Windows), comprueba la versión (≥ 2.31) y el formato de objetos, lanza procesos con `LC_ALL=C` y `LANGUAGE=` (y `GIT_TERMINAL_PROMPT=0` en lo no interactivo), parsea la salida con funciones puras sobre bytes y construye las órdenes de escritura a partir de valores `Action`.
  - `ramal-graph`: layout fila a fila con filas estables, corte de líneas largas (anticipación N≈100), padres no cargados ([ADR 0001](../adr/0001-layout-del-grafo-por-filas-estables.md)). El port exacto del layout de neo vive solo en sus tests.
  - `ramal-core`: sesión por repo (historial, refs, fila de cambios sin confirmar, detalle con caché LRU de 50, refresco, cola de acciones), ajustes y estado persistido. Sin dependencia de gpui.
  - `ramal-ui`: vistas gpui/GPUI Kit (pestañas, grafo con `uniform_list` y pintado por fila, detalle, vista de diff, diálogos, Preferencias, bienvenida).
  - `ramal` (binario): arranque, argumentos, instancia única.
- **Lectura del historial** ([research/backend-git](../research/backend-git.md)): un único `git log -z --date-order` en streaming sobre `--branches --tags [--remotes]` más `show-ref`; el historial se guarda por columnas (hashes `[u8; 20]`, padres como índices `u32`, autores internados, asuntos en un búfer, aristas en un búfer común). Presupuesto: ≤ 64 MB para 175k commits.
- **Concurrencia:** hilos del sistema y procesos git, sin tokio. Instantáneas inmutables (`Arc`) por bloque, sin locks al pintar. Cada carga lleva un número de generación; las obsoletas se descartan y sus procesos se matan.
- **Detalle:** 3 procesos git en paralelo (`show` del resumen, `diff-tree --name-status --numstat --find-renames --diff-filter=AMDR --root`); cambios sin confirmar con `git status --porcelain=v2 -z` y `git diff HEAD`.
- **Vista de diff** ([ADR 0003](../adr/0003-visor-de-diff-con-el-componente-de-gpui-kit.md)): componente `Diff` de GPUI Kit alimentado con `git diff-tree -p` (contra el primer padre) o `git diff HEAD`; resaltado con la feature `syntect` y un mapeo de colores ajustado; difftool con `git difftool --no-prompt <hash>^! -- <ruta>`.
- **Acciones de escritura:** cola por repo, de una en una; el vigilante se silencia durante la acción y se hace un único refresco al terminar.
- **Refresco** ([#13](https://github.com/fcohermoso/ramal/issues/13)): vigilante de `.git/HEAD`, `refs/`, `packed-refs`, `config`, `logs/refs/stash` (250 ms) y del directorio de trabajo e índice (≈ 500 ms, solo `git status`); `.git/objects` nunca. Al recuperar el foco, huella `git rev-parse HEAD` + `git show-ref`.
- **Persistencia** ([#14](https://github.com/fcohermoso/ramal/issues/14)): `settings.toml` y `state.json` en `%APPDATA%\Ramal` / `~/Library/Application Support/Ramal`; estado por repo con clave en la ruta canónica de su raíz; nunca se escribe en `.git` (salvo el commit-graph con permiso).
- **Instancia única:** socket local (named pipe / socket Unix); la segunda invocación envía la ruta y termina.
- **i18n** ([#19](https://github.com/fcohermoso/ramal/issues/19)): `rust-i18n`, `locales/en.yml` y `locales/es.yml`, macro `t_count!` para plurales, fechas con `jiff`, idioma con `sys-locale`.
- **Empaquetado** ([research/empaquetado-firma](../research/empaquetado-firma.md), [#10](https://github.com/fcohermoso/ramal/issues/10)): `cargo-packager`, NSIS por usuario en Windows x64 y `.dmg` en macOS arm64, sin firmar.
- **Accesibilidad:** la que dé GPUI Kit/AccessKit; sin requisitos adicionales en el MVP.

## Decisiones de tests

Según [Estrategia de tests](https://github.com/fcohermoso/ramal/issues/20):

- Parsers de `ramal-git` con snapshots (`insta`) de salidas reales de git 2.31 y del último.
- Repos de prueba generados con `TestRepo` sobre git real (fechas y autor fijos); historiales grandes con `git fast-import`.
- Layout con `proptest` (aristas válidas, sin cruces por vértices ajenos, filas estables por bloques = de una vez, carriles acotados), snapshots ASCII de unas 20 historias y el port de neo como oráculo.
- `ramal-core` con tests de integración sobre git real, sin mocks.
- UI con `TestAppContext` solo para lógica; lo visual en la [lista de prueba manual](../prueba-manual.md).
- CI: Windows y Linux con git 2.31 (solo `ramal-git` y `ramal-core`) en cada PR a `main`; macOS y `ramal-bench` al fusionar en `main`, porque los runners de macOS pueden tardar horas; los instaladores a mano y con cada etiqueta `v*`. `ramal-bench` falla en CI solo por memoria; los tiempos (CPython < 1 s con commit-graph, scroll sin frames perdidos) se comprueban en local antes de cerrar el MVP.

**Hecho de un corte:** tests exigidos en verde, CI de la PR en verde (Windows y Linux), y macOS en verde tras fusionarla, criterios de aceptación cumplidos y, si toca UI o rendimiento, su parte de la lista de prueba manual y el presupuesto de `ramal-bench`.

## Fuera de alcance

- Todo lo marcado **solo original** en el catálogo que no esté en las historias anteriores: va a las fases 1–4.
- Lo que solo existe por ser extensión de VS Code (`tabIconColourTheme`, botón de SCM, barra de estado, devcontainers) y los avatares.
- Create Archive, ocultar acciones de menú una a una, mapeos propios de emojis, reasignar atajos, valores por defecto configurables de los diálogos.
- Repos SHA-256; editor de conflictos propio; sacar una pestaña a otra ventana; "Abrir en Ramal" desde el Explorador/Finder; Linux como plataforma soportada.
- Distribución pública: firma, notarización, auto-update, tiendas y gestores de paquetes.

## Notas

### Plan de cortes del MVP

Cortes verticales, cada uno una issue con la etiqueta `slice` en el milestone **MVP**. Los cortes 1 y parte del 6 y 7 son del núcleo y pueden empezar antes de validar macOS; los demás dependen de [#16](https://github.com/fcohermoso/ramal/issues/16).

| # | Corte | Depende de |
|---|---|---|
| 1 | **Núcleo del historial sin UI:** workspace, CI, `rust-toolchain.toml`, localizar git, carga en streaming al modelo por columnas, layout fila a fila con sus tests y oráculo, `ramal-bench` (memoria en CI). | — |
| 2 | **Ver el grafo:** `ramal ruta` abre una ventana con el grafo, refs, columnas redimensionables, HEAD resaltado, carga automática al hacer scroll, aviso de commit-graph y esqueleto de carga. | 1, #16 |
| 3 | **Detalle de commit:** detalle en línea, árbol de ficheros, fila de cambios sin confirmar y su detalle, Esc. | 2 |
| 4 | **Vista de diff:** componente `Diff`, modos, palabras, syntect, plegado, binarios, difftool. | 3 |
| 5 | **Repos y sesión:** diálogo, arrastrar y soltar, toplevel, selector de subcarpetas, pestañas, bienvenida, recientes, restaurar sesión, instancia única, `state.json`. | 2 |
| 6 | **Refresco:** vigilantes de dos niveles, huella al foco, pestañas pendientes, anclaje por hash, botón y Ctrl/Cmd+R. | 2 (la lógica en `ramal-core` puede empezar tras 1) |
| 7 | **Cola de acciones y menús de rama y tag:** `Action`, diálogos con última elección, validación de nombres, indicador y errores; menús de rama local, remota y tag, doble clic en etiqueta. | 2 (la cola en `ramal-core` puede empezar tras 1) |
| 8 | **Menú de commit:** tag, rama, checkout, cherry-pick, revert, merge, reset, copiar hash y asunto. | 7 |
| 9 | **Preferencias y vista:** `settings.toml`, ventana de Preferencias, tema, filtro de rama, casilla de remotas, columnas visibles, menú nativo y atajos. | 5 |
| 10 | **Español:** `locales/es.yml` completo, formatos de fecha y plurales, test de claves en CI. | 9 |
| 11 | **Instaladores:** `cargo-packager` (NSIS y `.dmg`), pasada completa de la lista de prueba manual y del presupuesto de tiempo con CPython. | 4, 6, 8, 10 |
