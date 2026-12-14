# El visor de diff usa el componente `Diff` de GPUI Kit, en una vista que ocupa la pestaña

El [Corte del MVP](https://github.com/fcohermoso/ramal/issues/8) pedía un "visor de diff propio" porque Ramal no tiene el editor de diffs de VS Code que usa neo. Al prototiparlo apareció que GPUI Kit 0.13 ya trae uno (`gpui_kit::component::diff`): es de solo lectura y virtualizado, recibe el texto de un `git diff` y ofrece modos unificado y lado a lado, diff por palabras o caracteres, resaltado de sintaxis, contexto plegable, cabeceras de fichero plegables con huecos para botones, binarios y renombrados. Ramal lo usa en lugar de escribir su propio visor. Un commit de 5 MB (+148.208 líneas en CPython) tarda 110 ms en git y 41 ms en parsearse.

El diff se abre en una **vista de diff** que sustituye todo el contenido de la pestaña: lista de ficheros a la izquierda y los diffs de todos los ficheros a la derecha en un solo scroll. Esc vuelve al grafo. Ocupa todo el ancho, así que el modo lado a lado cabe, y no compite en altura con el detalle en línea bajo la fila que fijó el MVP.

## Considered Options

- **Diff dentro del detalle de commit** (todos los ficheros en un scroll, al estilo GitHub): con el detalle en línea bajo la fila queda sin altura.
- **Panel inferior a todo el ancho**: el grafo sigue a la vista, pero el panel compite en altura con el grafo y con el detalle.
- **Escribir un visor propio**: mucho trabajo para igualar lo que GPUI Kit ya da.

## Consequences

- Ramal depende aún más de GPUI Kit y de su ritmo de publicación (ver ADR 0002). Si GPUI Kit se abandona, también hay que sustituir el visor.
- El resaltado usa la feature `syntect` (unos 200 lenguajes en pocos MB). Con el tema por defecto colorea pocas cosas, así que hay que ajustar el mapeo de colores.
- La [Comparación](https://github.com/fcohermoso/ramal/issues/8) de la fase 2 y la revisión de código de la fase 3 reutilizan la misma vista; el componente ya admite anotaciones por línea y por fichero.

Ver [Visor de diff integrado](https://github.com/fcohermoso/ramal/issues/12) y la rama `prototype/visor-diff`.
