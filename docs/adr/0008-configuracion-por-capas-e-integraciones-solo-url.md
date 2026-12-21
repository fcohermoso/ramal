# La configuración de las integraciones va por capas, y las integraciones solo construyen URLs

La Fase 4 ([PRD 04](../prd/04-configuracion-e-integraciones.md)) trae el *enlazado de issues* y la creación de PRs, y una *configuración compartida* que viaja con el repo. El Git Graph original ([investigación](../research/ajustes-del-repo-en-git-graph.md)) resuelve esto de una forma que Ramal no puede copiar tal cual:
- su `.vscode/vscode-git-graph.json` no es una capa sino una **importación**: se copia una vez sobre el estado del repo, con un diálogo, y luego un cambio local o un campo quitado del fichero ya no se distinguen;
- un campo malo descarta el fichero entero;
- sustituye los valores en las URLs **sin codificar**, así que una rama con `#` rompe la URL;
- abre lo que salga de la plantilla.

En Ramal, además, `cx.open_url` en Windows llama a `ShellExecuteW("open", …)`, que abre cualquier cosa, rutas y ejecutables incluidos ([investigación](../research/git-y-ui-para-ajustes-del-repo.md#11-urls-de-remotos-y-abrir-el-navegador)). Y `.ramal.toml` llega con el repo: un clon ajeno trae un fichero que nadie de esta máquina ha escrito.

Por eso:
- **Cada integración se resuelve por capas, en el momento de leerla, campo a campo:** lo local del repo (`RepoState` en `state.json`) manda sobre `.ramal.toml`, y `.ramal.toml` sobre lo global (`settings.toml`). Cada integración es un campo: el enlazado de issues (regex y URL juntas) y los pull requests; nunca se mezclan dos capas dentro de uno. Quitar el valor local ("Usar el heredado") vuelve a ver la capa siguiente.
- **Sin `.ramal.toml`, `.vscode/vscode-git-graph.json` es la capa compartida**, con los mismos dos campos y de solo lectura: Ramal nunca lo escribe. Un campo que no vale se descarta solo él, con un aviso.
- **Las capas solo llevan las integraciones.** La identidad y los remotos son de git; las opciones de vista son de cada máquina y siguen siendo `bool` en `RepoState`.
- **Las integraciones solo construyen URLs:** sin API, sin tokens, sin credenciales. Ramal sustituye los valores en una plantilla y abre el navegador; el usuario inicia sesión en el proveedor como siempre.
- **Solo se abren URLs `http://` o `https://`, y todo valor sustituido se codifica,** salvo el host. Todo lo que abren las integraciones pasa por una sola función de `ramal-core::integrations` que lo comprueba.
- **Las regex de issues usan `fancy-regex` con un límite de pasos.** Así compilan las regex del Git Graph original, que usan *lookahead*, y una regex catastrófica de un `.ramal.toml` ajeno no cuelga la ventana: al llegar al límite no hay enlace.

## Considered Options

- **Importar el fichero compartido una vez y copiarlo, como el original:** necesita `exportedAt`, `lastImportAt` y un diálogo, y un cambio en el fichero no llega a quien ya importó. Con capas, el fichero se relee al cambiar sin preguntar, porque lo local sigue mandando.
- **Meter también las opciones de vista en las capas:** obliga a pasar las casillas de `RepoState` a `Option<bool>`, con su migración, y a un tres estados en el menú Ver. Lo que se comparte de verdad entre un equipo son las integraciones.
- **Leer `vscode-git-graph.json` aunque exista `.ramal.toml`, como otra capa más:** cuatro capas y dudas sobre cuál manda. Con una sola capa compartida, el repo que migra a `.ramal.toml` deja de depender del otro fichero.
- **Llamar a la API de los proveedores** (título y estado de issues y PRs, crear el PR): pide tokens, guardarlos y un cliente por proveedor. Queda fuera del alcance de la fase.
- **`regex` de Rust, ya en el árbol:** es de tiempo lineal, pero no admite *lookaround*, así que algunas regex del Git Graph original no compilarían. `fancy-regex` ya se compila por `syntect` y corta el *backtracking*.
- **Abrir la URL sin comprobarla, como los enlaces que escribe el propio usuario:** un `.ramal.toml` con `url = "C:/x/evil.exe?$1"` ejecutaría un programa al pulsar un enlace.

## Consequences

- Las secciones Issues y Pull requests del panel dicen de qué capa sale lo que se ve, y "Usar el heredado" solo existe cuando hay valor local.
- Un cambio en `.ramal.toml` o en `vscode-git-graph.json` se aplica al momento: el vigilante tiene una clase de cambio propia para ellos.
- "Exportar configuración del repo" escribe lo local y lo compartido que se aplica, nunca lo global, y conserva los comentarios de `.ramal.toml`.
- Un proveedor de PR propio que llega en `.ramal.toml` lleva su plantilla dentro; los de Preferencias solo valen en esta máquina.
- Una plantilla que no da una URL http(s) no abre nada y lo dice. Ramal no puede abrir con las integraciones un esquema propio de una aplicación (por ejemplo, un `jira://`).
- `fancy-regex` y `percent-encoding` pasan a ser dependencias directas de `ramal-core`, sin crates nuevos en el árbol.
