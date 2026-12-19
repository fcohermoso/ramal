# Los comandos son acciones de gpui con una tabla común

Hasta la v0.2, cada menú contextual construía sus entradas como closures (`MenuAction`) o como variantes `Ask` que abren un diálogo, y solo unos pocos comandos globales eran acciones de gpui con atajo. La *paleta de comandos* de la v0.3 necesita listar cualquier comando por su nombre, con su atajo y con el motivo si está bloqueado, y eso no se puede hacer con closures que solo existen mientras el menú está abierto.

Por eso **cada comando de Ramal es una acción de gpui sin parámetros que actúa sobre la pestaña activa y su selección**. Los menús contextuales seleccionan primero la fila (commit, rama, tag, stash) y luego despachan esa misma acción.

Una **tabla en `ramal-ui`** da, por acción:
- la etiqueta i18n;
- el grupo de la paleta;
- las palabras clave;
- un predicado de disponibilidad: `Disponible`, `NoAplica` o `Bloqueado(motivo)`.

Menús, paleta y atajos consultan la misma tabla, así que un comando bloqueado dice lo mismo en los tres sitios. Las acciones y sus atajos se enumeran con la API de gpui (`window.available_actions`, `bindings_for_action`), y la paleta es el `Command` de GPUI Kit. Ver [Paleta de comandos y registro de acciones](https://github.com/fcohermoso/ramal/issues/89) y [componentes-gpui-kit](../research/componentes-gpui-kit.md).

## Considered Options

- **Mantener las closures y añadir una lista paralela para la paleta:** menos refactorización, pero dos fuentes de verdad, con lo que los motivos de bloqueo y las etiquetas se desincronizarían.
- **Acciones de gpui con parámetros** (el hash o la rama dentro de la acción): permitirían lanzar un comando sobre algo no seleccionado, pero la paleta no sabría con qué parámetros listarlas, y los atajos de gpui no llevan datos.

## Consequences

- Es la refactorización grande de la v0.3 (corte 1). Va antes que los cortes que añaden entradas de menú: comparación, Drop, rebase y squash.
- Un comando que necesite un objetivo distinto de la selección (por ejemplo, la segunda fila de una comparación) lo toma del estado de la vista, no de la acción.
- Lo que la paleta no ofrece (acciones sobre una rama concreta, como borrar o renombrar) sigue siendo una acción de la tabla, solo que con un grupo que la paleta no lista.
