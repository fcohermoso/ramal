# El núcleo no depende de gpui y guarda el historial por columnas

Ramal se divide en un workspace de cinco crates: `ramal-git` (lanzar y parsear git, construir órdenes), `ramal-graph` (layout fila a fila; el port de neo solo en tests), `ramal-core` (sesión de cada repo: historial, refs, refresco, operación en curso, cola de acciones, ajustes y estado), `ramal-ui` (gpui + GPUI Kit) y el binario `ramal` (arranque, `ramal [ruta]`, modos auxiliares del rebase). Solo `ramal-ui` depende del framework, para poder sobrevivir a un cambio de GPUI Kit ([ADR 0002](0002-stack-de-ui-gpui-con-gpui-kit.md)).

El historial se guarda **por columnas**, no como un `struct` con `String` por fila: hashes `[u8; 20]`, padres como índices `u32` (con marca de padre no cargado), autores y emails internados, asuntos en un búfer único con desplazamientos, refs en un mapa aparte y aristas del grafo en un búfer común con un rango por fila. El cuerpo, los ficheros y el diff se piden al abrir el detalle (caché LRU de 50). Presupuesto: **≤ 64 MB para 175k commits**, medido por `ramal-bench`; el prototipo con un `struct` por fila gastaba unos 300 MB en total.

La carga corre en hilos del sistema con procesos git (sin tokio). El historial solo crece: cada bloque publica una instantánea inmutable (`Arc`) que la UI pinta sin locks; un refresco construye otro historial y lo intercambia de golpe. Cada carga lleva un número de generación para descartar resultados viejos y matar sus procesos. Las acciones de escritura pasan por una cola por repo, de una en una.

## Considered Options

- **Un `struct` por fila con `String`** (prototipo): más simple, pero unas 5-10 veces más memoria.
- **tokio / async:** no aporta nada con procesos git en hilos y añade un runtime junto al ejecutor de gpui.
- **Capa propia que envuelva los componentes de GPUI Kit:** descartada por coste; basta con que el núcleo no dependa de gpui.

## Consequences

- Los repos **SHA-256** quedan fuera: se detectan al abrir y se muestra un mensaje. Admitirlos solo tocaría `ramal-git` y el tipo del hash.
- **Instancia única** con un socket local (named pipe en Windows, socket Unix en macOS): `ramal ruta` con Ramal abierto envía la ruta y termina. Es la única comunicación entre procesos, y solo transporta rutas.
