# PRD 02 — Fase 2 (v0.3): historial avanzado

Mapa de planificación: [Mapa: Ramal v0.3, historial avanzado](https://github.com/fcohermoso/ramal/issues/80). Parte del [PRD del MVP](00-mvp.md) y del [PRD 01](01-sincronizar-y-stash.md), cuyas decisiones siguen vigentes. Términos en cursiva o en negrita salen del [glosario](../../GLOSSARY.md).

## Problema

En repos grandes, la v0.2 se queda corta para trabajar con el historial:
- No hay forma de encontrar un commit salvo haciendo scroll.
- Solo se puede filtrar por una rama.
- No se puede comparar dos puntos del historial.
- No se puede reescribir una rama: ni rebase, ni quitar un commit, ni squash.

La barra de *operación en curso* de la v0.2 tampoco conoce el rebase ni deja cambiar el mensaje al continuar. Además, los menús son closures sueltas, así que no hay un sitio común desde el que lanzar cualquier comando por su nombre.

## Solución

La **v0.3.0** trae lo siguiente:
- **Navegación:** el *buscador* (Ctrl+F), ir a HEAD (Ctrl+H) y la *paleta de comandos* (Ctrl+Shift+P), sobre un registro de acciones que comparten menús, atajos y paleta.
- **Qué se carga:** el *filtro de ramas* múltiple con *patrones de ramas*; ocultar tags, stashes, remotas y `origin/HEAD`; tres órdenes y *first parent*.
- **Presentación:** opciones de presentación del grafo y del detalle, entre ellas el detalle anclado abajo.
- **Comparación y ficheros:** la *comparación* de dos commits (o de un commit con los cambios sin confirmar) y un menú de fichero.
- **Mensajes:** *estado de firma*, `.mailmap`, gitmoji, Markdown en línea y URLs.
- **Reescribir la historia:** rebase normal e interactivo con un editor propio de la *lista del rebase*, *Drop*, y *Squash*, No Commit y Record Origin en merge, cherry-pick y pull. La barra de operación en curso aprende el rebase, `git am` y "Continuar con otro mensaje…".

Sale **solo para Windows** (macOS y Linux en pausa), como la v0.2. Toda la fase sale junta como v0.3.0; entretanto solo hay parches 0.2.x.

Investigaciones:
- [rebase-guiado](../research/rebase-guiado.md);
- [squash-y-no-commit](../research/squash-y-no-commit.md);
- [componentes-gpui-kit](../research/componentes-gpui-kit.md);
- [orden-y-filtros](../research/orden-y-filtros.md);
- [firmas-mailmap-gitmoji](../research/firmas-mailmap-gitmoji.md).

Prototipo: rama `prototype/editor-lista-rebase` ([#94](https://github.com/fcohermoso/ramal/issues/94)).

## Historias de usuario

### Buscador e ir a HEAD

1. Como usuario, quiero abrir con Ctrl+F una barra de búsqueda bajo la barra de la pestaña. Debe tener:
   - campo;
   - contador "3 de 27";
   - ↑ ↓;
   - botones Aa y .*;
   - casilla "Abrir detalle";
   - ✕.

   Si ya está abierta, Ctrl+F la enfoca y selecciona su texto.
2. Como usuario, quiero que busque al instante, mientras escribo (con unos 150 ms de espera), entre los commits y stashes que muestra el grafo con el filtro actual, por estos campos:
   - asunto;
   - nombre y email del autor;
   - hash (un prefijo de 4 o más caracteres);
   - fecha tal como se ve;
   - nombres de rama, tag y stash.
3. Como usuario, quiero que por defecto busque texto contenido sin distinguir mayúsculas. Aa distingue mayúsculas y .* busca por expresión regular; las dos se recuerdan. Una regex inválida pone el campo en rojo y no busca.
4. Como usuario, quiero ir a la siguiente coincidencia (más antigua) con Enter y a la anterior con Shift+Enter. Al llegar al final, vuelve al principio con un aviso discreto. Las filas con coincidencia llevan un fondo tenue, la actual uno más fuerte, y el texto encontrado sale resaltado.
5. Como usuario, quiero que, si se acaban las coincidencias y el historial no está cargado entero, se me ofrezca "Buscar en todo el historial", que carga el resto y sigue. Nunca se carga todo sin pedirlo.
6. Como usuario, quiero que con "Abrir detalle" marcada (y recordada) cada salto abra el detalle. Sin marcar, solo selecciona y centra.
7. Como usuario, quiero que un refresco conserve la búsqueda y la coincidencia actual, que se identifica por hash. Esc con el foco en la barra la cierra.
8. Como usuario, quiero ir a HEAD con Ctrl+H (y desde el menú Ver):
   - selecciona y centra HEAD, y pasa a su detalle si el detalle estaba abierto;
   - si HEAD no está cargado, carga hasta encontrarlo;
   - si el filtro lo excluye, avisa "HEAD no está en el filtro actual".

### Paleta de comandos

9. Como usuario, quiero abrir con Ctrl+Shift+P (y desde Ver → "Paleta de comandos…") una lista filtrable de comandos en un diálogo centrado que se cierra con Esc.
10. Como usuario, quiero los comandos en estos grupos:
    - **Recientes:** los 5 últimos.
    - **Global:** abrir carpeta, cerrar pestaña, preferencias, cambiar de pestaña.
    - **Repositorio:** refrescar, Fetch, Pull, Push, mostrar remotas, buscar, ir a HEAD, stash siguiente y anterior, opciones de vista.
    - **Commit seleccionado «asunto»:** las acciones de su menú, que abren el mismo diálogo.
    - **Operación en curso**, si la hay: Continuar, Continuar con otro mensaje…, Saltar, Abortar.
11. Como usuario, quiero un comando "Ir a rama o tag…" que abra un segundo paso con las refs y, al elegir una, la seleccione en el grafo. Las acciones sobre una rama concreta siguen solo en los menús.
12. Como usuario, quiero que los comandos que no aplican no salgan, y que los bloqueados (por una operación en curso o una acción en marcha) salgan atenuados con su motivo y no se puedan lanzar.
13. Como usuario, quiero que el filtro busque en la etiqueta y en palabras clave, también en los nombres en inglés y de git ("cherry-pick", "stash", "reset"…), y que cada fila muestre su atajo.
14. Como usuario, quiero que sin ningún repo abierto la paleta solo ofrezca el grupo Global.
15. Como usuario, quiero que un comando bloqueado diga el mismo motivo en el menú, en la paleta y al pulsar su atajo.

### Qué commits se cargan

16. Como usuario, quiero que el filtro de ramas sea un combobox de selección múltiple con casillas:
    - Todas;
    - Rama actual, que sigue a HEAD al hacer checkout;
    - las ramas locales;
    - las remotas;
    - mis patrones.

    Marcar una rama desmarca Todas, y sin nada marcado vuelve a Todas. El campo resume lo elegido, por ejemplo "main, release/* +2".
17. Como usuario, quiero escribir un patrón en el campo (`release/*`) y añadirlo con "Añadir patrón «release/*»". La sintaxis es:
    - `*` dentro de un segmento;
    - `**` a través de `/`;
    - `?`.

    Se compara con el nombre corto de ramas locales y remotas (no con tags), se guarda en el repo y se borra con ✕ en su fila. Una rama nueva que encaje aparece sola en el siguiente refresco.
18. Como usuario, quiero ocultar desde el menú Ver los tags, los stashes y las ramas remotas. Sus commits dejan de cargarse; la casilla de remotas de la barra es la misma opción. Por defecto todo está visible.
19. Como usuario, quiero ocultar la etiqueta `origin/HEAD` sin que el grafo se recargue.
20. Como usuario, quiero que con una selección explícita de ramas solo se carguen esas. La casilla de remotas filtra qué remotas ofrece el combobox, y ocultar tags y stashes sigue valiendo.
21. Como usuario, quiero elegir en Ver → Orden entre "Fecha de commit" (por defecto), "Fecha de autor" y "Topológico".
22. Como usuario, quiero que con "Fecha de autor" se vea el esqueleto de carga mientras tarda (puede pasar de 1 s en repos con tags antiguos), sin el aviso del commit-graph, que no lo arreglaría.
23. Como usuario, quiero una casilla **First parent** en Ver que de cada merge solo siga el primer padre, sin flechas cortadas que no llegan a ningún sitio. El detalle sigue mostrando todos los padres.
24. Como usuario, quiero que los stashes se coloquen bien con cualquier orden:
    - por fecha de autor con "Fecha de autor";
    - justo encima de su base con "Topológico".

    Con un filtro, solo salen los stashes cuya base está en alguna rama del filtro.
25. Como usuario, quiero que el filtro, los patrones, lo oculto, el orden y first parent se recuerden por repo al reabrirlo. Una rama guardada que ya no existe se quita sin aviso, y si no queda nada se vuelve a Todas.
26. Como usuario, quiero que al cambiar cualquiera de estas opciones el grafo se quede en el commit seleccionado. Si ya no está, en HEAD; si tampoco, arriba. Mientras carga, la selección y el detalle se mantienen.

### Presentación del grafo y del detalle

27. Como usuario, quiero cambiar las opciones de presentación desde el menú Ver y desde Preferencias, y que valgan para todos los repos. Cambiarlas solo repinta.
28. Como usuario, quiero "Atenuar merges" y "Atenuar lo que no es de HEAD", desmarcadas por defecto:
    - pintan el texto y el vértice al 50 %, sin tocar las líneas;
    - la fila seleccionada y la coincidencia del buscador se ven siempre normales.
29. Como usuario, quiero un tooltip al dejar el ratón unos 500 ms sobre un vértice, con:
    - el asunto completo;
    - el autor con su correo;
    - la fecha absoluta;
    - el hash corto;
    - las refs.

    En un stash muestra su mensaje y su commit base; en la fila de cambios sin confirmar no sale.
30. Como usuario, quiero que una rama local y su upstream en el mismo commit salgan como una *etiqueta combinada* "main ⇅ origin". Su menú lleva las acciones de la local y, en un submenú, las de la remota. Está activada por defecto, con la casilla "Combinar ramas locales y remotas".
31. Como usuario, quiero elegir en Ver → Detalle entre "En línea" (por defecto) y "Abajo":
    - "Abajo" es un panel bajo el grafo, con un divisor que se puede arrastrar y cuya altura se recuerda;
    - muestra siempre la fila seleccionada, y "Selecciona un commit" si no hay ninguna;
    - Esc quita la selección.
32. Como usuario, quiero un conmutador árbol | lista en la cabecera de ficheros del detalle (commit, stash, cambios sin confirmar y comparación), recordado:
    - la lista muestra la ruta completa con la carpeta atenuada;
    - el árbol compacta siempre las cadenas de carpetas de hijo único (`crates/ramal-ui/src`).
33. Como usuario, quiero que los padres del detalle sean hashes cortos enlazados con el asunto en un tooltip. Al pulsar uno, se selecciona con su detalle, cargando hasta encontrarlo.
34. Como usuario, quiero estos atajos con el detalle abierto:
    - ↑/↓: ir a la fila anterior o siguiente sin cerrarlo;
    - Ctrl+↑/↓: ir al hijo o al padre por primer padre;
    - Ctrl+Shift+↓: ir al segundo padre de un merge;
    - Ctrl+Shift+↑: ir a otro hijo, si hay varios.

### Comparación y menú de fichero

35. Como usuario, quiero comparar el commit de mi detalle con otro haciendo Ctrl+clic en su fila, o desde el menú del commit con "Comparar con el seleccionado":
    - se compara del más antiguo al más nuevo, árbol con árbol, sin merge-base;
    - la cabecera dice "a1b2c3d → e4f5g6h" con los dos asuntos;
    - ⇄ invierte el sentido;
    - pulsar un fichero abre la vista de diff.
36. Como usuario, quiero ver las dos filas de la comparación resaltadas. Ctrl+clic en otra fila cambia la segunda; Ctrl+clic en una de las dos, Esc o ✕ vuelven al detalle normal.
37. Como usuario, quiero comparar un commit con los cambios sin confirmar (Ctrl+clic en esa fila, o "Comparar con los cambios sin confirmar"). Incluye trabajo e índice, con un grupo aparte "Sin seguimiento", y se refresca sola.
38. Como usuario, quiero comparar un stash como un commit más, por su estado de trabajo guardado.
39. Como usuario, quiero un menú contextual en cada fichero del detalle de commit, de stash y de comparación, y en la lista de la vista de diff, con estas entradas:
    - Ver el fichero en esta revisión;
    - Diff con el fichero de trabajo;
    - Abrir;
    - Mostrar en la carpeta;
    - Reset del fichero a esta revisión…;
    - Copiar ruta relativa;
    - Copiar ruta absoluta.

    En los cambios sin confirmar solo salen Abrir, Mostrar en la carpeta y copiar rutas.
40. Como usuario, quiero que "esta revisión" sea:
    - en un commit, el propio commit (su estado después);
    - en un stash, su árbol;
    - en una comparación, el lado nuevo;
    - en un fichero renombrado, el que tiene la ruta nueva.
41. Como usuario, quiero que el reset de un fichero pida confirmación ("Se perderán los cambios sin confirmar de <ruta>"). Está bloqueado durante una operación en curso. Si el fichero no existe en esa revisión, sale atenuado con su motivo, y lo mismo Abrir si ya no existe en el trabajo.
42. Como usuario, quiero ver un fichero en una revisión en una vista de solo lectura que ocupa la pestaña:
    - tiene resaltado y números de línea, y la barra dice la ruta y "en a1b2c3d";
    - Esc vuelve;
    - un binario dice "Fichero binario (n KB)";
    - de más de 5 MB, avisa y no lo carga.

### Mensajes

43. Como usuario, quiero ver en el detalle una fila "Firma" que no retrase el resto del detalle, con estos valores:

    | Valor | Color |
    |---|---|
    | "✔ Verificada", con el firmante | verde |
    | "✔ Válida, confianza desconocida" | verde atenuado |
    | "Firma o clave caducada" | ámbar |
    | "Clave revocada" | rojo |
    | "Firma no válida" | rojo |

    Un tooltip da la huella y la confianza. Los commits sin firma no la muestran.
44. Como usuario, quiero que una firma que no se pudo comprobar diga "Firmado, sin verificar: <motivo>", en gris:
    - falta la clave;
    - falta `allowedSignersFile`;
    - no se puede lanzar gpg.

    Nunca debe decir "no válida" ni "sin firma". Un ajuste en Preferencias, activado por defecto, apaga la fila.
45. Como usuario, quiero que se aplique siempre el `.mailmap` del repo en:
    - la columna de autor;
    - el detalle (autor y committer);
    - el tooltip;
    - el buscador.
46. Como usuario, quiero ver los shortcodes de gitmoji (`:sparkles:`) como su emoji en el grafo, el detalle y el tooltip:
    - los desconocidos se dejan tal cual;
    - el buscador busca sobre el texto original;
    - tiene un ajuste, activado por defecto.
47. Como usuario, quiero que en el asunto del grafo y en el detalle se vean `` `código` ``, `**negrita**`, `*cursiva*` y `~~tachado~~`:
    - sin títulos, listas ni bloques;
    - conservando los saltos de línea del cuerpo;
    - con un ajuste, activado por defecto.
48. Como usuario, quiero que las URLs `http(s)://` del detalle sean enlaces que abren el navegador, con "Copiar enlace" en el clic derecho. En el grafo no se enlazan.

### Operación en curso

49. Como usuario, quiero que la barra de operación en curso muestre los rebases, también los empezados fuera de Ramal: "Rebase de main sobre origin/main · 3 de 7". Tiene Continuar, Saltar y Abortar (con confirmación), y en una parada por `edit` dice "Parado para editar «asunto»". Conflictos y bloqueos funcionan como en la v0.2.
50. Como usuario, quiero que un rebase del backend antiguo (`rebase-apply`) se vea igual. Un `git am` empezado fuera muestra "Aplicando parches (git am) · n de m", con Continuar, Saltar y Abortar.
51. Como usuario, quiero "Continuar con otro mensaje…" junto a Continuar en rebase, merge, squash, cherry-pick y revert. Abre un diálogo con el mensaje que propone git y continúa con el que yo escriba, conservando el autor original.
52. Como usuario, quiero que un squash parado (por conflictos o pedido sin commit) se vea como "Squash de topic en main", con Continuar (confirma con su mensaje), Continuar con otro mensaje… y Abortar, sin Saltar.
53. Como usuario, quiero que un cherry-pick sin commit se vea como "Cherry-pick de «asunto» sin commit", con Continuar, Continuar con otro mensaje… y Abortar. Una secuencia `-n` empezada fuera solo ofrece Abortar, con "Termínalo en la terminal".

### Squash, No Commit y Record Origin

54. Como usuario, quiero una casilla **Squash** en Merge y en "Pull into current branch…":
    - muestra un mensaje editable prerrellenado: "Squash de topic en main" y una línea `* asunto` por commit traído, como mucho 50 y "… y N más";
    - si sale limpio, se confirma en el acto como un commit normal de un padre.

    Con Squash marcado se desactiva No fast-forward.
55. Como usuario, quiero una casilla **No Commit** en Merge (fuerza `--no-ff`) y en Cherry-pick. Deja los cambios preparados y la barra de operación en curso con Continuar activo desde el principio.
56. Como usuario, quiero una casilla **Record Origin** en Cherry-pick que añada "(cherry picked from commit …)". Es compatible con No Commit y con la elección de padre.
57. Como usuario, quiero que Squash, No Commit y Record Origin se recuerden y empiecen desmarcadas. El botón Pull de la barra no cambia.

### Rebase y Drop

58. Como usuario, quiero dos entradas:
    - "Rebase current branch on this Commit…" en el menú de commit;
    - "Rebase current branch on Branch…" en el de rama local y remota.

    No salen sobre la rama actual ni sobre antepasados de HEAD, y están bloqueadas durante una operación en curso.
59. Como usuario, quiero que con cambios sin confirmar el diálogo diga "Hay cambios sin confirmar: haz Stash o descártalos" y no deje lanzar.
60. Como usuario, quiero en el diálogo del rebase:
    - **Ignore Date:** desmarcada y recordada por repo, con la nota "Reescribe todos los commits del rango con la fecha de hoy".
    - **Launch Interactive Rebase:** recordada.

    Si el rango tiene merges, el interactivo se desactiva con un aviso que dice cuál, y el rebase normal los aplana.
61. Como usuario, quiero que el rebase interactivo abra el editor de la *lista del rebase* en una vista que ocupa la pestaña:
    - a la izquierda, la lista, del commit más antiguo arriba (como git) al más nuevo, con la línea "se aplica de arriba abajo, sobre <base>";
    - a la derecha, el panel del mensaje.
62. Como usuario, quiero que cada fila tenga un asa, la acción en un desplegable de color (pick, reword, edit, squash, fixup, drop), el hash, el asunto, el autor y la fecha:
    - los squash y fixup salen sangrados bajo su commit, con un conector;
    - los drop salen tachados.
63. Como usuario, quiero reordenar con Alt+↑/↓ y arrastrando por el asa, con un indicador de dónde caerá.
64. Como usuario, quiero manejar el editor con el teclado:
    - ↑/↓ eligen fila;
    - P, R, E, S, F y D cambian la acción (R lleva el foco al mensaje);
    - Enter enfoca el mensaje;
    - Esc sale del mensaje o cancela;
    - Ctrl+Enter lanza.
65. Como usuario, quiero que el panel derecho muestre, según la fila:
    - en un grupo con squash, el mensaje combinado editable ("«asunto» + n squash + m fixup", con "Restablecer mensaje" si lo edité);
    - en un reword, el mensaje editable;
    - en un fixup, que su mensaje se descarta, con "Ir al commit resultante";
    - en un drop, "Este commit se quitará";
    - en un pick o edit, el mensaje de solo lectura y "Pulsa R para cambiar el mensaje".
66. Como usuario, quiero que el mensaje combinado empiece con el de la cabeza (o su reword) y los de cada squash, separados por una línea en blanco. Los fixup no aportan nada.
67. Como usuario, quiero que el pie del editor valide antes de lanzar:
    - un squash o fixup sin commit anterior marca la fila con ⛔ y bloquea "Lanzar rebase";
    - un mensaje vacío también lo bloquea;
    - quitar todos los commits avisa "<rama> quedará en <base>";
    - sin cambios, sale una nota.
68. Como usuario, quiero que Cancelar (o Esc) vuelva al grafo sin tocar nada, y que "Lanzar rebase" ejecute exactamente lo que veo, sin que git me pida ningún mensaje por el camino.
69. Como usuario, quiero **Drop…** en el menú de commit, con la confirmación "Quitar «asunto» de la historia de <rama>; se reescriben N commits". Está desactivado, con el motivo en un tooltip, si:
    - el commit no es antepasado de HEAD;
    - es un merge;
    - hay merges después de él;
    - hay cambios sin confirmar;
    - es el único commit de la rama.

## Decisiones de implementación

### Registro de acciones y paleta

Según [Paleta de comandos y registro de acciones](https://github.com/fcohermoso/ramal/issues/89) y el [ADR 0005](../adr/0005-comandos-como-acciones-de-gpui-con-una-tabla-comun.md).

- **Acciones:** cada comando es una acción de gpui sin parámetros que actúa sobre la pestaña activa y su selección.
- **Menús:** los menús contextuales seleccionan primero la fila y luego despachan esa acción. Desaparecen las closures `MenuAction` y las variantes `Ask` como vía de lanzamiento.
- **Tabla:** una tabla en `ramal-ui` da, por acción:
  - la etiqueta i18n;
  - el grupo;
  - las palabras clave;
  - un predicado `Disponible | NoAplica | Bloqueado(motivo)`.

  Menús, paleta y atajos la consultan.
- **Paleta:** `Command` de GPUI Kit dentro de `WindowExt::open_dialog`, tamaño grande, con el filtro del Kit (subcadena sobre la etiqueta y las palabras clave). El atajo de cada fila sale de `CommandItem::action`.
  - Si `Command` no admite filas desactivadas, las bloqueadas usan una fila a medida (`child`) y al confirmarlas se muestra el motivo.
  - Recientes: 5, globales, en `state.json`.
- **Atajos:** Ctrl+Shift+P no choca con los actuales (Ctrl+O/W/R/S/Shift+S/coma, Ctrl+F, Ctrl+H) ni con el Shift+F10 del Kit.

**Decidido en el corte 1 ([#99](https://github.com/fcohermoso/ramal/issues/99)):**
- **Dónde vive:** `ramal-ui/src/commands.rs`. Una macro declara a la vez las acciones de gpui (`ramal::CheckoutCommit`…), el enum `Command` y la tabla `TABLE`, así que no puede haber una acción sin fila ni una fila sin acción. Las acciones que ya existían (`Refresh`, `OpenFolder`, `Quit`…) se mueven ahí y se reexportan con el mismo nombre.
- **Predicado sin ventana:** `availability(comando, &Facts)`, sobre una foto plana de la pestaña (hay repo, acción en marcha, operación en curso, conflictos, remotos, upstream, cambios, selección). Se prueba con tests de tabla, sin gpui.
- **Orden del predicado:** primero si aplica (`NoAplica`), luego la operación en curso y luego la acción en marcha (`Bloqueado`). Así, Checkout de la rama actual durante un merge sale desactivado sin tooltip, porque no aplica, en vez de con "Hay un merge en curso".
- **La acción en marcha es un motivo:** `Bloqueado(AcciónEnMarcha)`, con el texto "Espera a que termine la acción en marcha". Hasta ahora esas entradas salían desactivadas sin tooltip; ahora lo llevan, como pide la historia 12. Continuar con conflictos es `Bloqueado(Conflictos(n))`, con el texto de siempre.
- **Selección:** la pestaña guarda qué fila o etiqueta abrió su último menú (y la que recibe un doble clic), con lo que el menú mostraba (hash, asunto, nombre, padres de un merge), no el número de fila, para que un refresco no cambie el objetivo. El corte 2 decidirá si abrir el detalle también selecciona.
- **Menús de fila:** su contenido es una lista de entradas de la tabla por tipo de fila (`RowMenu`). Una entrada que no aplica sale desactivada, salvo "Fetch en la rama local…", que no sale (como hasta ahora). Cada entrada despacha su acción desde el foco de la pestaña (`PopupMenu::action_context`).
- **Despacho:** todas las acciones llegan al `Workspace`, que ejecuta las globales y pasa las demás a la pestaña activa. La pestaña vuelve a consultar la tabla antes de ejecutar, así que un atajo, un botón y un menú se comportan igual.
- **Motivo al pulsar el atajo:** una notificación de aviso del Kit con el mismo texto que el tooltip, una a la vez.
- **Botones:** Fetch, Pull, Push, Refresh y los de la barra de operación en curso lanzan su comando. Los de la barra toman su etiqueta, su estado y su tooltip de la tabla.
- **Fuera de la tabla, por ahora:** el desplegable de Fetch (un remoto concreto y casillas de opciones), el menú de columnas de la cabecera, Marcar resuelto y Abrir de cada fichero en conflicto, y los botones de los errores. Llevan un parámetro (remoto, columna o fichero) o son opciones, no comandos.
- **Grupos:** Global, Repositorio, Commit, Rama, Rama remota, Tag, Stash, Cambios sin confirmar y Operación en curso. La paleta solo lista Global, Repositorio, Commit y Operación en curso. Cambiar de pestaña aún no es un comando: lo añade el corte 2 con la paleta.

**Decidido en el corte 2 ([#100](https://github.com/fcohermoso/ramal/issues/100)):**
- **Dónde vive:** `ramal-ui/src/palette.rs`. La parte sin ventana (`sections`, `filter`, `matches`, `remember`, `recent`, `ref_choices`) se prueba en `tests/palette.rs`; `PaletteView` solo la pinta. Recorre `TABLE`, así que un comando nuevo de los grupos de la paleta sale sin tocarla.
- **Qué lista:** un comando sale si su grupo está en la paleta, no es la propia paleta y no es `NoAplica`. Sin repo, solo el grupo Global, aunque las preferencias de Ver (estilo del grafo, shortcodes, Markdown) apliquen. Orden: Recientes, Global, Repositorio, Commit seleccionado y Operación en curso; dentro de cada grupo, el de la tabla.
- **Recientes:** solo cuentan los comandos lanzados desde la paleta (también "Ir a rama o tag…"), no los de menús ni atajos. Se guardan en `state.json` (`recent_commands`) por el nombre de su acción (`ramal::Fetch`); un nombre que ya no existe se descarta. Un reciente sale solo en Recientes, no repetido en su grupo, y no sale si ahora no aplica.
- **Filas:** todas son filas a medida (`CommandItem::child`) con la etiqueta y, a la derecha, el atajo (`Kbd::binding_for_action`) o, si está bloqueado, el motivo. Las bloqueadas son `disabled`: el Kit no deja elegirlas ni con el ratón ni con Enter, así que no hace falta mostrar el motivo al confirmarlas.
- **No se despacha la acción desde el diálogo:** el diálogo del Kit cuelga de `Root`, fuera del árbol del `Workspace`, así que una acción despachada desde él no llegaría a sus manejadores (y `Quit` caería en el manejador global, sin preguntar). Las filas no llevan `action`; al confirmar, la paleta cierra el diálogo (devuelve el foco) y llama a `Workspace::command`, que vuelve a consultar la tabla como un atajo.
- **Filtro propio** (`filterable(false)`): cada palabra de la consulta tiene que estar en la etiqueta en español, en la de inglés o en una palabra clave, sin distinguir mayúsculas ni tildes ("pestana" encuentra "Cerrar pestaña"). Así se puede escribir en cualquiera de los dos idiomas sea cual sea el de la ventana. Esc con texto lo borra; con el campo vacío cierra (comportamiento del Kit).
- **Comandos nuevos:** `OpenCommandPalette` (Global, Ctrl+Shift+P, primera entrada de Ver; nunca se lista a sí mismo), `NextTab` y `PreviousTab` (Global, Ctrl+Tab y Ctrl+Shift+Tab, dan la vuelta; aplican con otra pestaña abierta y nunca esperan; `Facts::other_tabs`), y `GoToRef` (Repositorio, con repo, nunca espera). Los ejecuta el `Workspace` (`Command::app_wide`).
- **Abrir el detalle selecciona:** abrir el detalle de un commit, un stash o los cambios sin confirmar pone esa fila como objetivo de los comandos, como abrir su menú. Así el grupo "Commit seleccionado «asunto»" sale tras un simple clic. Con un stash o los cambios sin confirmar ese grupo no sale (sus acciones son de grupos que la paleta no lista).
- **"Ir a rama o tag…":** el segundo paso lista las ramas (la actual primero), las remotas y los tags que la pestaña muestra, en el orden de git y sin `origin/HEAD`, filtrables por nombre. Elegir una abre el detalle de su commit y lo centra (hasta que el corte 3 traiga una fila seleccionada sin detalle). Si su commit aún no está cargado, se carga el resto del historial (`load_all`) hasta encontrarlo; si no está en lo que carga la pestaña, un aviso dice "<ref> no está en el filtro actual".
- **Una sola vez:** Ctrl+Shift+P no abre la paleta si ya hay un diálogo del Kit abierto. Los datos de la paleta (disponibilidad, recientes, asunto) son una foto del momento de abrirla; el `Workspace` vuelve a comprobar el comando al lanzarlo.

### Buscador e ir a HEAD

Según [Buscador e ir a HEAD](https://github.com/fcohermoso/ramal/issues/88).

- **Barra:** se monta con un `Input` del Kit (no hay componente de buscar en una vista).
- **Dónde busca:** en las columnas del historial cargado (asunto en memoria, autores internados), más las etiquetas de refs y el texto de fecha formateado.
- **Hash:** compara por prefijo de 4 o más caracteres.
- **Regex:** crate `regex`.
- **Cuerpo:** queda fuera, porque solo se carga al abrir el detalle.
- **"Buscar en todo el historial":** usa `load_all` (unos 1,6 s en CPython con commit-graph).
- **Ir a HEAD:** usa `head_row()` y, si no está, carga por bloques hasta encontrarlo.
- **macOS:** Cmd+H es del sistema; allí será Cmd+Shift+H, cuando se retome.
- **Decidido en el corte 3 ([#101](https://github.com/fcohermoso/ramal/issues/101)):**
  - **Dónde vive:** la parte sin ventana en `ramal_core::search` (`Query`, `Pattern`, `scan`, `step`, `first_from`, `position`), probada con tablas y `TestRepo` en `ramal-core/tests/search.rs`; la barra en `ramal-ui/src/repo_view/find.rs`, probada en ventana en `ramal-ui/tests/find.rs`.
  - **Cómo casa:** siempre con `regex`. Sin .*, el texto se escapa (`regex::escape`); sin Aa, sin distinguir mayúsculas con el plegado de Unicode ("AÑADE" encuentra "Añade"). Campos: el asunto guardado (el original, sin shortcodes ni Markdown, como dijo el corte 7), el nombre y el correo del autor (con `.mailmap`), los nombres de ramas, remotas y tags (sin `origin/HEAD`), el nombre `stash@{n}` y la fecha con el formato y el tipo de fecha de Preferencias (la relativa, con la hora del momento de buscar). La fecha solo se formatea si nada más casa.
  - **Hash:** solo sin .*, si la consulta (sin espacios alrededor) tiene de 4 a 40 caracteres hexadecimales, por prefijo y sin distinguir mayúsculas. Con .* el hash no se busca: una regex corta casaría con casi todos.
  - **Resaltado:** el asunto se marca sobre el texto que se ve (con emoji y sin marcas de Markdown), así que una coincidencia que solo existe en el original marca la fila pero no su texto. También se marcan la fecha, el autor y el hash corto; las etiquetas de refs no (la fila sí). Fondo `warning` al 12 % en las filas que coinciden y al 30 % en la actual; el texto encontrado, al 45 %.
  - **Cuándo busca:** 150 ms después de la última tecla, en segundo plano. Con cada página que llega solo se recorren las filas nuevas; una historia nueva (refresco, otro filtro) se recorre desde arriba. Al cambiar la consulta salta a la primera coincidencia desde la fila seleccionada (o desde arriba).
  - **Enter y la vuelta:** Enter y Shift+Enter en el campo, y ↑ ↓ de la barra. Pasada la última (o antes de la primera), con todo cargado vuelve a la primera (o a la última) con "Vuelta al principio" ("Vuelta al final"). Sin todo cargado no da la vuelta: dice "No hay más coincidencias en lo cargado" y ofrece "Buscar en todo el historial"; sin ninguna coincidencia en lo cargado, lo ofrece al momento. El botón llama a `load_all` y salta a la siguiente coincidencia en cuanto llega.
  - **Contador:** "n de m" sobre lo cargado, "0 de m" antes del primer salto; "Sin coincidencias" o, con una regex inválida, "Expresión regular no válida" en rojo, como el borde del campo.
  - **Fila seleccionada sin detalle** (lo que el corte 2 dejaba pendiente): la pestaña puede tener una fila seleccionada sin detalle abierto. La eligen el buscador sin "Abrir detalle", Ir a HEAD sin detalle abierto e "Ir a rama o tag…" de la paleta, que ahora se comporta como Ir a HEAD (abre el detalle solo si había uno abierto). Se resalta como la seleccionada, es el objetivo de los comandos (sale "Commit seleccionado «asunto»" en la paleta), un clic abre su detalle como siempre, Esc la quita y un refresco la conserva por su hash. Seleccionar así cierra un detalle en línea abierto. Con el detalle abajo, seleccionar siempre lo enseña, porque el panel sigue a la selección. El teclado del detalle (corte 5) sigue pidiendo un detalle abierto.
  - **Atenuar:** la coincidencia actual se ve siempre normal, como la fila seleccionada (lo que el corte 5 dejó pendiente).
  - **Comandos:** `Find` ("Buscar…") y `GoToHead` ("Ir a HEAD"), grupo Repositorio, aplican con un repo abierto y nunca esperan; los ejecuta la pestaña. Atajos Ctrl+F y Ctrl+H (Cmd+F y Cmd+Shift+H en macOS), y en Ver, tras la paleta. Dentro de un campo de texto del Kit, Ctrl+F y Ctrl+H son sus acciones `Search` y `Replace`; la pestaña las recoge y lanza Buscar e Ir a HEAD.
  - **Esc:** con el foco en la barra, la cierra (las marcas se van, la selección se queda); con el foco en el grafo, cierra el detalle o, si no hay, quita la fila seleccionada.
  - **Ir a HEAD:** da el foco al grafo (para Esc y las flechas), salvo si se pulsa desde el campo del buscador. Si HEAD no está cargado, pide páginas (`load_more`) hasta encontrarlo; si se carga todo sin él, avisa "HEAD no está en el filtro actual".
  - **Persistencia:** Aa, .* y "Abrir detalle" en `state.json` (`find`), globales, desmarcadas al empezar; un cambio pasa a las demás pestañas. El texto buscado no se recuerda.

### Qué se carga

Según [Qué commits se cargan](https://github.com/fcohermoso/ramal/issues/90) y [Orden, first parent y ocultar refs](https://github.com/fcohermoso/ramal/issues/84).

- **`LogScope`:**
  - `All { tags, remotes, stash_bases }`, como hoy, más los campos de ocultar;
  - o `Refs(Vec<String>)`, con nombres completos que Ramal resuelve contra el `RefIndex` a partir de ramas y patrones, y que se pasan por `--stdin` (sin límite de línea de órdenes ni reglas de `--exclude`).
- **`BranchFilter`:** pasa a ser una lista con Rama actual, ramas y patrones.
- **Patrones:** glob propio de `*`, `**` y `?` sobre el nombre corto (sin crate externo si cabe en unas decenas de líneas).
- **Ocultar** = quitar puntas y hacer una carga nueva (otra generación) anclada por hash. `origin/HEAD` se filtra en el `RefIndex` sin recargar.
- **`LogOrder { Date, AuthorDate, Topo }`** en `ramal-git`, aplicado en `log_command`. El texto de la orden en los errores refleja el orden real.
- **Esqueleto de carga:**
  - sin commit-graph, con cualquier orden;
  - siempre con `AuthorDate`.

  El aviso de escribir el commit-graph solo sale cuando falta.
- **First parent:** `--first-parent` en el `git log`, y `ramal-core` pasa al layout y a las ranuras de padre solo `parents[..1]`. El detalle pide sus padres aparte.
- **Stashes:**
  - con filtro, un `git for-each-ref --contains <base> --count=1 <refs del filtro>` por stash, en paralelo;
  - en `AuthorDate`, se comparan con `author_time`;
  - en `Topo`, se colocan solo por la regla forzada (justo antes de su base).
- **Persistencia:** en `RepoState`, junto a `hide_remotes`, que se integra. Se guardan el filtro, los patrones, ocultar tags y stashes, el orden y first parent. Nada en `settings.toml`.
- **`only_current_branch`** (preferencia del MVP) sigue valiendo para un repo sin estado guardado: empieza con "Rama actual".
- **Decidido en el corte 4 (#102):**
  - `origin/HEAD` pasa a ser `RefKind::RemoteHead` y se oculta al pintar las etiquetas, no en el `RefIndex`: así no vuelve con las instantáneas siguientes de la misma carga y no hace falta recargar. Su menú solo ofrece Copy Name.
  - El filtro se aplica al cerrar el combobox, no con cada casilla. La fila "Añadir patrón" solo sale si el texto lleva `*` o `?`; mientras se escribe un patrón, la lista enseña las ramas que casan.
  - Un patrón casa con ramas locales y remotas, no con tags. Rama actual con HEAD desenganchado carga desde `HEAD`.
  - Si el filtro no deja ninguna punta (ramas borradas, patrones que no casan), carga todo y el filtro vuelve a "Todas"; los patrones guardados siguen en la lista. Una rama remota elegida desaparece del filtro al ocultar las remotas.
  - Esqueleto: solo en la primera carga de la pestaña. Al cambiar el filtro, el orden o first parent, la historia anterior se queda en pantalla hasta que llega la nueva, anclada en el commit abierto (o en HEAD, o arriba). Con Author Date el aviso del commit-graph no cambia: sale solo cuando falta.
  - First parent guarda por fila el número real de padres (`History::parent_count`), para que Cherry Pick y Revert de un merge sigan pidiendo el padre; el detalle los enseña todos.
  - Stashes en `Topo`: van solo justo encima de su base; en los otros órdenes siguen la regla de antes con la fecha del orden (de autor en `AuthorDate`).
  - Persistencia en `RepoState`: `filter` es `None` hasta que el usuario elige uno (y entonces manda `only_current_branch`); el orden se guarda por nombre (`date`, `author_date`, `topo`) y uno desconocido vuelve a `date`.
  - Las marcas del menú Ver salen de la pestaña activa y el menú solo se rehace cuando cambian.
  - Las opciones de Ver son comandos de la tabla del corte 1, en el grupo Repositorio: mostrar u ocultar tags, stashes y `origin/HEAD`, first parent y el orden, que es un comando por valor (Ordenar por fecha de commit, por fecha de autor, topológicamente) porque la tabla no lleva parámetros; en el submenú Orden siguen con su nombre corto. Aplican con un repo abierto y nunca esperan: cambian lo que carga la pestaña, no el repo. La etiqueta `origin/HEAD` tiene su menú de fila (`RowMenu::RemoteHead`), con solo Copiar nombre.
  - El generador de historias saca las fechas de autor de una secuencia aparte, así cada semilla conserva su forma. Los stashes con `Topo` y con filtro se prueban con `TestRepo` y una instantánea ASCII; el proptest del layout ya cubre stashes en cualquier posición por encima de su base.

### Presentación

Según [Presentación del grafo y del detalle](https://github.com/fcohermoso/ramal/issues/91).

- **Ajustes nuevos en `Settings` (globales):**
  - atenuar merges;
  - atenuar no ancestros;
  - combinar etiquetas;
  - posición del detalle;
  - ficheros en árbol o en lista;
  - estado de firma;
  - shortcodes;
  - Markdown.

  Los cambian el menú Ver y Preferencias.
- **No ancestros de HEAD:** un conjunto de bits sobre las filas cargadas, calculado recorriendo padres desde la fila de HEAD. Se recalcula al cargar más o al cambiar HEAD.
- **Tooltip de vértice:** `TooltipOverlay::request_show` con los límites del vértice, o un `div` invisible con id sobre cada vértice visible (las dos vías son API pública del Kit).
- **Etiqueta combinada:** la decide `labels.rs` cuando la rama local tiene upstream en el mismo commit.
- **Detalle abajo:** un panel redimensionable que reutiliza `DetailHeight`. La comparación usa el mismo panel.
- **Árbol compactado:** `file_tree.rs` fusiona las cadenas de carpetas de un solo hijo. La lista ordena por ruta.
- **Navegación por padres e hijos:** los hijos salen del modelo de columnas (índice inverso de padres sobre lo cargado). Ir a un padre no cargado carga hasta encontrarlo.
- **Decidido en el corte 5 ([#103](https://github.com/fcohermoso/ramal/issues/103)):**
  - **Ajustes:** una tabla `[presentation]` en `settings.toml` con `dim_merges` y `dim_not_head` (`false`), `combine_labels` (`true`), `detail` (`inline` o `bottom`) y `files` (`tree` o `list`). Estado de firma, shortcodes y Markdown siguen en `[messages]` (corte 7).
  - **En la tabla de comandos:** las cinco opciones son preferencias de la app (`Command::app_wide`, grupo Repositorio, como las del corte 7): Atenuar merges, Atenuar lo que no es de HEAD, Combinar ramas locales y remotas, y un comando por valor para el detalle (Mostrar el detalle en línea / abajo) y para los ficheros (Ver los ficheros en árbol / en lista). En Ver, el detalle es el submenú Detalle con En línea y Abajo. El conmutador de la cabecera de ficheros despacha esos comandos, así que cambia todas las pestañas y se guarda.
  - **Teclado del detalle:** seis comandos del grupo Commit (fila anterior y siguiente, ir al hijo, al padre, a otro hijo y al segundo padre), con atajo solo en el contexto de la pestaña (`RepoGraph`). Aplican con una fila seleccionada y sin vista de diff ni diálogo abiertos, y nunca esperan. Con el foco en un divisor del detalle, ↑/↓ lo redimensionan, como antes.
  - **Hijos:** Ctrl+↑ va al hijo más cercano que tiene el commit como primer padre o, si no hay, al más cercano; Ctrl+Shift+↑, al hijo más cercano que no es ese. Desde HEAD, Ctrl+↑ va a la fila de cambios sin confirmar, y desde ella Ctrl+↓ va a HEAD. Ctrl+Shift+↓ no hace nada en un stash ni en first parent (el segundo padre no está en el grafo). Un padre no cargado se busca por el hash del detalle, así que con el detalle aún cargando no se mueve.
  - **Buscar hasta encontrar:** pide otra página en cada instantánea hasta que aparece el commit; si la historia se carga entera sin él (fuera del filtro), se deja sin aviso.
  - **Atenuar:** el asunto, la fecha, el autor, el hash y el vértice al 50 %; las etiquetas de refs y las líneas, no. Con HEAD sin cargar no se atenúa nada por "no ser de HEAD". Los no ancestros salen de recorrer los padres cargados desde HEAD (en first parent, solo los primeros), en `ramal_core::lineage`; se recalcula cuando cambian la generación, el número de filas o la fila de HEAD. La coincidencia del buscador (corte 3) aún no existe: cuando llegue, `RepoView::dimmed` debe exceptuarla como a la fila seleccionada.
  - **Tooltip de vértice:** un `div` con id sobre el vértice de cada fila, con el `tooltip` de gpui (500 ms por defecto). La fecha es la absoluta del tipo elegido en Preferencias (autor o commit). En un stash, la base es "hash asunto" si está cargada y "sin cargar" si no.
  - **Etiqueta combinada:** la decide `labels::combine` con los upstreams de `SyncState`; no se combina con un upstream local (`remote = .`). Si la rama remota tiene otro nombre, se ve entera: "fix ⇅ fork/fix-1". El submenú lleva por título el nombre de la remota; sus entradas seleccionan la remota y luego despachan su acción, como cualquier menú (ADR 0005).
  - **Detalle abajo:** el mismo `render_detail` en un panel bajo el grafo, con un divisor arriba (arrastrar hacia arriba lo agranda) y la misma altura recordada que el detalle en línea (`DetailHeight`). La fila seleccionada se resalta (`list_active`) en los dos modos. Un clic en la fila seleccionada no la quita (en línea sí cierra el detalle, como antes); el ✕ y Esc la quitan.
  - **Ficheros:** el árbol compacta una carpeta mientras solo tenga una carpeta dentro y ningún fichero; se pliega por la ruta de la última. La lista ordena por la ruta sin distinguir mayúsculas. Los ficheros sin seguimiento de un stash van aparte también en la lista. La comparación (corte 6) usará el mismo conmutador.
  - **Padres enlazados:** el hash de 10 caracteres, como antes; el tooltip da el asunto si el padre está cargado y, si no, el hash completo y "sin cargar".

### Comparación y menú de fichero

Según [Comparación y menú de fichero](https://github.com/fcohermoso/ramal/issues/92).

- **Comparación:**
  - `DiffSource::Compare { from, to }`: `git diff <from> <to>` y `diff-tree` para la lista de ficheros;
  - con cambios sin confirmar, `git diff <commit>` más los sin seguimiento de `status`;
  - el lado antiguo se decide por la fila (más abajo en el grafo).
- **Menú de fichero:**
  - Diff con el de trabajo: `git diff <rev> -- <ruta>`;
  - Reset: `git restore --source=<rev> --staged --worktree -- <ruta>`;
  - Abrir y Mostrar en la carpeta: abrir con la aplicación del sistema y `explorer /select,` en Windows.
- **Vista en una revisión:** `git cat-file blob <rev>:<ruta>`, en el editor del Kit en solo lectura. Binario si hay un NUL en los primeros 8 KB. Límite de 5 MB.
- **Decidido en el corte 6 ([#104](https://github.com/fcohermoso/ramal/issues/104)):**
  - **Órdenes:** dos commits se comparan con `diff-tree -r -z --find-renames --diff-filter=AMDR <from> <to>` (lista y `--numstat`) y `diff <from> <to>` (parche), sin merge-base. Contra los cambios sin confirmar: `diff <commit>` y `diff --numstat <commit>`, más `ls-files --others --exclude-standard` para el grupo "Sin seguimiento", que solo existe en ese caso. La lógica está en `ramal_core::compare` (`ends`, `FileAt`) y en `DetailReader::compare`, `PatchReader::compare`, `working_file` y `file_at`.
  - **Sentido:** el lado antiguo es la fila más abajo. Los cambios sin confirmar son siempre el lado nuevo, así que con ellos ⇄ sale desactivado con su motivo en el tooltip. Los hashes de la cabecera y de los títulos llevan 8 caracteres, como el grafo y la vista de diff, no 7.
  - **Dónde se ve:** la comparación sustituye al detalle de la primera fila, en línea bajo ella o en el panel de abajo. El estado de carpetas plegadas es el del detalle, con prefijos propios para no mezclarse. La segunda fila se resalta como la seleccionada. Un clic normal en otra fila, cerrar el detalle o un refresco que pierde una de las dos filas acaban la comparación. Con los cambios sin confirmar, se vuelve a leer en cada recuento.
  - **"Comparar con el seleccionado":** la fila de su menú contra la fila seleccionada (la del detalle o la elegida sin detalle). Si no hay otra, sale desactivada. "Comparar con los cambios sin confirmar" solo aplica si se ve esa fila. Las dos están en el grupo Commit (también en la paleta) y en los menús de commit y de stash.
  - **Menú de fichero:** un grupo nuevo de comandos, Fichero, que no sale en la paleta. El fichero del menú se guarda en la pestaña (`file_target`), como la selección (ADR 0005). `Facts` gana `other_selected`, `uncommitted_row` y `file` (revisión, si existe en ella y si existe en el trabajo). Lo que falta al fichero se dice antes que la operación en curso. Reset espera a la operación; las demás entradas solo leen.
  - **"Esta revisión":** en un stash, sus ficheros sin seguimiento usan su tercer padre. En una comparación hacia los cambios sin confirmar, y en sus sin seguimiento, no hay revisión, así que solo salen Abrir, Mostrar en la carpeta y copiar rutas. Ver y Reset de un fichero borrado en esa revisión salen atenuados con "El fichero no existe en esta revisión". Diff con el de trabajo sí se ofrece.
  - **Diff con el de trabajo:** `DiffSource::Working`, `diff <rev> -- <ruta>`, con el difftool como `difftool <rev> -- <ruta>`.
  - **Abrir y Mostrar en la carpeta:** con `open_with_system` y `reveal_path` de gpui, que en Windows abre el Explorador con el fichero seleccionado, en vez de lanzar `explorer /select,` a mano.
  - **Vista del fichero:** `cat-file -s <rev>:<ruta>` primero. Por encima de 5 MiB no se lee; si no, `cat-file blob`, y es binario si hay un NUL en los primeros 8000 bytes (como git). El editor del Kit en solo lectura elige el resaltado por la extensión. Se apila sobre la vista de diff si se abrió desde ella, y Esc vuelve a esa vista.

### Mensajes

Según [Mensajes: firmas, mailmap, gitmoji, Markdown y URLs](https://github.com/fcohermoso/ramal/issues/93) y [Firmas, mailmap y gitmoji](https://github.com/fcohermoso/ramal/issues/85).

- **Firma:**
  - **Orden:** `git show -s --no-show-signature --format=%G?%x00%GS%x00%GK%x00%GF%x00%GT <hash>`, en un proceso aparte, en paralelo con `show` y `diff-tree`, leyendo stderr.
  - **Reglas para `%G?`:**
    - `N` con error → "Firmado, sin verificar";
    - `B` con `cannot spawn` → lo mismo;
    - firmado o no, se sabe por la cabecera `gpgsig` (`cat-file commit`), sin lanzar gpg.
  - **Log:** nunca se pide en el log (12 s la primera página de CPython).
- **Mailmap:** `%aN/%aE` en `LOG_FORMAT` y `%aN/%aE/%cN/%cE` en `SUMMARY_FORMAT`. No hay ajuste ni se toca `log.mailmap`.
- **gitmoji:**
  - **Fichero:** `gitmojis.json` de `carloscuesta/gitmoji`, fijado a un commit, en el repo, cargado con `include_str!` y `serde_json` en un `HashMap` de shortcode a emoji.
  - **Licencia:** MIT, en `LICENSE-gitmoji` junto al fichero y en el aviso de terceros del instalador.
  - **Regex:** admite `-` (`:t-rex:`).
  - **Fuera:** gemoji.
- **Markdown en línea y URLs:** un tokenizador propio de las cuatro marcas y de `http(s)://`. No se usa `TextView::markdown`, que interpretaría bloques y juntaría líneas.
- **Decidido en el corte 7 (#105):**
  - **`%GT` y git 2.39:** pedir `%GT` de una firma que git no pudo comprobar (mala, clave caducada o ausente, sin gpg, SSH sin `allowedSignersFile`) da `BUG: gpg-interface.c:915: invalid trust level requested -1`, exit 3 y nada en stdout. Si la orden falla con ese error, se repite sin `%GT` (el tooltip pone "—" en la confianza). `E` (falta la clave) llega sin nada en stderr.
  - **Orden de la firma:** primero `cat-file commit` (¿hay `gpgsig` o `gpgsig-sha256`?); solo si está firmado, `show -s --no-show-signature --format=%G?…`. Se pide aparte del detalle, en otra tarea, y no se cachea (una clave importada cuenta la próxima vez). Los stashes no la piden.
  - **Textos:** todos los estados llevan el firmante ("✔ Verificada: <firmante>"); los motivos de "Firmado, sin verificar" son "falta la clave", "falta gpg.ssh.allowedSignersFile", "no se puede lanzar <programa>" o, si git dice otra cosa, su primera línea de error. La fila va tras Committer y su tooltip da huella, clave y confianza.
  - **Ajustes:** una tabla `[messages]` en `settings.toml` con `signature`, `shortcodes` y `markdown`, los tres a `true`. Preferencias tiene las tres casillas; el menú Ver, las de shortcodes y Markdown, marcables (acciones `ToggleShortcodes` y `ToggleMarkdown`), que cambian todas las pestañas y se guardan.
  - **Shortcodes:** los 75 de `gitmojis.json` de `carloscuesta/gitmoji` en el commit `5b1f5f5c1042437127cacd1f6777aa2c10306972`, en `crates/ramal-core/assets/` con su `LICENSE-gitmoji`. Caracteres de un shortcode: `[A-Za-z0-9_+-]`. No se convierten dentro de código ni de una URL. El instalador aún no tiene aviso de terceros: cuando lo tenga, debe citar este fichero.
  - **Tokenizador:** las marcas siguen las reglas de CommonMark de apertura y cierre (delimitadores *flanking*, `_` nunca dentro de una palabra, una racha de delimitadores abre entera o no abre), no cruzan saltos de línea y no se leen dentro de código ni de una URL. El código conserva las marcas que lo rodean. Una URL termina en un espacio, `<`, `>`, `"` o una comilla invertida; pierde la puntuación final (`.,:;!?'*_~`) y un paréntesis, corchete o llave de cierre que no abrió.
  - **Cómo se pinta el detalle:** con `TextView` del Kit, pero sin pasarle el mensaje: Ramal escribe Markdown a partir de los *spans* del tokenizador, con toda la puntuación escapada, la sangría con espacios duros y un salto duro (`\`) por línea. Así no aparecen títulos, listas, bloques, HTML ni autoenlaces, no se junta ninguna línea, y a cambio hay selección, enlaces clicables y letra de código. Un test relee ese Markdown con el parser del Kit (`markdown` 1.0, GFM) y comprueba que da exactamente los *spans*. "Abrir enlace" y "Copiar enlace" salen del clic derecho sobre el enlace (`TextViewState::source_offset_for_point`).
  - **Grafo:** el asunto se pinta con `StyledText` y resaltados (negrita, cursiva, tachado; el código, con fondo, sin cambiar de letra). Las URLs, como texto.
  - **Tooltip:** la fila aún no tiene tooltip de asunto ni de autor (el de vértice es del corte 5); `ramal_core::message::shown_text` da el texto convertido para él, y el autor del log ya sale con mailmap.
  - **Buscador:** el log ya trae `%aN/%aE`, así que el buscador (corte 3) busca el autor canónico. El asunto guardado en el historial es el original, sin convertir.
  - **En la tabla de comandos (corte 1):** `ToggleShortcodes` y `ToggleMarkdown` son filas de la tabla en el grupo Repositorio, como las opciones de Ver del corte 4, pero son preferencias de la app, igual que el estilo del grafo: aplican sin repo, nunca esperan y las ejecuta el `Workspace` (`Command::app_wide`), no la pestaña. El menú Ver guarda en un solo global sus marcas: las de la pestaña activa (corte 4) y las de los mensajes, que vienen de los ajustes; `menus::tick` y `menus::set_view_checks` cambian cada una su mitad y el menú solo se rehace si algo cambió.

### Operación en curso

Según [Rebase, Drop y la barra con rebase](https://github.com/fcohermoso/ramal/issues/86), [Squash, No Commit y Record Origin](https://github.com/fcohermoso/ramal/issues/87) y [Squash y No Commit en git](https://github.com/fcohermoso/ramal/issues/82).

- **Detección nueva en `Repo::operation()`:**

  | Marca | Operación | Datos que muestra |
  |---|---|---|
  | `rebase-merge/` | rebase | `head-name`, `onto`, `msgnum`/`end`, `stopped-sha` y la última línea de `done` |
  | `rebase-apply/` + `rebasing` | rebase antiguo | `next`/`last` |
  | `rebase-apply/` + `applying` | `git am` | — |
  | `SQUASH_MSG` sin `MERGE_HEAD`, con índice distinto de HEAD o conflictos | squash | — |
  | `MERGE_MSG` sin otra marca, con índice distinto de HEAD | cherry-pick sin commit | — |

  El vigilante de refresco gana esos ficheros.
- **Órdenes:**
  - todas llevan `GIT_EDITOR=:` (hoy `true` y solo en Continue) y `-c core.commentChar=auto`;
  - squash y cherry-pick sin commit: Continuar = `commit --no-edit` y Abortar = `reset --merge`;
  - secuencia `-n` externa (`sequencer/opts` con `no-commit`): solo Abortar.
- **"Continuar con otro mensaje…":**
  - en un rebase con cambios en el índice, `GIT_EDITOR='<ramal.exe>' --rebase-todo --message '<fichero>'` con `-c commit.cleanup=whitespace`;
  - en un rebase sin cambios en el índice, `git commit --amend --only -F <fichero>` y después `--continue`;
  - en merge, squash, cherry-pick y revert, `GIT_EDITOR` al mismo modo.
  - Nunca `git commit -F` en una parada por conflicto (cambiaría el autor).
- **Decidido en el corte 8 ([#106](https://github.com/fcohermoso/ramal/issues/106)):**
  - **`core.commentChar=auto`, solo en rebase y `git am`.** En merge, cherry-pick, revert y squash el mensaje sale de `MERGE_MSG`, que trae `# Conflicts:` escrito con `#`; con `auto`, git elige otro carácter y esas líneas acaban en el commit (medido con git 2.39.1 en `merge --continue`, `cherry-pick --continue` y `commit --no-edit`). En el rebase el mensaje es el del commit (`rebase-merge/message`, sin `# Conflicts`), y ahí `auto` conserva las líneas que empiezan por `#`. `GIT_EDITOR=:` va en todas: Continuar, Saltar, Abortar y la enmienda.
  - **Squash y cherry-pick sin commit:** Continuar = `commit --no-edit --cleanup=strip`. Sin `--cleanup=strip`, `--no-edit` solo limpia espacios y deja `# Conflicts:` en el mensaje (medido).
  - **"Continuar con otro mensaje…" fuera del rebase:** `git commit --cleanup=whitespace` con `GIT_EDITOR` en el modo `--message`, no `--continue`: sin terminal, `cherry-pick --continue` y `revert --continue` pasan `--no-edit` a `commit` y no llaman al editor. `commit` toma el autor de `CHERRY_PICK_HEAD`, como `--continue`. En una secuencia de picks o reverts, después va `--continue` para el resto.
  - **Dónde no se ofrece:** en el backend antiguo (`rebase-apply`) ni en `git am`, que confirman con el mensaje del parche sin pedir ninguno; en un rebase sin nada en el índice que no está parado por `edit` (no hay commit que hacer); y en una secuencia de picks ya confirmada a mano o en una secuencia `-n` externa.
  - **El mensaje:** Ramal lo escribe en `<git dir>/RAMAL_EDITMSG` (el vigilante no lo mira). El modo `ramal --rebase-todo --message <fichero> <destino>` lo copia una sola vez y lo borra; si git vuelve a llamar al editor en la misma orden (un `reword` o un squash más adelante en un rebase empezado fuera), deja el mensaje de git y solo le quita las líneas de ayuda (las que empiezan por el carácter de la línea "Please enter the commit message", que git escribe en inglés porque Ramal lanza git con `LC_ALL=C`). Sin esto, con `commit.cleanup=whitespace` la ayuda acabaría dentro del mensaje.
  - **`ramal --rebase-todo <plan> <destino>`** (el del corte 10) ya existe: copia el plan sobre la lista de git.
  - **El mensaje que propone git**, en el diálogo: `rebase-merge/message` (o el de `REBASE_HEAD` si falta) en una parada por conflicto; el de HEAD en una parada por `edit`; `SQUASH_MSG` y `MERGE_MSG` en un squash; `MERGE_MSG` en los demás. Sin las líneas de comentario (`core.commentChar`, o `#` si vale `auto` o no está).
  - **El diálogo** usa el `Textarea` del Kit, de 10 filas: Intro es un salto de línea y Ctrl+Intro continúa. Continuar se desactiva con el mensaje vacío.
  - **Títulos:**
    - la rama sale de `head-name` ("Rebase sobre X" con HEAD separado);
    - lo que va debajo, del reflog de HEAD: la última línea que empieza por "rebase", dice ": checkout <nombre>" y deja HEAD en `onto` ("rebase (start): checkout origin/main" en git reciente con los dos backends; "rebase: checkout origin/main" con el backend antiguo en git 2.31). Si no hay ninguna, el hash corto de `onto`;
    - "Parado para editar «asunto»" cuando la última línea de `done` es `edit` y existe `rebase-merge/amend` (un `edit` que choca para antes, sin `amend`, y sale como rebase normal). El asunto sale de HEAD, que en esa parada es el commit a editar, y no de `done`: el git reciente escribe ahí `edit <hash> # <asunto>` y el antiguo `edit <hash> <asunto>`;
    - el squash usa la primera línea de `SQUASH_MSG` salvo la de git ("Squashed commit of the following:"), que da "Squash sin confirmar". El corte 9 escribirá ahí "Squash de topic en main", y la barra lo enseñará tal cual;
    - el paso va tras el título con " · " en todas las operaciones.
  - **Índice distinto de HEAD:** `git diff --cached --quiet --ignore-submodules` (sale con 1 también con conflictos). Se mira solo si hay `SQUASH_MSG` o `MERGE_MSG` sueltos, o un rebase.
  - **Secuencia `-n` externa:** sigue siendo `CherryPick` (o `Revert`) con la marca `abort_only`, sin "n de m" (`commits_since` no vale sin commits). La barra enseña solo Abortar y, en vez de los conflictos, "Termínalo en la terminal".
  - **En la tabla de comandos (corte 1):** un comando más, `ContinueWithMessage`, en el grupo Operación. `Facts` gana `abort_only` y `reword` (qué ofrece la operación además de Abortar). Los conflictos bloquean Continuar y "Continuar con otro mensaje…". El cherry-pick sin commit bloquea con el texto del cherry-pick.

### Squash, No Commit y Record Origin

- **Merge y pull con Squash:** `merge --squash --ff <rama>`. Si sale limpio, `git commit -F <mensaje>` (autor = usuario, un padre). Con conflictos o No Commit, Ramal escribe su mensaje en `SQUASH_MSG`.
- **Merge con No Commit:** `merge --no-commit --no-ff`.
- **Cherry-pick:**
  - con No Commit, `cherry-pick -n` de un solo commit (Ramal nunca lanza secuencias `-n`);
  - con Record Origin, `-x`, también con `-m`.
- **`DialogChoices` nuevos:** `merge_squash`, `merge_no_commit`, `cherry_pick_no_commit`, `cherry_pick_record_origin` y `pull_squash`. Son globales y empiezan desmarcados.

### Rebase y Drop

Según [Rebase guiado por git](https://github.com/fcohermoso/ramal/issues/81), [#86](https://github.com/fcohermoso/ramal/issues/86), el [prototipo](https://github.com/fcohermoso/ramal/issues/94) y el [ADR 0006](../adr/0006-rebase-guiado-con-commit-tree.md).

- **Mensajes antes de lanzar:**
  - para cada reword y para la cabeza de cada grupo con squash, Ramal crea `git commit-tree <c>^{tree} -p <c>^ -F <mensaje>` con `GIT_AUTHOR_NAME/EMAIL/DATE` de `<c>`;
  - la lista que recibe git solo lleva `pick`, `fixup`, `edit` y `drop` explícitos;
  - git no pide ningún mensaje durante el rebase.
- **Lanzar:**
  - `git -c rebase.updateRefs=false -c rebase.missingCommitsCheck=ignore -c rebase.autoSquash=false -c core.commentChar=auto rebase -i --no-autosquash [--reset-author-date] <base>`;
  - con `GIT_SEQUENCE_EDITOR='<ramal.exe>' --rebase-todo '<plan>'`: ruta entre comillas simples, con cada `'` escrito como `'\''`;
  - con `GIT_EDITOR=:`.
  - El modo auxiliar `ramal --rebase-todo` copia el plan sobre el fichero que git pasa como último argumento.
- **Rebase normal:** `git rebase [--reset-author-date] <base>`, con el mismo entorno.
- **Comprobaciones previas:**
  - árbol limpio (sin `--autostash`);
  - HEAD en una rama;
  - la base no es antepasado de HEAD;
  - `git rev-list --merges <base>..HEAD` para desactivar el interactivo.
- **Drop:** rebase interactivo con todo `pick` salvo un `drop`, base `X^` o `--root`, sin Ignore Date. Condiciones de la historia 69, con `merge-base --is-ancestor` y `rev-list --merges X..HEAD`.
- **Estado:**
  - Ignore Date se guarda por repo en `RepoState`;
  - Launch Interactive se guarda en `DialogChoices`.
- **Editor de la lista:**
  - vista que sustituye el contenido de la pestaña, como la vista de diff;
  - el arrastre se monta con `on_drag`, `drag_over` y `on_drop` de gpui (el Kit no lo trae; unas 100–200 líneas);
  - el modelo de grupos y la validación viven en `ramal-core`, sin gpui, y se prueban aparte.
- **Versión de git:** basta la 2.31. `--reset-author-date` con `-i` necesita 2.29; `--update-refs` no se usa.
- **Decidido en el corte 10 ([#108](https://github.com/fcohermoso/ramal/issues/108)):**
  - **Menú con el grafo, diálogo con git.** La disponibilidad no puede lanzar git (la tabla decide sobre `Facts`, sin esperar), así que las entradas deciden con las filas cargadas (`lineage::reaches` y `lineage::drop_blocked`, en `ramal-core`): si HEAD alcanza el destino, si el commit es un merge, si hay merges entre él y HEAD (basta mirar las filas de encima: un merge del rango deja siempre uno encima) y si es la raíz y HEAD a la vez. El diálogo vuelve a comprobarlo todo con git en segundo plano (`Repo::rebase_check` y `Repo::drop_plan`, en `ramal-git/src/rewrite.rs`) y no deja lanzar hasta tener la respuesta. Cuando las filas no bastan (HEAD sin cargar, o first parent, que solo carga primeros padres), la entrada sale activa y el diálogo dice el motivo.
  - **Una sola acción para ramas locales y remotas:** `RebaseOnBranch` (grupo Rama), como "Copiar nombre de la rama". `RebaseOnCommit` y `DropCommit` son del grupo Commit, así que salen en la paleta. Las tres esperan a la operación en curso.
  - **Destino del rebase:** el nombre de la rama tal cual (`main`, `origin/main`) o el hash completo del commit, para que la barra del corte 8 diga "Rebase de topic sobre origin/main". En el diálogo, un commit se nombra "<hash corto> «asunto»".
  - **Rebase normal:** `git -c rebase.updateRefs=false -c core.commentChar=auto rebase [--reset-author-date] <destino>`, con `GIT_EDITOR=:`. Con merges en el rango se lanza igual (los aplana); el aviso nombra el más reciente (`log --merges -n1 <destino>..HEAD`).
  - **El diálogo no deja lanzar** con cambios sin confirmar, con HEAD desenganchado ni cuando el destino ya está en HEAD ("<rama> ya tiene <destino>: no hay nada que rebasar"), los dos últimos solo si el menú no lo pudo saber.
  - **Cambios sin confirmar** son los de ficheros con seguimiento (`status --porcelain --untracked-files=no`, o `Facts::tracked` en el menú): un fichero sin seguimiento no bloquea, como no bloquea a git.
  - **Drop tiene un sexto motivo:** HEAD desenganchado ("HEAD no está en ninguna rama"), porque no hay rama que reescribir. El orden es el de la historia 69, con este primero. "Se reescriben N commits" cuenta los commits posteriores (`X..HEAD`), así que un Drop de HEAD dice 0.
  - **La lista del Drop** es `drop <X>` seguido de `pick` de cada commit de `rev-list --reverse X..HEAD`, con hashes completos y sin asunto. Ramal la escribe en `<git dir>/RAMAL_TODO`, que no se borra (la siguiente la sobrescribe). La base es el primer padre de X o `--root`.
  - **Launch Interactive** sale desactivada, con la nota "Llegará con el editor de la lista del rebase", y enseña lo guardado en `DialogChoices::rebase_interactive` (desmarcada con merges en el rango). El corte 11 solo tiene que activarla.
  - **Ignore Date** se guarda en `RepoState::rebase_ignore_date` al lanzar un rebase (no al cancelar).
  - **Para los tests,** `ramal_ui::use_rebase_todo_program` cambia el programa que git lanza como `GIT_SEQUENCE_EDITOR` (el binario de los tests no es Ramal). El binario real se prueba en `crates/ramal/tests/rebase_todo.rs`, en una carpeta con espacio, tilde y apóstrofo.
- **Decidido en el corte 11 ([#109](https://github.com/fcohermoso/ramal/issues/109)):**
  - **El modelo** es `ramal_core::rebase_list`: `RebaseList` (filas con su acción, mensajes escritos y orden original), `Group` (una cabeza pick, reword o edit con los squash y fixup de debajo), `Role` de cada fila (cabeza, miembro, huérfano o drop), `Problem` (lo que dice el pie) y `Plan` (las copias con mensaje nuevo y las líneas de git). `RebaseList::prepare` hace las copias y devuelve la lista que se escribe en `RAMAL_TODO`, como el Drop.
  - **Los commits del rango** se leen con git (`Repo::rebase_commits`: `log --reverse --date=raw --no-show-signature <destino>..HEAD`), no de las filas cargadas, así que no dependen de lo cargado ni de first parent.
  - **`commit-tree`** (`Repo::recommit`): un `-p` por padre, `GIT_AUTHOR_NAME`, `GIT_AUTHOR_EMAIL` y `GIT_AUTHOR_DATE=@<fecha raw>` del commit, y el mensaje en `<git dir>/RAMAL_COMMITMSG`, que se borra después. `commit-tree` no limpia el mensaje: las líneas con `#` llegan tal cual. Ramal quita los espacios del final y deja un solo salto de línea.
  - **El plan:** se copia la cabeza de cada reword y de cada grupo con algún squash; un grupo con solo fixup no necesita copia. Una cabeza `edit` con squash da `edit <copia>` seguido de los `fixup`. Las líneas llevan el hash completo y no llevan asunto.
  - **Los mensajes:** el combinado editado se guarda por el hash de la cabeza, y el de un reword se guarda en la fila, así que vuelve si la acción cambia y luego regresa. "Editado" (y "Restablecer mensaje") sale cuando el mensaje es distinto del de partida.
  - **El panel**, como en el prototipo: un squash enseña el mensaje de su grupo, y un fixup enseña siempre que su mensaje se descarta, aunque el grupo tenga mensaje nuevo. Un squash o fixup sin commit anterior enseña el error y cómo arreglarlo.
  - **El pie:** "Sin cambios" (mismo orden y todo pick) es solo una nota y deja lanzar (con Ignore Date reescribe las fechas). "Quitar todos" avisa y deja lanzar: git deja la rama en la base (probado).
  - **Antes de lanzar,** Ramal vuelve a leer `<destino>..HEAD`. Si ya no son los commits del editor, no lanza y dice "La rama ha cambiado desde que se abrió el editor: vuelve a abrirlo". Con `rebase.missingCommitsCheck=ignore`, un commit nuevo que no esté en la lista se perdería sin aviso.
  - **Launch Interactive** se marca en el diálogo y se guarda en `DialogChoices::rebase_interactive` al aceptar: queda marcada al abrir el editor y desmarcada tras un rebase normal. Con merges en el rango sale desactivada y no cambia lo guardado. Ignore Date se guarda también al aceptar el diálogo, aunque después se cancele el editor.
  - **Teclado:** el editor tiene su propio contexto de teclas (`RebaseList`), con acciones para ↑/↓ y Alt+↑/↓, porque el grafo ya usa ↑/↓ en `GRAPH` y una tecla de un contexto más interno gana. Las letras, Intro, Esc y Ctrl+Intro van por `capture_key_down`. Desde el mensaje solo llegan Esc y Ctrl+Intro, y con el desplegable de una acción abierto, las teclas son del menú.
  - **La acción** es un botón del Kit con `dropdown_menu`, con los colores del prototipo.
  - **El arrastre:** la línea de inserción es el borde de arriba de la fila sobre la que está el puntero, y la fila cae encima de ella. Debajo de la última fila hay una zona para dejarla al final.
  - **No hay comandos nuevos en la tabla:** el editor no es un comando, y Lanzar y Cancelar son botones y teclas de la vista. Desaparece el texto `rebase.interactive_later`.
  - **Continuar un rebase da a git el mensaje exacto.** Al parar por conflicto, el git reciente (2.56, el del CI de Windows) añade `# Conflicts:` al mensaje que tiene preparado. En un `fixup`, todas las versiones ponen los comentarios de la cadena ("# This is a combination of 2 commits"). Con `core.commentChar=auto`, si el mensaje tiene alguna línea que empieza por `#`, esas líneas acababan dentro del commit (medido con git 2.39 y 2.56). Además, git 2.56 avisa de que `auto` desaparecerá en Git 3.0. Por eso:
    - `Repo::rebase_stop_message` dice qué mensaje debe llevar el commit cuando hay algo en el índice: el de `REBASE_HEAD` si la última línea de `done` es `pick` o `edit`, y el de HEAD en una cadena de solo `fixup` hasta su `pick`, `edit` o `reword`. Con `squash`, `fixup -C`/`-c`, `reword` o el backend antiguo da `None`. De `done` solo se lee la primera palabra de cada línea, que no cambia entre versiones, y nunca el fichero del mensaje de git.
    - Continuar en un rebase, desde la barra o el comando, usa ese mensaje como "Continuar con otro mensaje…" del corte 8: `ContinueEdited` con `ramal --rebase-todo --message` y `commit.cleanup=whitespace`. Git sigue haciendo el commit, así que el autor y la fecha (también con Ignore Date) los pone él. Sin ese mensaje, Continuar es `rebase --continue` como antes. El programa es el de `use_rebase_todo_program` si lo hay, como en el Drop.
    - "Continuar con otro mensaje…" propone ese mismo mensaje, con sus líneas `#`, en vez del fichero de git sin comentarios.
    - Tests en `ramal-core/tests/rebase_list.rs` (pick y fixup con conflicto, y sin nada que confirmar) y en `ramal-ui/tests/rebase_list.rs` (Continuar desde la barra). No dependen de la versión de git y se han pasado con git 2.39 y 2.56.

## Decisiones de tests

Las del MVP y el PRD 01, más:

- **Generador:** gana fechas de autor distintas de las de commit, para distinguir `--author-date-order`.
- **Layout:**
  - first parent no deja ↓ sin su ↑;
  - stashes con `--topo-order` y con filtro de varias ramas, con `proptest` y snapshots ASCII.
- **Filtros:**
  - resolución de patrones contra un `RefIndex` de prueba;
  - `LogScope::Refs` por `--stdin` con `TestRepo`;
  - persistencia y limpieza de ramas que ya no existen.
- **Buscador:** tabla de casos de los campos, mayúsculas, regex inválida, vuelta al principio y conservación tras refresco.
- **Registro de acciones:** cada entrada de menú despacha una acción de la tabla, y cada acción de la tabla tiene etiqueta en los dos idiomas.
- **Firmas:** parser con stderr real de los casos de la investigación (sin gpg, sin `allowedSignersFile`, sin `ssh-keygen`, firma buena, mala y caducada).
- **Mensajes:** tokenizador de Markdown en línea y URLs con una tabla de casos, y sustitución de shortcodes.
- **Operación en curso:** detección de rebase (`rebase-merge` y `rebase-apply`), `git am`, squash y cherry-pick sin commit, con estados generados en `TestRepo`. Continuar, "Continuar con otro mensaje…" (conserva el autor), Saltar y Abortar.
- **Rebase y Drop con `TestRepo`:**
  - reword, squash y fixup sin que git pida mensajes;
  - mensaje con líneas que empiezan por `#`;
  - paradas por `edit` y por conflicto;
  - Ignore Date;
  - Drop de la raíz y de un commit intermedio;
  - condiciones de bloqueo;
  - ruta del binario con espacios, tildes y apóstrofo.
- **Modelo del editor de la lista** en `ramal-core`: grupos, mensaje combinado, validación y plan generado (`commit-tree` + lista), con tests de tabla.
- **Squash y No Commit:** merge, pull y cherry-pick con y sin conflictos.
- **Rendimiento:** "Fecha de autor" es una excepción documentada al objetivo de abrir CPython en menos de 1 s (≈ 1,1–1,2 s con commit-graph y tags). `ramal-bench` gana `--order` y `--first-parent`.
- **Lo visual:** en la [lista de prueba manual](../prueba-manual.md), sección "Fase 2 (v0.3), solo Windows". Cada corte añade su parte.

**Hecho de un corte:** como en el PRD 01:
- tests exigidos en verde;
- CI de la PR en verde;
- criterios de aceptación cumplidos;
- si toca UI, su parte de la lista de prueba manual pasada en Windows.

## Fuera de alcance

- Editor de conflictos propio de 3 vías.
- `--rebase-merges`, y `exec`, `break` y `label` en la lista del rebase.
- `--autostash` en el rebase.
- Secuencias de cherry-pick `-n` lanzadas por Ramal.
- Buscar en el cuerpo de los mensajes.
- Shortcodes de GitHub fuera de gitmoji (gemoji).
- Enlazar referencias `#123` a incidencias del remoto.
- Commits referenciados solo por tags o por el reflog.
- Atajos reasignables.
- Marcar ficheros como revisados: Fase 3 ([PRD 03](03-revision-de-codigo.md)).
- Exportar la configuración del repo y demás ajustes del repo: Fase 4 ([PRD 04](04-configuracion-e-integraciones.md)).
- Instaladores y validación en macOS y Linux. En macOS, ir a HEAD será Cmd+Shift+H.

## Notas

### Plan de cortes de la v0.3

Cortes verticales, cada uno una issue con la etiqueta `slice` en el milestone **Fase 2: historial avanzado**. No hay corte 0: GPUI Kit 1.0.0 sigue siendo la última versión. Los cortes 1, 3, 4, 5, 7 y 8 pueden empezar ya y en paralelo.

| # | Corte | Historias | Depende de |
|---|---|---|---|
| 1 | **Registro de acciones:** todos los comandos como acciones de gpui con una tabla común (etiqueta, grupo, palabras clave, disponibilidad). Menús y atajos migran a la tabla, sin cambios visibles. | 15 | — |
| 2 | **Paleta de comandos:** Ctrl+Shift+P, grupos, recientes, "Ir a rama o tag…", bloqueados con motivo. | 9–14 | 1 |
| 3 | **Buscador e ir a HEAD.** | 1–8 | — |
| 4 | **Qué commits se cargan:**<br>• `LogScope::Refs` por `--stdin`<br>• filtro de ramas múltiple y patrones<br>• ocultar refs, orden, first parent<br>• stashes con filtro y orden<br>• persistencia por repo y ancla | 16–26 | — |
| 5 | **Presentación:**<br>• atenuar y tooltip de vértice<br>• etiqueta combinada<br>• detalle abajo<br>• lista o árbol compactado<br>• padres enlazados y teclado del detalle | 27–34 | — |
| 6 | **Comparación y menú de fichero,** con la vista del fichero en una revisión. | 35–42 | 1, 5 |
| 7 | **Mensajes:** firmas, mailmap, gitmoji, Markdown y URLs. | 43–48 | — |
| 8 | **Operación en curso ampliada:**<br>• rebase, `rebase-apply` y `git am`<br>• "n de m" y Saltar<br>• "Continuar con otro mensaje…" y `ramal --rebase-todo --message`<br>• `GIT_EDITOR=:`<br>• tipos Squash y Cherry-pick sin commit | 49–53 | — |
| 9 | **Squash, No Commit y Record Origin** en merge, cherry-pick y pull. | 54–57 | 1, 8 |
| 10 | **Rebase normal y Drop:** entradas, diálogo con Ignore Date y Launch Interactive (aún desactivado), comprobaciones, Drop por la vía interactiva con `ramal --rebase-todo`. | 58–60, 69 | 1, 8 |
| 11 | **Rebase interactivo:** modelo de la lista en `ramal-core`, mensajes con `commit-tree` y editor de la lista (variante A del prototipo). | 61–68 | 10 |
| 12 | **Validación y v0.3.0:** pasada de la lista de prueba manual en Windows, `ramal-bench` con `--order` y `--first-parent`, y publicación. | — | 1–11 |
