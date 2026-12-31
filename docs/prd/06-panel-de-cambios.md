# PRD 06 — Fase 6 (v0.7): panel de cambios

Parte del [PRD del MVP](00-mvp.md) y de los PRD [01](01-sincronizar-y-stash.md), [02](02-historial-avanzado.md) y [03](03-revision-de-codigo.md), cuyas decisiones siguen vigentes salvo lo que se dice aquí. Términos en cursiva o en negrita salen del [glosario](../../GLOSSARY.md).

## Problema

Para saber qué ficheros han cambiado hay que abrir el detalle de la *fila de cambios sin commit*, que además se pierde de vista al moverse por el grafo. Ahí todo sale mezclado contra HEAD, sin distinguir lo que está *staged*. Y para hacer un commit hay que salir de Ramal.

## Solución

La **v0.7.0** trae el *panel de cambios*, a la izquierda del grafo ([ADR 0010](../adr/0010-commits-con-el-indice-de-git-a-la-vista.md)):
- **Ver:** los ficheros en conflicto, **Staged**, **Changes** y **Untracked**, cada grupo con su propio diff.
- **Elegir:** stage, unstage y *discard* por fichero, carpeta, selección o grupo.
- **Hacer commit:** mensaje con borrador, commit vacío con confirmación, *amend* y "Commit y push".

La *fila de cambios sin commit* sigue en el grafo como hasta ahora, con su detalle, su menú y su diff conjunto contra HEAD.

Sale **solo para Windows** (macOS y Linux en pausa).

## Historias de usuario

### Panel

1. Como usuario, quiero un panel a la izquierda del grafo con los ficheros que tienen cambios sin commit, para verlos sin perder de vista el historial.
2. Como usuario, quiero mostrar u ocultar el panel desde el menú Ver, desde la paleta y con Ctrl+B. La primera vez sale visible.
3. Como usuario, quiero cambiar el ancho del panel arrastrando su borde. El ancho y la visibilidad se recuerdan para toda la app, no por repo.
4. Como usuario, quiero que el panel siga ahí con el texto "Sin cambios" cuando no hay ninguno, para que el grafo no cambie de ancho.
5. Como usuario, quiero los ficheros en cuatro grupos, en este orden: **En conflicto**, **Staged**, **Changes** y **Untracked**.
   - Cada grupo lleva su número de ficheros.
   - Los vacíos no se muestran.
   - Un fichero cambiado después de su stage sale en Staged y en Changes.
6. Como usuario, quiero que los ficheros salgan en árbol o en lista según la preferencia que ya existe, con el tipo de cambio y las líneas de cada uno.
7. Como usuario, quiero que el panel se actualice solo cuando cambio ficheros o hago stage desde fuera de Ramal, conservando el scroll, la selección y las carpetas plegadas.

### Diff

8. Como usuario, quiero que un clic en un fichero abra la vista de diff de su grupo, colocada en ese fichero:
   - **Staged:** de HEAD al índice, que es lo que entrará en el commit.
   - **Changes:** del índice al fichero en disco.
   - **Untracked:** el fichero entero como añadido.

   Los ficheros en conflicto no abren diff: conservan sus botones "Abrir", mergetool y "Marcar como resuelto".
9. Como usuario, quiero que el panel siga visible con la vista de diff abierta. Si el diff es de cambios sin commit, el panel hace de lista de ficheros y la lista de la vista de diff se oculta. En los demás diffs, o con el panel oculto, la vista de diff conserva la suya.
10. Como usuario, quiero que el diff de un grupo se actualice cuando cambian los ficheros o el stage. Si el fichero que veía sale del grupo, pasa al siguiente. Si el grupo se queda vacío, lo dice.

### Stage, unstage y discard

11. Como usuario, quiero hacer stage o unstage de un fichero, de una carpeta, de varios ficheros seleccionados o de un grupo entero:
    - con los botones que salen al pasar el ratón por la fila o por la cabecera del grupo;
    - con Espacio sobre la selección;
    - desde el menú de fichero.
12. Como usuario, quiero seleccionar varios ficheros de un grupo con Ctrl+clic y Mayús+clic. Seleccionar así no abre el diff.
13. Como usuario, quiero hacer discard de ficheros de Changes o de Untracked, con los mismos botones y el mismo menú:
    - En Changes, el fichero vuelve a como está en el índice, y lo staged se conserva.
    - En Untracked, el fichero va a la papelera.
    - Siempre pide confirmación, con el nombre del fichero si es uno o el número si son varios.
    - En Staged no se ofrece.
14. Como usuario, quiero hacer stage, unstage y discard también con la vista de diff abierta, para elegir mientras reviso.
15. Como usuario, quiero hacer stage y "Marcar como resuelto" durante una *operación en curso*, para terminarla sin salir de Ramal.

### Commit

16. Como usuario, quiero un campo de mensaje de varias líneas en el panel:
    - La primera línea es el asunto, con un contador discreto de sus caracteres.
    - Ctrl+Enter hace commit.
    - Sin mensaje, el botón "Commit" está desactivado y dice por qué.
17. Como usuario, quiero que el borrador del mensaje se guarde por repo y siga ahí al cambiar de pestaña y al cerrar Ramal. Solo se borra cuando el commit sale bien.
18. Como usuario, quiero que "Commit" incluya exactamente lo que está staged.
19. Como usuario, quiero que, sin nada staged, Ramal pregunte "No hay nada staged. ¿Seguro que quieres hacer un commit vacío?":
    - "Commit vacío" lo hace.
    - "Stage de todo y commit" sale solo si hay ficheros en Changes o en Untracked, y los incluye todos.
    - "Cancelar" no hace nada.
20. Como usuario, quiero que el commit siga mi configuración de git: identidad, firma y hooks. Si un hook o la firma fallan, veo su salida y conservo el mensaje y lo staged.
21. Como usuario, quiero poder hacer commit con HEAD desacoplado, con un aviso fijo en el panel: "No estás en ninguna rama".
22. Como usuario, quiero que "Commit" esté desactivado, con el motivo, en estos casos:
    - durante una operación en curso, donde remite a Continuar;
    - con ficheros en conflicto;
    - mientras Ramal ejecuta otra *acción* en el repo.

### Amend y push

23. Como usuario, quiero una casilla "Amend" que carga el mensaje del último commit para rehacerlo con lo que esté staged. Al desmarcarla vuelve mi borrador. Sin commits no se ofrece.
24. Como usuario, quiero que amend sin nada staged cambie solo el mensaje, sin el aviso de commit vacío.
25. Como usuario, quiero un aviso al marcar "Amend" si el último commit ya está en el upstream. Ramal lo permite.
26. Como usuario, quiero "Commit y push", que hace el commit y, si sale bien, el mismo push que el botón Push de la barra, incluida la elección de remoto si la rama no tiene upstream. Si el push falla, el commit se conserva y veo el error.
27. Como usuario, quiero que "Commit y push" esté desactivado, con el motivo:
    - con HEAD desacoplado;
    - sin remotos;
    - al hacer amend de un commit que ya está en el upstream, donde remite a Push Branch… con Force With Lease.

### Vocabulario

28. Como usuario en español, quiero ver los términos de git en inglés en toda la interfaz (*commit*, *staged*, *untracked*, *discard*, *amend*), sin que el panel diga una cosa y los menús otra.

## Decisiones de implementación

### Lectura

- **Una sola lectura de estado:** `ramal-core` gana una lectura de los grupos a partir de `git status --porcelain=v2 -z -uall`, que ya se lanza. La `X` de cada entrada `1` o `2` da Staged y la `Y` da Changes. `?` es Untracked y `u` es conflicto. `parse_status_entries` funde hoy las dos letras, y se queda como está para la fila de cambios sin commit.
- **Líneas:** dos `--numstat`, uno con `--cached` y otro sin él. Los untracked no llevan recuento, como ahora.
- **Independiente de la fila:** el panel funciona aunque la preferencia "Mostrar los cambios sin commit" esté quitada.
- **Refresco:** cuelga de `recount`, que ya se lanza con el vigilante del directorio de trabajo y del índice. Con el panel oculto no se leen los `--numstat`.
- **Intent-to-add** (`git add -N`, `.A` en el estado): sale en Changes como añadido.
- **Lista virtualizada:** un repo puede tener miles de untracked.

### Diff

- `DiffSource` gana las variantes de Staged, Changes y Untracked. Con `Uncommitted` son las cuatro en las que el panel hace de lista.
- **Staged** es `git diff --cached` y **Changes** es `git diff` sin revisión, con las `PATCH_OPTIONS` de siempre. Sin commits, Staged se compara con el árbol vacío.
- Untracked reutiliza la lectura actual, con su límite de tamaño y el botón de diff grande.
- El difftool y el menú de fichero respetan los lados de cada grupo.
- El botón de la *revisión de código* no sale en ninguno de los tres.

### Escrituras

Son *acciones*: una a la vez por repo, con su registro de errores y silenciando el vigilante, como las demás.

- **Rutas:** se pasan por la entrada estándar con `--pathspec-from-file=- --pathspec-file-nul` y tomadas literalmente (`--literal-pathspecs`), para no chocar con el límite de la línea de órdenes de Windows ni con nombres con `*` o `[`. El git mínimo (2.31) lo admite.
- **Stage:** `git add -A`, para incluir los borrados.
- **Unstage:** `git reset -q`, y no `git restore --staged`, que falla en un repo sin commits ("could not resolve HEAD"; comprobado con git 2.39).
- **Renombrados:** unstage necesita las dos rutas. Con solo la nueva, el borrado de la antigua se queda staged (comprobado).
- **Discard en Changes:** `git restore --worktree`, que toma el contenido del índice y conserva lo staged (comprobado).
- **Discard de un intent-to-add:** `git restore --worktree` lo deja **vacío** (comprobado), así que se trata como un untracked: a la papelera, y se quita su entrada del índice.
- **Papelera:** hace falta una dependencia nueva (por ejemplo, el crate `trash`), con su licencia en `THIRD-PARTY-NOTICES.txt`. Si la papelera falla, no se borra nada y se dice.
- **Antes de un discard** se vuelve a leer el estado: si el fichero ya no está en el grupo de la confirmación, no se toca.
- **"Stage de todo"** es Changes más Untracked. Los conflictos no entran.

### Commit

- `git commit --cleanup=whitespace -F <fichero>`, con el mensaje escrito por `Repo::write_message`, como en "Continuar con otro mensaje…". Así una línea que empieza por `#` se conserva.
- **Commit vacío:** con `--allow-empty`, solo tras la confirmación. Al pulsar el botón se vuelve a leer el índice, para no confiar en una foto antigua.
- **Amend:** con `--amend --allow-empty`. Sin `--allow-empty`, git se niega si lo staged deshace el commit entero (comprobado).
- **"Ya está en el upstream":** HEAD es antecesor de la ref remota que sigue la rama, tal como se ve en local.
- **Hooks:** pueden tardar. El panel enseña que el commit está en marcha.
- **"Commit y push":** dos acciones encadenadas. La segunda es el push normal de la barra, nunca forzado.

### Interfaz y estado

- **Dónde va:** en `repo_view`, en un módulo propio, a la izquierda de lo que hoy ocupa la pestaña. El grafo, su detalle y la vista de diff comparten el resto.
- **Grupos y filas:** reutilizan `FileTree` y las filas de `repo_view/files.rs`.
- **`state.json`:** visibilidad y ancho en `AppState`, y el borrador en `RepoState`, todo con `#[serde(default)]`. El borrador se escribe con retardo, no en cada tecla. El mensaje de un amend a medias no pisa el borrador.
- **Comandos:** cada uno es una acción con su fila en `TABLE` ([ADR 0005](../adr/0005-comandos-como-acciones-de-gpui-con-una-tabla-comun.md)). Ctrl+B está libre. Espacio solo actúa con el foco en la lista del panel, no en el mensaje.

### Vocabulario

En `locales/es.yml`:

| Hoy | Pasa a |
|---|---|
| Cambios sin confirmar | Cambios sin commit |
| sin seguimiento | untracked |
| lo preparado, cambios preparados | lo staged, cambios staged |
| descartar (cambios) | hacer discard |

"Descartar" se queda donde no habla de cambios de ficheros, como al cerrar un aviso. Los textos en inglés y los PRD anteriores no cambian.

## Decisiones de tests

Las de los PRD anteriores, más:

- **`ramal-git`, con git real:**
  - stage, unstage y discard de ficheros modificados, añadidos, borrados y renombrados;
  - un fichero en Staged y en Changes a la vez;
  - un repo sin commits;
  - rutas con espacios, acentos, `*` y `[`;
  - intent-to-add;
  - commit, commit vacío, amend, amend que vacía el commit y un hook que falla.
- **`ramal-core`:** el reparto en grupos con tests de tabla, y `state.json` con y sin los campos nuevos.
- **`ramal-ui`**, con `TestRepo` y el `TestAppContext` de gpui:
  - mostrar, ocultar y recordar el panel;
  - qué diff abre cada grupo, y qué lista de ficheros se ve;
  - selección múltiple y Espacio;
  - las confirmaciones de discard y de commit vacío;
  - el borrador al fallar un hook y al marcar y desmarcar Amend;
  - cuándo se desactivan "Commit" y "Commit y push", y con qué motivo.
- **Registro de acciones:** etiquetas en los dos idiomas y sin atajos repetidos.
- **Lo visual:** en la [lista de prueba manual](../prueba-manual.md), sección "Fase 6 (v0.7), solo Windows". Cada corte añade su parte.

**Hecho de un corte:** como en los PRD anteriores: tests y CI en verde, criterios de aceptación cumplidos y, si toca UI, su parte de la lista de prueba manual pasada en Windows.

## Fuera de alcance

- Stage, unstage y discard por bloques o líneas.
- Saltar hooks (`--no-verify`) y sign-off.
- Plantillas de mensaje (`commit.template`), mensajes generados y ayudas para escribir gitmoji.
- Resolver conflictos dentro de Ramal.
- Deshacer un discard desde Ramal. Los untracked se recuperan de la papelera.
- Varios borradores o changelists.
- Editar ficheros.
- Instaladores y validación en macOS y Linux.

## Notas

### Plan de cortes de la v0.7

Cortes verticales, cada uno una issue con la etiqueta `slice` en el milestone **Fase 6: panel de cambios**. Van en orden: cada uno depende del anterior.

| # | Corte | Historias | Depende de |
|---|---|---|---|
| [1](https://github.com/fcohermoso/ramal/issues/171) | **Panel de solo lectura:**<br>• grupos, refresco, visibilidad y ancho<br>• diff de cada grupo, con el panel como lista<br>• vocabulario en español | 1–10, 28 | — |
| [2](https://github.com/fcohermoso/ramal/issues/172) | **Stage, unstage y discard:**<br>• botones, menú, Espacio y selección múltiple<br>• confirmación y papelera | 11–15 | 1 |
| [3](https://github.com/fcohermoso/ramal/issues/173) | **Commit:**<br>• mensaje y borrador<br>• commit vacío y "Stage de todo y commit"<br>• hooks, HEAD desacoplado y bloqueos | 16–22 | 2 |
| [4](https://github.com/fcohermoso/ramal/issues/174) | **Amend y "Commit y push":**<br>• casilla, aviso de commit publicado<br>• push encadenado, nunca forzado | 23–27 | 3 |
