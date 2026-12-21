# PRD 04 — Fase 4 (v0.5): configuración del repo e integraciones

Mapa de planificación: [Mapa: Ramal v0.5, configuración e integraciones](https://github.com/fcohermoso/ramal/issues/137). Parte del [PRD del MVP](00-mvp.md) y de los PRD [01](01-sincronizar-y-stash.md), [02](02-historial-avanzado.md) y [03](03-revision-de-codigo.md), cuyas decisiones siguen vigentes, en particular [Ajustes y persistencia](https://github.com/fcohermoso/ramal/issues/14) (`state.json` por repo y `settings.toml` global). Términos en cursiva o en negrita salen del [glosario](../../GLOSSARY.md).

## Problema

Para cambiar los remotos o la identidad con la que se hacen los commits hay que salir de Ramal y usar la terminal. Lo mismo para saltar de un commit o de una rama a su issue, o para abrir un PR de la rama en la que se trabaja. Además, cada repo se ve con el nombre de su carpeta, aunque haya varios clones que se llaman igual.

## Solución

La **v0.5.0** trae los *ajustes del repo* y dos integraciones que **solo construyen URLs**: sin API, sin tokens y sin credenciales ([ADR 0008](../adr/0008-configuracion-por-capas-e-integraciones-solo-url.md)).
- **Ajustes del repo:** un diálogo propio, "Ajustes del repo…", que se abre desde el menú Repositorio y desde la paleta, con seis secciones:
  - **General:** el mismo estado que el menú Ver, más el *nombre visible*.
  - **Usuario:** `user.name` y `user.email`, local y global, con cuál se aplica.
  - **Remotos:** añadir, editar (también renombra), borrar, fetch con prune o prune tags, prune y un ojo por remoto para ocultar sus ramas.
  - **Issues:** el *enlazado de issues* de este repo, con propuesta automática.
  - **Pull requests:** la creación de PRs de este repo.
  - **Compartir:** la *configuración compartida* y "Exportar configuración del repo".
- **Enlazado de issues:** una regex con grupos y una URL con `$1..$n` convierten los números de issue del mensaje del *detalle de commit* en enlaces. "Ver issue" en el menú de rama abre el issue que nombra la rama. Hay una configuración global en Preferencias › Integraciones, y cada repo puede sobrescribirla.
- **Creación de PRs:** "Crear pull request…" en el menú de rama abre en el navegador la página de *nuevo PR* de GitHub, GitLab, Bitbucket o de un *proveedor de PR* propio.
- **Configuración compartida:** `.ramal.toml` en la raíz del repo, commiteable, con las dos integraciones. Se vigila y se relee al cambiar. Si no existe, se lee `.vscode/vscode-git-graph.json` del Git Graph original, que nunca se escribe. Cada integración se resuelve por *capas*: lo local del repo, luego `.ramal.toml` y luego lo global.

Sale **solo para Windows** (macOS y Linux en pausa), como la v0.4. Toda la fase sale junta como v0.5.0; entretanto solo hay parches 0.4.x.

Investigaciones:
- [ajustes-del-repo-en-git-graph](../research/ajustes-del-repo-en-git-graph.md): cómo lo hace el Git Graph original 1.30.0 ([#138](https://github.com/fcohermoso/ramal/issues/138));
- [git-y-ui-para-ajustes-del-repo](../research/git-y-ui-para-ajustes-del-repo.md): qué hace falta en git, en GPUI Kit 1.0.0 y en ficheros ([#139](https://github.com/fcohermoso/ramal/issues/139)).

Y el [catálogo de funciones](../research/catalogo-funciones.md), §7.3, §8.2 y §8.3.

## Historias de usuario

### El panel y la sección General

1. Como usuario, quiero abrir "Ajustes del repo…" desde el menú Repositorio y desde la paleta. Es un diálogo sobre la pestaña con las secciones General, Usuario, Remotos, Issues, Pull requests y Compartir. Esc o la ✕ lo cierran. Cada cambio se guarda y se aplica al momento, como en Preferencias. Un texto que no vale lo dice en línea y no cambia nada.
2. Como usuario, quiero que la sección General muestre las mismas opciones que el menú Ver para este repo: "Mostrar ramas remotas", "Tags", "Stashes", "`origin/HEAD`", el orden y "First parent". Son el mismo estado: cambiar una en el panel la marca en Ver y recarga el grafo, y al revés.
3. Como usuario, quiero darle al repo un *nombre visible*. Sale en la pestaña, en los recientes de la pantalla de inicio y en el título de la ventana. El campo muestra el nombre de la carpeta como texto de ayuda; vaciarlo vuelve al nombre de la carpeta. Se guarda por repo y se conserva al cerrar Ramal.

### Usuario

4. Como usuario, quiero ver `user.name` y `user.email` en sus dos niveles a la vez:
   - el valor **local** (de este repo) y el **global** (de todos), o "Sin valor";
   - cuál se aplica.

   Si el que se aplica sale de otro sitio (un `include`, un `includeIf` o la configuración del sistema), lo dice, con la ruta del fichero.
5. Como usuario, quiero editar por separado el local y el global de cada campo. Al guardar, Ramal vuelve a leer la configuración. Si el valor que se aplica sigue siendo otro (un `include` posterior lo tapa), lo avisa. Un valor con saltos de línea no vale.
6. Como usuario, quiero que vaciar un campo quite ese valor en ese nivel (`--unset`) en vez de guardar una cadena vacía. Nada se borra sin pedirlo: guardar el global no toca el local, y al revés.

### Remotos

7. Como usuario, quiero ver los remotos del repo, cada uno con:
   - su nombre;
   - su URL de fetch;
   - su URL de push, o "La de fetch" si no tiene;
   - sus botones: ojo, Fetch…, Prune, Editar y Borrar.

   Sin remotos, la sección lo dice y solo ofrece "Añadir remoto…".
8. Como usuario, quiero añadir un remoto con un formulario:
   - nombre;
   - URL de fetch;
   - URL de push, opcional ("Vacía = la de fetch");
   - la casilla "Hacer fetch ahora", marcada.

   Un nombre que git no acepta, uno que ya existe o una URL vacía se avisan en línea. Con la casilla, Ramal hace el fetch de siempre al añadirlo, con su progreso y su Cancelar.
9. Como usuario, quiero editar un remoto con el mismo formulario, sin la casilla:
   - cambiar el nombre lo renombra (`git remote rename`); las ramas que lo seguían siguen haciéndolo con el nombre nuevo;
   - cambiar las URLs las sustituye;
   - vaciar la URL de push vuelve a usar la de fetch.

   Si git avisa de que no ha tocado un refspec propio, el aviso se muestra.
10. Como usuario, quiero que borrar un remoto pida confirmación y diga qué ramas locales dejarán de seguirlo: "Las ramas main y feat/x dejarán de seguir a origin". Sin ramas que lo sigan, la confirmación es simple.
11. Como usuario, quiero que renombrar o borrar un remoto actualice lo que Ramal guarda con su nombre:
    - el ojo de ese remoto (historia 14);
    - la configuración de pull requests de este repo que lo use como origen o como destino (historia 22).
12. Como usuario, quiero hacer fetch de un remoto con dos casillas, "Prune" y "Prune tags". "Prune tags" solo se puede marcar con "Prune" marcada. Empiezan como las tenga el botón Fetch de la barra para este repo.
13. Como usuario, quiero hacer prune de un remoto: borra sus ramas remotas que ya no existen en el remoto, sin traer nada nuevo. Pide confirmación, y como habla con el remoto, muestra su progreso y se puede cancelar.
14. Como usuario, quiero un ojo por remoto para ocultar sus ramas. Al tacharlo, sus ramas remotas desaparecen del grafo y del filtro de ramas, y se recarga el grafo. Se guarda por repo. "Mostrar ramas remotas" del menú Ver sigue mandando: desmarcada, no se ve ninguna, tengan el ojo como lo tengan.

### Enlazado de issues

15. Como usuario, quiero que la sección Issues muestre:
    - la regex y la URL de issues que se aplican;
    - de dónde salen: "De este repo", "De .ramal.toml", "De vscode-git-graph.json", "Global" o "Sin configurar".

    Puedo editarlas para este repo. "Usar el heredado" quita las de este repo y vuelve a las de la capa siguiente.
16. Como usuario, quiero que la regex y la URL se validen de verdad, con el error en línea:
    - la regex compila y tiene al menos un grupo de captura;
    - la URL empieza por `http://` o `https://` y usa al menos un `$n`;
    - cada `$n` de la URL tiene su grupo en la regex.

    Hasta que las dos valen, no se guarda nada.
17. Como usuario, quiero que, sin ninguna configuración en ninguna capa, la sección me proponga una regex: la que más casa en los mensajes de los commits cargados. Si `origin` es de GitHub, GitLab o Bitbucket, también la URL. Sale con la nota "Propuesta a partir de los commits cargados; revísala". "Usar la propuesta" la guarda en este repo.
18. Como usuario, quiero una regex y una URL de issues **globales** en Preferencias › Integraciones, con la misma validación. Valen para todos los repos que no tengan la suya ni la traigan en su configuración compartida.
19. Como usuario, quiero que los números de issue del mensaje del detalle de commit sean enlaces, como las URLs:
    - el clic abre el issue en el navegador;
    - el clic derecho da "Abrir enlace" y "Copiar enlace".

    Si un trozo ya es una URL, no se vuelve issue. En las filas del grafo no hay enlaces de issues.
20. Como usuario, quiero "Ver issue" en el menú de una rama local y de una remota, cuando su nombre casa con la regex que se aplica, también la global:
    - con una coincidencia, abre el issue;
    - con varias, es un submenú con el texto de cada una ("#12", "ABC-3");
    - sin coincidencias, no sale.
21. Como usuario, quiero que Ramal solo abra URLs `http://` o `https://` y que codifique lo que mete en ellas. Si la URL que sale no es http(s), no abre nada y dice por qué.

### Creación de pull requests

22. Como usuario, quiero que la sección Pull requests muestre la configuración que se aplica, en una línea por campo, y de dónde sale ("De este repo", "De .ramal.toml", "De vscode-git-graph.json" o "Sin configurar"). Tiene:
    - "Configurar…" o "Editar…", que abre el formulario y guarda en este repo;
    - "Usar el heredado", que quita la de este repo.
23. Como usuario, quiero un solo formulario con:
    - el proveedor: GitHub, GitLab, Bitbucket o uno propio;
    - los remotos de origen y de destino; el destino puede ser "No es un remoto";
    - el host (`https://…`);
    - owner y repo de origen y de destino;
    - el project id de destino, solo con GitLab y solo con dígitos;
    - la rama destino, a elegir entre las ramas del remoto destino, o escrita si no es un remoto o no tiene ramas.

    Al elegir un remoto, el host y el owner/repo se rellenan con su URL (HTTPS, `git@host:…`, `ssh://` con o sin puerto, y subgrupos de GitLab), y se pueden cambiar. El proveedor se adivina por el host. Si no se reconoce, se queda sin elegir; nunca se pone uno a ciegas.
24. Como usuario, quiero definir mis propios *proveedores de PR* en Preferencias › Proveedores de pull requests: un nombre y una plantilla de URL con `$1..$8`, como en el Git Graph original. Puedo añadirlos, editarlos y borrarlos, y salen en el desplegable de proveedor de todos los repos.
25. Como usuario, quiero "Crear pull request…" en el menú de una rama local y en el de una rama remota del remoto de origen o del de destino. Abre directamente en el navegador la página de nuevo PR, con la rama como origen y la rama destino guardada. Los valores van codificados, así que una rama con `#`, `&` o espacios no rompe la URL.
26. Como usuario, quiero que, sin configuración de PRs, "Crear pull request…" salga atenuado con el motivo "Configura los pull requests en Ajustes del repo". Lanzado igualmente, da el aviso con el mismo motivo.

### Configuración compartida

27. Como usuario, quiero que Ramal lea `.ramal.toml` de la raíz del repo como una capa con el enlazado de issues y los pull requests. Cada integración se resuelve por separado: lo de este repo manda sobre `.ramal.toml`, y `.ramal.toml` sobre lo global. Las secciones Issues y Pull requests dicen de qué capa sale lo que se ve.
28. Como usuario, quiero que, si `.ramal.toml` cambia (lo edito a mano o llega con un pull), Ramal lo relea sin reiniciar ni preguntar: los enlaces del detalle, "Ver issue" y "Crear pull request…" usan lo nuevo.
29. Como usuario, quiero que, sin `.ramal.toml`, Ramal lea `.vscode/vscode-git-graph.json` del Git Graph original como la misma capa, con sus mismos dos campos (issues y PRs). Ramal nunca lo escribe.
30. Como usuario, quiero que un campo que no vale de `.ramal.toml` o de `vscode-git-graph.json` se descarte solo él, con un aviso en la sección Compartir y en la sección afectada. El resto del fichero se sigue aplicando. Un fichero que no se puede leer se ignora con un aviso.
31. Como usuario, quiero "Exportar configuración del repo", en la sección Compartir y en la paleta. Escribe en `.ramal.toml` el enlazado de issues y los pull requests de este repo. Si el fichero ya existe, pregunta antes y conserva sus comentarios y lo que no toca.
32. Como usuario, quiero que la configuración compartida nunca lleve la identidad, los remotos ni las opciones de vista, que son de cada máquina.

## Decisiones de implementación

### Modelo y persistencia

Según el [ADR 0008](../adr/0008-configuracion-por-capas-e-integraciones-solo-url.md).

- **`ramal-core::integrations`**, sin gpui. Sus piezas:
  - `IssueLinking { regex: String, url: String }`, con `compile() -> Result<IssueLinker, IssueError>`. `IssueLinker` tiene la regex de `fancy-regex` ya compilada, con un límite de 1.000.000 de pasos puesto a mano (el valor por defecto del crate), `integrations::STEP_LIMIT`. Un texto que llega al límite no da enlace, sin error. Da:
    - `links(text) -> Vec<IssueLink { range, text, url }>`, para el mensaje;
    - `matches(branch) -> Vec<IssueLink>`, para "Ver issue".
  - `IssueError`: no compila (con el mensaje del motor), sin grupos, la URL no es http(s), la URL no usa ningún `$n` o un `$n` sin grupo.
  - `propose(subjects, origin) -> Option<Proposal { regex, url: Option<String> }>`, para la historia 17.
  - `RemoteUrl::parse(&str) -> Option<RemoteUrl { host, port, owner, repo }>`: HTTPS, `ssh://` con puerto, la forma scp, `usuario[:token]@` (que nunca se guarda) y subgrupos (todo lo que hay entre el host y el repo es el owner), sin `.git`. Las rutas locales y `file://` dan `None`. `host_root()` da `https://host`, con el puerto solo si la URL era http(s).
  - `Provider`: `GitHub`, `GitLab`, `Bitbucket` o `Custom { name, template }`, con su plantilla. `Provider::guess(host)` mira si el host contiene `github`, `gitlab` o `bitbucket`; si no, `None`.
  - `PullRequestConfig`: `provider`, `source_remote`, `dest_remote: Option<String>` (`None` = no es un remoto), `host`, `source_owner`, `source_repo`, `dest_owner`, `dest_repo`, `dest_project_id`, `dest_branch`.
  - `pull_request_url(config, source_branch, source_is_dest) -> Result<String, UrlError>`: sustituye `$1..$8` y comprueba la URL final.
  - `CustomProvider { name, template }`, para Preferencias.
  - `openable(url) -> Option<&str>`: la URL solo si empieza por `http://` o `https://`. Es la única puerta a `cx.open_url` de las integraciones.
- **Plantillas:** las de serie, como en el Git Graph original ([investigación](../research/ajustes-del-repo-en-git-graph.md#pull-request-creation)):
  - GitHub: `$1/$5/$6/compare/$8...$2:$4`;
  - GitLab: `$1/$2/$3/-/merge_requests/new?merge_request[source_branch]=$4&merge_request[target_branch]=$8`, más `&merge_request[target_project_id]=$7` solo si hay project id;
  - Bitbucket: `$1/$2/$3/pull-requests/new?source=$2/$3::$4&dest=$5/$6::$8`.

  `$9` y siguientes se quedan literales.
- **Codificación:** cada valor que se sustituye, salvo el host (`$1`), se codifica con `percent-encoding` (ya en el árbol): todo lo que no es alfanumérico ni `-._~/:` pasa a `%XX`. La `/` se conserva porque la llevan las ramas (`feat/x`) y los owners con subgrupos. En el enlazado de issues se codifica igual cada grupo (corte 3).
- **Propuesta (historia 17):** prueba cuatro patrones sobre los asuntos de los commits cargados y se queda con el que casa en más commits, si casa en más del 10 %: `#(\d+)`, `^(\d+)\.(?=\s|$)`, `^(\d+):(?=\s|$)` y `([A-Z][A-Z0-9]+-\d+)`. Este último exige mayúsculas para no proponer `utf-8`. La URL solo se propone si gana `#(\d+)` y `origin` es de un proveedor conocido (detalles en lo decidido en el corte 3):
  - GitHub y Bitbucket: `<host>/<owner>/<repo>/issues/$1`;
  - GitLab: `<host>/<owner>/<repo>/-/issues/$1`.
- **Capas:** `integrations::Layers { local, shared, global }` resuelve cada integración por separado y devuelve el valor y su `Source` (`Local`, `RamalToml`, `GitGraphJson`, `Global` o `None`). Una integración no mezcla campos de dos capas: el enlazado de issues (regex y URL) y los pull requests son un campo cada uno (cortes 3 a 5). Los pull requests no tienen capa global; lo global de PRs son solo los proveedores propios.
- **`RepoState` gana**, todos con `#[serde(default)]`:
  - `display_name: Option<String>`; vacío se guarda como `None`;
  - `issue_linking: Option<IssueLinking>`;
  - `pull_requests: Option<PullRequestConfig>`;
  - `hidden_remotes: BTreeSet<String>`, los remotos con el ojo tachado.

  Las opciones de vista siguen siendo `bool` en `RepoState`: no entran en las capas. Un `state.json` de la v0.4 se lee igual.
- **`Settings` gana la sección Integraciones**, `integrations: IntegrationSettings { issue_linking: Option<IssueLinking>, providers: Vec<CustomProvider> }`. En `settings.toml` va en `[integrations]`, con `[integrations.issues]` y un `[[integrations.providers]]` por proveedor, con los mismos avisos por clave de `SettingsFile`. Un proveedor sin nombre, sin plantilla o con el nombre repetido se descarta con un aviso (corte 4).
- **`ramal-core::shared_config`** lee y escribe `.ramal.toml` con `toml_edit`, con el mismo patrón que `SettingsFile`: avisos por clave, guardar solo lo que cambia, conservar comentarios, temporal y `rename`. Formato (corte 5):

  ```toml
  [issues]
  regex = '#(\d+)'
  url = "https://github.com/owner/repo/issues/$1"

  [pull_requests]
  provider = "github"          # github | gitlab | bitbucket | custom
  custom_name = "GitHub Corp"  # solo con custom
  template = "$1/..."          # solo con custom
  host = "https://github.com"
  source_remote = "origin"
  source_owner = "owner"
  source_repo = "repo"
  dest_remote = "origin"       # sin la clave = no es un remoto
  dest_owner = "owner"
  dest_repo = "repo"
  dest_project_id = "123"      # solo si tiene valor (GitLab)
  dest_branch = "main"
  ```

  Un proveedor propio lleva su plantilla en el fichero, porque quien lo recibe no tiene los proveedores de Preferencias de quien lo exportó. Las claves desconocidas se ignoran con un aviso.
- **`vscode-git-graph.json`:** `serde_json` con un `struct` de campos opcionales, en `camelCase`. Solo se leen `issueLinkingConfig { issue, url }` y `pullRequestConfig` (proveedor en minúsculas, `custom: { name, templateUrl }`, `destRemote: null` = no es un remoto). `exportedAt` y el resto de claves se ignoran. Cada campo se valida aparte y solo se descarta el que falla.
- **Qué capa compartida se usa:** `.ramal.toml` si existe, aunque no traiga alguna de las dos integraciones; `vscode-git-graph.json` solo si no hay `.ramal.toml` (corte 5).
- **Exportar:** escribe en `.ramal.toml` lo que se aplica de cada integración, si sale de la capa local o de la compartida. Nunca escribe lo global, como el Git Graph original. La capa local se queda como estaba (corte 5).
- **Vigilancia:** `watch::Change` gana `RepoConfig`, para `rel == ".ramal.toml"` o `".vscode/vscode-git-graph.json"`, con la misma espera que `WorkTree`. Hoy esos ficheros caen en `WorkTree` (`watch.rs:61-66`). La pestaña relee la capa compartida y repinta el detalle. La exportación de Ramal la silencia el `Muter`. Como el `Muter` también calla lo que cambia un pull de Ramal, el refresco del final de cada acción relee la capa compartida (corte 5).
- **Git** (`ramal-git`, todo por la CLI, sin gix; [investigación](../research/git-y-ui-para-ajustes-del-repo.md#para-ramal)):
  - `Repo::read_config()`: un solo proceso, `git config -z --show-origin --show-scope --get-regexp` con `user.name`, `user.email`, `remote.*`, `branch.*.(remote|merge|pushremote)` y `remote.pushdefault`. Da la identidad por nivel con su origen, las URLs crudas de cada remoto y qué ramas siguen a cada uno.
  - `Repo::remote_url(remote)`: `git remote get-url`, que aplica `insteadOf`. Es la URL que ven el parser y la propuesta.
  - Acciones nuevas de la cola (`Action`):
    - `SetConfig { scope, key, value }` y `UnsetConfig { scope, key }`, con `--local` o `--global` y la sintaxis anterior a git 2.46;
    - `AddRemote { name, fetch, push }`: `git remote add` y, si hay push, `git remote set-url --push`. El fetch inmediato es el `Action::Fetch` de siempre, encadenado;
    - `EditRemote { name, new_name, fetch, push }`: `git remote rename`, `set-url` y `config --unset-all remote.<n>.pushurl` para vaciar la de push;
    - `RemoveRemote { name }`;
    - `PruneRemote { name }`: `git remote prune`, **acción de red** (askpass, progreso y Cancelar).
  - El nombre de un remoto se valida en segundo plano con `git check-ref-format refs/remotes/<nombre>/x`, como los de rama y tag.
  - El aviso del refspec de `git remote rename` sale de su stderr y se muestra como aviso, no como error.
- **Ocultar remotos:** con ramas remotas visibles, el log pone un `--exclude=<remoto>/*` por cada remoto oculto antes de `--remotes`. El filtro de ramas y las etiquetas dejan fuera sus ramas. Al cargar, los nombres de `hidden_remotes` que ya no son remotos se quitan (corte 2).
- **Renombrar y borrar (historia 11):** en el mismo paso que la acción, el `Workspace` cambia o quita el nombre en `hidden_remotes` y en `pull_requests` de la capa local. Al borrar un remoto que la configuración local de PRs usa, esa configuración se quita, y la confirmación lo dice ("La configuración de pull requests de este repo lo usa y se quitará") (corte 4). Las capas compartidas no se tocan; si nombran un remoto que no existe, la sección Pull requests lo avisa.
- **Nombre visible:** el `Workspace` lo lee de `RepoState` para la pestaña (`workspace.rs:793`, `860`), los recientes y `set_window_title`.

### Interfaz

- **El diálogo (historia 1):** un `Dialog` del Kit sobre la pestaña, uno por pestaña, con una barra lateral de secciones hecha a mano, sin el `Settings` del Kit (corte 1). Al abrirse lanza `read_config` en segundo plano. Usuario y Remotos dicen "Cargando…" hasta que llega, y el panel vuelve a leer después de cada acción. El `~/.gitconfig` no se vigila: se relee al abrir el panel.
- **Campos validados:** el patrón `Field`/`Typed` de `preferences.rs` (guardar solo si vale) con el error en línea de `Field::error` del Kit, que pinta icono y color. `SettingField::input` no sirve porque guarda en cada tecla sin validar.
- **"Usar el heredado":** un botón de la sección, visible solo cuando la capa local tiene valor.
- **Acciones del panel:** los botones que escriben en git (guardar identidad, añadir, editar, borrar, fetch y prune de remotos) pasan por la cola de acciones. Mientras otra acción corre salen atenuados con el motivo de siempre, "Espera a que termine la acción en marcha" (`Blocked::Busy`; cortes 1 y 2). Los fallos de git salen en el aviso de error de siempre, con la orden.
- **Remotos:** filas `h_flex` con los botones (no hay lista editable en el Kit) y "Añadir remoto…", que abre un `Dialog` con `Form`. Borrar, prune y fetch se confirman con `AlertDialog`; el de fetch lleva las dos casillas. El ojo es `IconName::Eye` o `EyeOff`, con el tooltip "Ocultar las ramas de este remoto" o "Mostrar las ramas de este remoto". Prune pide confirmación ("Se borrarán las ramas remotas de origin que ya no existen en el remoto"), y las casillas del fetch empiezan como `FetchChoices` del repo sin escribirlo de vuelta (corte 2).
- **Textos:** "Sin valor", "La de fetch", "Cargando…", la nota "Propuesta a partir de los commits cargados; revísala", el botón "Usar la propuesta" y los nombres de las capas ("De este repo", "De .ramal.toml", "De vscode-git-graph.json", "Global", "Sin configurar").
- **Pull requests:** el formulario es un `Dialog` con `Select` para el proveedor, los remotos y la rama destino. El Kit 1.0.0 no tiene `InputState::pattern`, así que el project id se valida al guardar. "Guardar" escribe la capa local; "Usar el heredado" pide confirmación (corte 4).
- **Preferencias:** dos grupos nuevos al final de la ventana. "Integraciones", con la regex y la URL globales (corte 3), y "Proveedores de pull requests", con la lista de proveedores propios (filas con Editar y Borrar) y debajo los campos Nombre y Plantilla con "Añadir proveedor", sin diálogo (corte 4). La plantilla de un proveedor propio no se valida al guardarla, solo que no esté vacía; la URL final se comprueba al crear el PR.
- **Enlaces en el detalle (historia 19):** `ramal-core::message` marca las coincidencias del `IssueLinker` como enlaces después de las URLs y sin solaparse con ellas. `message_text::MarkdownSource` ya lleva los enlaces y su URL, así que el clic y el menú "Abrir enlace" / "Copiar enlace" de `repo_view/detail.rs` sirven tal cual. La fila del grafo no pasa el `IssueLinker`.
- **"Ver issue" con varias coincidencias:** la pestaña construye el submenú con las coincidencias de la rama, como la mitad remota de una etiqueta combinada (`row_submenu`). Cada entrada abre su URL.
- **Abrir URLs:** todo lo que abren las integraciones pasa por `integrations::openable`. Si la URL no es http(s), un aviso de error: "No se abre: la URL no empieza por http:// o https://". En los tests, la URL abierta se comprueba con `TestAppContext::opened_url` de gpui, sin abrir el navegador (corte 3).
- **Compartir:** dice qué fichero se aplica (`.ramal.toml`, `.vscode/vscode-git-graph.json`, "de solo lectura", o ninguno), lista sus avisos y tiene el botón "Exportar configuración del repo". Si `.ramal.toml` ya existe, un `AlertDialog`: "Ya existe .ramal.toml. Se cambiarán sus secciones de issues y pull requests" con "Exportar" y "Cancelar" (corte 5).

### Comandos

Siguen el [ADR 0005](../adr/0005-comandos-como-acciones-de-gpui-con-una-tabla-comun.md): cada uno es una acción de gpui sin parámetros con su fila en `TABLE`. Las acciones sobre un remoto concreto son botones del panel, no comandos, igual que los campos de Preferencias (corte 2).

| Acción | Grupo | Etiqueta (es / en) | Palabras clave | Disponibilidad |
|---|---|---|---|---|
| `OpenRepoSettings` | Repository (paleta y menú Repositorio) | "Ajustes del repo…" / "Repository Settings…" | `settings`, `repository`, `remote`, `user`, `name`, `email`, `issues`, `pull request`, `config` | Con repo. No espera nunca: lo que escribe en git lo bloquea cada botón |
| `ExportRepoConfig` | Repository (paleta) | "Exportar configuración del repo" / "Export Repository Configuration" | `export`, `share`, `.ramal.toml`, `config`, `issues`, `pull request` | Con repo. Sin integraciones en la capa local ni en la compartida, atenuado: `Blocked::NothingToExport`, "No hay integraciones que exportar en este repo". Solo en la paleta y en la sección Compartir. No espera a la operación en curso ni a la acción en marcha: solo escribe `.ramal.toml` |
| `ViewIssue` | Branch (menú de rama local y remota, como `RebaseOnBranch`) | "Ver issue" / "View Issue" | `issue`, `ticket`, `open`, `browser` | Rama local o remota cuyo nombre casa con la regex que se aplica (`IfApplicable`: sin coincidencias no sale). Solo lee |
| `CreatePullRequest` | Branch (menú de rama local y remota) | "Crear pull request…" / "Create Pull Request…" | `pull request`, `PR`, `merge request`, `MR`, `browser` | Rama local, o remota del remoto de origen o de destino; si es de otro remoto, no sale (`IfApplicable` en el menú de rama remota). Sin configuración, atenuado: `Blocked::NoPullRequests`, "Configura los pull requests en Ajustes del repo". Solo lee |

- **`Facts` gana** `issue_matches: usize` (coincidencias en el nombre de la rama seleccionada) y `pull_request: PullRequestFacts { configured, remote_applies }`.
- **Menús de rama:** en `RowMenu::Branch`, un separador y después `C(CreatePullRequest)` e `IfApplicable(ViewIssue)`, antes de "Copiar nombre de la rama". En `RowMenu::Remote { known: true }`, lo mismo con `IfApplicable(CreatePullRequest)`. En `Remote { known: false }`, solo `IfApplicable(ViewIssue)` (cortes 3 y 4).
- **Menú Repositorio:** `OpenRepoSettings` debajo de "Actualizar", con separador. Sin atajo (corte 1).
- **Orden de los motivos:** `NoPullRequests` y `NothingToExport` van antes que la operación en curso y que la acción en marcha, como `NoReviews`.

**Decidido en el corte 1 ([#140](https://github.com/fcohermoso/ramal/issues/140)):**
- **El diálogo:** barra lateral hecha a mano, no el `Settings` del Kit: así cada sección es un módulo propio (`ramal-ui/src/repo_settings/<sección>.rs`, con su estado y su `render`) y los cortes 2 a 5 no se pisan. `repo_settings.rs` solo conoce los nombres de las secciones (`Section`) y el sitio de cada una. Es un `Dialog` del Kit de 820 px de ancho y 480 de alto, con el título "Ajustes del repo"; se abre siempre en General, y no se abre si ya hay otro diálogo encima. Las secciones aún vacías dicen "Todavía no hay nada aquí.".
- **Comando:** `OpenRepoSettings` va en `TABLE` detrás de `Refresh` y es de los que cambian la vista (`views`), así que nunca espera. En el menú Repositorio va debajo de "Actualizar", con separador, sin atajo. Lo abre la pestaña (`RepoView::open_repo_settings`), que es la que tiene el repo y la cola de acciones.
- **General:** cada casilla y cada radio lanza el mismo `Command` que el menú Ver (`RepoView::command`), así que es el mismo estado, se guarda igual y recarga el grafo. Con el diálogo abierto el menú no se alcanza, porque el diálogo es modal; al volver a abrirlo se ve lo que se cambió en Ver. "Ramas al cargar" sigue siendo el filtro de ramas de la barra, que ya se recuerda por repo; General no lo repite. First parent se titula "Solo el primer padre de los merges".
- **Nombre visible:**
  - Se guarda en cada tecla, como Preferencias, sin espacios alrededor; vacío o solo espacios es `None`. Lo resuelven `RepoState::set_display_name`, `AppState::display_name(root)` y `state::folder_name`.
  - La pestaña lo copia en `Remembered::display_name` y avisa con `RepoViewEvent::DisplayName`.
  - Los recientes muestran el nombre con la ruta debajo, en pequeño.
  - El título de la ventana se pone en cada `render` del `Workspace`, solo si cambia.
- **`read_config` son dos procesos, no uno:** `--show-origin` no distingue el `.git/config` del repo de un `include` suyo (los dos salen con ámbito `local`, y el del repo con la ruta relativa `.git/config`). Por eso se lee una vez con `--includes` (lo que se aplica: el último valor de cada clave) y otra con `--no-includes` (lo que dice el fichero de cada nivel, que es lo que escriben `--local` y `--global`). `ramal-git` da `RepoConfig { effective, own }` con `ConfigEntry { scope, origin, key, value }`, y `ramal-core::identity` saca `Identity { name, email }` con `Levels { local, global, applied }`. El valor que se aplica es `Source::Local` o `Source::Global` si es esa misma entrada (ámbito, fichero y valor); si no, `Source::Elsewhere { scope, file }`, con la ruta resuelta contra la raíz del repo y sin `..`.
- **`SetConfig` y `UnsetConfig`:** `git config --local|--global --replace-all <clave> <valor>` y `--unset-all`, para que una clave escrita dos veces no haga fallar a git. El valor va detrás de la clave, así que uno que empieza por `-` no se toma por una opción. El nivel es `ConfigLevel { Local, Global }`, aparte de `ConfigScope`, que tiene todos los que lista git.
- **Usuario:**
  - Cada uno de los cuatro campos tiene su botón "Guardar" (o Intro). El texto se guarda sin espacios alrededor; vacío quita el valor de ese nivel solo si lo tiene.
  - "Guardar" está atenuado si el texto no cambia lo que hay en git o mientras corre otra acción; en ese caso su tooltip es el motivo de siempre, "Espera a que termine la acción en marcha" (`Blocked::Busy`), en vez del "Hay otra acción en marcha" propuesto.
  - Tras la escritura del panel, cuando la pestaña deja de estar ocupada, se vuelve a leer todo.
  - Debajo de cada clave: "Se aplica: X, de este repo", "…, el global", "…, de <ruta>", "…, de la línea de órdenes" o "Se aplica: sin valor".
  - Si sale de otro sitio, además el aviso "Este valor sale de otro sitio: lo que guardes aquí no se aplica mientras esté ahí", que sirve para la historia 4 y para la 5.
  - Si no se puede leer la configuración, la sección lo dice en rojo.
- **Tests sin tocar la configuración global del usuario:** `Git::with_env(clave, valor)` añade variables a cada proceso de git. Los tests de `ramal-git` y `ramal-core` lo usan a través de `ramal_test_support::GlobalConfig`, que pone `HOME`, `USERPROFILE` y `XDG_CONFIG_HOME` en una carpeta temporal con su `.gitconfig`, además de `GIT_CONFIG_GLOBAL` y `GIT_CONFIG_NOSYSTEM=1`. Hace falta mover el `HOME` porque `GIT_CONFIG_GLOBAL` llegó en git 2.32 y Ramal admite 2.31. El código de producto solo usa opciones anteriores: `--show-scope` (2.26), `--includes`/`--no-includes` (1.7.10), `--replace-all` y `--unset-all`. Los de la UI solo escriben en el repo de prueba.

**Decidido en el corte 2 ([#141](https://github.com/fcohermoso/ramal/issues/141)):**
- **Lo propuesto se queda:** el formulario es un `Dialog` del Kit encima del panel (el Kit apila diálogos; Esc cierra solo el de arriba), y Fetch…, Prune y Borrar preguntan con `AlertDialog`. El ojo es `IconName::Eye`/`EyeOff` con los tooltips propuestos, y la fila de un remoto oculto se atenúa. Las casillas de Fetch… empiezan como `FetchChoices` y no se escriben de vuelta. Los botones que escriben en git salen atenuados con el motivo de siempre, "Espera a que termine la acción en marcha" (`Blocked::Busy`), como en Usuario; el ojo no espera, porque solo cambia lo que carga el grafo. Las acciones sobre un remoto son botones del panel, no comandos de `TABLE`.
- **La lista** sale de `ramal-core::remotes::Remote::from_config`, sobre el mismo `read_config` del corte 1 (lo que se aplica): un remoto es un nombre con `remote.<n>.url`, que puede llevar puntos; se muestran la primera `url` y la primera `pushurl` tal como están escritas, sin `insteadOf`; las ramas que lo siguen son las de `branch.<b>.remote`, con el último valor de cada rama. La sección lee la configuración por su cuenta, al abrir el panel y después de cada acción suya.
- **`AddRemote` y `EditRemote` son una acción con varias órdenes**, que `Repo::run_action` corre en orden y para en la primera que falla, con esa orden en el error. Las órdenes llevan `--` antes del nombre, salvo `git remote rename` y `git remote remove`, que en git antiguos cuentan los argumentos sin leer opciones (el nombre nunca empieza por `-`). Vaciar la URL de push es `git config --local --unset-all remote.<n>.pushurl`, y su código 5 (no había) no es un fallo. "Hacer fetch ahora" encadena el `Action::Fetch` de siempre, con el Prune y el Prune tags del botón Fetch.
- **`PruneRemote` es una acción de red de tipo fetch** (progreso, Cancelar, credenciales sin terminal), pero sin `--progress`: `git remote prune` no lo admite.
- **El nombre** se valida con `Repo::is_valid_remote_name` (`git check-ref-format refs/remotes/<nombre>/x`) en segundo plano a cada tecla. "Falta el nombre" y "Falta la URL de fetch" solo salen tras pulsar "Guardar".
- **Renombrar y borrar:** la pestaña guarda el cambio (`RemoteChange`) al lanzar la acción y lo aplica a `hidden_remotes` solo si la acción acaba bien. El aviso de `git remote rename` sobre un refspec propio se reconoce por `warning:` en lo que imprime git y sale en la sección, en amarillo, hasta la siguiente acción de remotos. La configuración de PRs aún no existe: la actualizará el corte 4 en el mismo sitio.
- **Ocultar remotos:** `HistoryConfig.hidden_remotes` (ordenado) llega al log como `--exclude=<remoto>/*` antes de `--remotes`, y el cargador quita de las refs las ramas `<remoto>/…` (también `<remoto>/HEAD`), así que no hay etiquetas ni entradas en el filtro de ramas. `RepoState.hidden_remotes` es un `BTreeSet` y se guarda con el evento `Loads`. Los nombres que ya no son remotos se quitan cada vez que la pestaña relee sus remotos (`git remote`), solo si esa lectura no falla.
- **Tests de UI** en `ramal-ui/tests/repo_settings_remotes.rs`, aparte de `repo_settings.rs`, para que los cortes en paralelo no se pisen.

**Decidido en el corte 3 ([#142](https://github.com/fcohermoso/ramal/issues/142)):**
- **`ramal-core::integrations`** como se propuso, con estos detalles:
  - `compile()` comprueba en este orden: que la regex compila, que tiene grupos, que la URL es http(s), que usa algún `$n` y que cada `$n` tiene su grupo. `$n` es `$` y un número que no empieza por 0; cualquier otro `$` se queda literal. Un grupo que no participa en la coincidencia se sustituye por nada.
  - Un texto que llega al límite de pasos no da ningún enlace, ni los que ya había encontrado. Las coincidencias vacías no son enlaces.
  - `openable` acepta `http://` y `https://` sin distinguir mayúsculas, con algo detrás.
  - `RemoteUrl::parse` y `host_root` entran ya en este corte, porque la propuesta los necesita. `host_root` conserva `http` y el puerto si el remoto era una URL web.
  - `Layers` lleva referencias (`Layers<'a> { local, shared: Option<(SharedFile, &IssueLinking)>, global }`); hasta el corte 5, `shared` es siempre `None`.
- **Propuesta:** cuenta commits, no coincidencias, sobre los asuntos cargados (sin los stashes); gana el que casa en más, y en un empate el primero de la lista; hace falta pasar del 10 %. La URL, como se propuso, solo con `#(\d+)` y un host que contiene `github`, `bitbucket` o `gitlab`. Se calcula al abrir el panel, en segundo plano, con `read_config` para la URL de `origin`.
- **El mensaje:** `message::spans_linked(text, format, linker)` pasa la regex por cada línea tal como está escrita, así que `^` es el principio de la línea. Una coincidencia que toca una URL se descarta, y dentro de `código` no hay enlaces. El enlace muestra el texto que casa (`#12`) y abre la URL del issue. El clic izquierdo lo atiende el `TextView` del Kit; como el enlazado solo da URLs http(s) con los valores codificados, no hace falta otra puerta. "Abrir enlace" pasa por `issue_linking::open_url`, que usa `openable` y, si no vale, da el aviso "No se abre: la URL no empieza por http:// o https://".
- **"Ver issue":** una rama local casa por su nombre; una remota, por su nombre en el remoto (sin `origin/`), o por el nombre entero si ningún remoto la nombra. Va tras el separador, justo antes de "Copiar nombre de la rama", en los menús de rama local y remota y en la mitad remota de una etiqueta combinada. Con varias coincidencias, `commands::row_menu_with` y `row_submenu` reciben un gancho que convierte esa entrada en submenú; con una, la acción abre la primera.
- **Sección Issues:** "Se aplica: De este repo" (o la capa que sea), la regex y la URL de lo que se aplica, y debajo "Usar el heredado" solo si hay valor de este repo. Cada tecla guarda en este repo cuando las dos valen y no son lo que ya se aplica; vaciar los campos no guarda nada (para volver a lo heredado está el botón). Si lo que se aplica cambia (Preferencias, "Usar el heredado") y los campos no tienen algo a medio escribir, se rellenan. La propuesta sale en un recuadro solo con "Sin configurar"; "Usar la propuesta" la pone en los campos y la guarda si está completa; si no trae URL, dice "Sin URL: complétala tú.". El panel recibe lo que se aplica y los asuntos cargados en `Opened`, porque se crea mientras la pestaña está ocupada.
- **Preferencias › Integraciones:** un grupo al final de la ventana con la regex y la URL globales, con la misma validación. Se guarda en cada tecla cuando las dos valen; vacías las dos, no hay enlazado global.
- **`settings.toml`:** `[integrations.issues]` con `regex` y `url` (`toml_edit` escribe la regex como cadena literal, `'#(\d+)'`). Una tabla que no vale (le falta un campo o no compila) se ignora con el aviso `integrations.issues`; otra clave de `[integrations]` da "desconocida". Quitar lo global borra la tabla, y `[integrations]` si se queda vacía, con sus comentarios.
- **`RepoState.issue_linking`** se guarda con el evento `RepoViewEvent::IssueLinking`, y llega a la pestaña en `Remembered`.
- **Tests de la UI:** la apertura se comprueba con `TestAppContext::opened_url` de la plataforma de test de gpui, que guarda la última URL sin abrir nada, en vez de con un global sustituible.

**Decidido en el corte 4 ([#143](https://github.com/fcohermoso/ramal/issues/143)):**
- **`ramal-core::integrations`** como se propuso, con estos detalles:
  - `Provider` se guarda en minúsculas con la clave `kind` (`{"kind": "github"}`, `{"kind": "custom", "name": …, "template": …}`); un proveedor propio lleva su plantilla, así que borrarlo de Preferencias no rompe el repo que lo usa. `Provider::guess` busca `github`, luego `gitlab` y luego `bitbucket` en el host, sin distinguir mayúsculas.
  - `pull_request_url` quita la `/` final del host, sustituye `$1..$8` con el mismo lector de `$n` que el enlazado de issues del corte 3 (`$9`, `$10`, `$0` y un `$` suelto quedan literales) y codifica con `encode` todo salvo el host. Si lo que sale no pasa `openable`, da `UrlError::NotHttp`.
  - `PullRequestConfig::uses_remote` y `rename_remote` son la regla de la historia 11; `default_branch` elige `main`, luego `master`, luego la primera.
  - `Layers` pasa a ser genérico (`Layers<'a, T>`, con `resolve()`); `issue_linking()` sigue igual. Los pull requests usan `Layers` sin capa global y, hasta el corte 5, sin compartida.
  - No hay `RemoteUrl` nuevo: el formulario usa `RemoteUrl::parse`, `host_root` y `Provider::guess` del corte 3 sobre la URL de fetch tal como está escrita (la misma que lista Remotos, sin `insteadOf`).
- **`settings.toml`:** `[[integrations.providers]]` con `name` y `template`, sin espacios alrededor. Uno sin nombre, sin plantilla o con un nombre repetido se descarta con el aviso `integrations.providers`; el resto se queda. Se reescribe la lista entera solo si cambia, y vacía se quita, con `[integrations]` si se queda vacía.
- **`RepoState.pull_requests`** se guarda con el evento `RepoViewEvent::PullRequests` y llega a la pestaña en `Remembered`. Los proveedores de Preferencias llegan a la pestaña en `ViewConfig::providers`.
- **`CreatePullRequest`:** va en `TABLE` detrás de `RebaseOnBranch` y es de los que solo leen, así que nunca espera a la operación ni a la acción en marcha. `Facts.pull_request` es `PullRequestFacts { configured, remote_applies }`; sin configuración, `remote_applies` vale para cualquier rama remota de un remoto conocido, para que salga atenuado con su motivo. `Blocked::NoPullRequests` va antes que todo lo demás, como `NoReviews`.
- **Menús:** en la rama local, `C(CreatePullRequest)` tras el separador y antes de "Ver issue"; en la remota de un remoto conocido, `IfApplicable(CreatePullRequest)`, así que en las ramas de otro remoto no sale (en vez de salir atenuada sin motivo). En la remota sin remoto conocido no sale. La mitad remota de una etiqueta combinada calcula los mismos hechos para su rama.
- **La rama:** una local va por su nombre; una remota, por su nombre en el remoto. Si su remoto es el de destino y no el de origen, el PR es dentro del repo de destino (`$2`/`$3` = owner/repo de destino), como en el original. Una URL que no es http(s) da el aviso de siempre, "No se abre: …".
- **Sección Pull requests:** "Se aplica: …" con los textos de capa de Issues, una línea por campo (proveedor con su host, origen y destino como `owner/repo (remoto)`, project id si lo hay, rama destino), y "Configurar…" o "Editar…", atenuado mientras se leen los remotos o si no hay ninguno (con su motivo). Si lo que se aplica nombra un remoto que ya no existe, lo avisa en amarillo. "Usar el heredado" pregunta antes, con `AlertDialog` ("¿Quitar la configuración de pull requests de este repo?"): es el "Quitar" propuesto, con el nombre de la historia 22.
- **El formulario:** un `Dialog` de 560 px con `Select` del Kit para el proveedor, los dos remotos y la rama destino. Al abrir sin configuración, origen `origin` (o el primero) y destino `upstream` (o el de origen), como el original, rellenados desde sus URLs; con configuración, lo guardado. Elegir un remoto rellena el host, owner y repo de ese lado; el proveedor solo cambia si el host nombra uno. Las ramas de cada remoto se leen en segundo plano con `refs()`; la rama guardada se añade a la lista si ya no está. Si el destino no es un remoto o no tiene ramas, la rama se escribe.
  - **Sin `InputState::pattern`:** el Kit 1.0.0 no lo tiene, así que el project id se valida al guardar ("El project id solo lleva dígitos").
  - **Al guardar** se exigen proveedor, host http(s), remoto de origen con owner y repo, owner y repo de destino, y rama destino; lo que falta sale en rojo tras pulsar "Guardar". No escribe en git, así que no espera a la acción en marcha.
- **Renombrar y borrar (historia 11):** `RepoView::remote_changed`, al acabar bien la acción, aplica el `RemoteChange` también a `pull_requests` de la capa local. La pregunta de borrar añade, en su propia línea, "La configuración de pull requests de este repo lo usa y se quitará." solo si la usa.
- **Preferencias › Proveedores de pull requests:** dentro de la misma ventana, sin diálogo: la lista con "Editar" y "Borrar", y debajo los campos Nombre y Plantilla con "Añadir proveedor" (o "Guardar proveedor" y "Cancelar" al editar). Borrar no pregunta. La plantilla solo tiene que no estar vacía; la URL final se comprueba al crear el PR.
- **Tests de UI** en `ramal-ui/tests/pull_requests.rs`; la URL abierta se comprueba con `TestAppContext::opened_url`, como en el corte 3.

**Decidido en el corte 5 ([#144](https://github.com/fcohermoso/ramal/issues/144)):**
- **`ramal-core::shared_config`** como se propuso, con estos detalles:
  - `SharedConfig::read(root) -> Option<SharedConfig { file, issue_linking, pull_requests, warnings }>`: `.ramal.toml` si existe, aunque no traiga ninguna integración o no se pueda leer; si no, `vscode-git-graph.json`; sin ninguno, `None`. Da la capa con `issue_linking()` y `pull_requests()` para `Layers`. Lo que se aplica es lo propuesto: lo local, luego el fichero y luego lo global, campo a campo.
  - Los avisos son propios (`shared_config::Warning { key, field, problem }`), no los de `settings.toml`, porque aquí lo malo no tiene valor por defecto: `NotValid` (la integración se descarta), `Unknown` (la clave se ignora) y `Unreadable` (el fichero entero). `field` dice a qué sección va el aviso, además de a Compartir.
  - Lo que trae el fichero se comprueba como lo que escribe el usuario, porque es ajeno: la regex compila con el límite de pasos y la URL es http(s) (`IssueLinking::compile`); el host de PRs pasa `openable`, el proveedor es uno de los tres o `custom` con nombre y plantilla, no falta ningún remoto, owner, repo ni rama, y el project id solo lleva dígitos. La plantilla de un proveedor propio no se comprueba al leerla: la URL final ya pasa `openable` al crear el PR. Un fichero de más de 1 MiB o que no es UTF-8 no se lee.
  - En `.ramal.toml`, `dest_project_id` solo se escribe con valor, y `dest_remote` sin la clave es "no es un remoto". Una clave desconocida, también en `[issues]` o `[pull_requests]`, da un aviso y se conserva al exportar. En `vscode-git-graph.json` solo se miran `issueLinkingConfig` y `pullRequestConfig`; el resto se ignora sin aviso, y un JSON roto o que no es un objeto se ignora con el aviso "No se puede leer…".
  - `export(root, issues, pull_requests)` escribe solo las secciones que cambian, con `toml_edit`, conservando comentarios y claves ajenas, por un temporal y `rename`. `None` deja esa sección como está. No escribe si ya dice lo mismo. Un `.ramal.toml` que no es TOML no se pisa: la exportación da error y no lo mueve.
  - `Layers::exportable()` es lo que se exporta, como se propuso: lo local, o si no lo del fichero compartido; nunca lo global.
- **Vigilancia:** `Change::RepoConfig` para `.ramal.toml` y `.vscode/vscode-git-graph.json` de la raíz (`shared_config::is_shared_file`), con la espera de `WorkTree`. Como también son ficheros del árbol, la pestaña relee la capa y vuelve a contar los cambios sin confirmar; oculta, relee la capa al momento (es pequeña) y deja el recuento para cuando se muestre. `reload` (el refresco de siempre, también el del final de cada acción) relee la capa, que es lo propuesto para el `Muter`. La exportación de Ramal silencia el vigilante y la pestaña relee el fichero ella misma.
- **La pestaña** lee la capa al abrir el repo, en el hilo principal, porque es un fichero pequeño y así los enlaces salen ya con la primera página.
- **`ExportRepoConfig`:** en `TABLE` detrás de `OpenRepoSettings`, solo en la paleta y en la sección Compartir (no en el menú Repositorio). Es de los que no esperan (junto a los que solo leen), con `Facts.exportable` y `Blocked::NothingToExport` ("No hay integraciones que exportar en este repo"), que va con `NoPullRequests`, antes que la operación y la acción en marcha. Si `.ramal.toml` existe, pregunta con `AlertDialog` el texto propuesto, con "Exportar" y "Cancelar"; al acabar, el aviso "Configuración exportada a .ramal.toml" o el error.
- **Sección Compartir:** "Se aplica: .ramal.toml", "Se aplica: .vscode/vscode-git-graph.json, de solo lectura" o "Este repo no tiene configuración compartida.", los avisos del fichero en amarillo, el botón (atenuado con el motivo si no hay nada que exportar) y una nota de que nunca escribe lo global. Issues y Pull requests repiten en amarillo los avisos de su integración. Como ya no queda ninguna sección vacía, se quita el texto "Todavía no hay nada aquí.".
- **Tests de UI** en `ramal-ui/tests/shared_config.rs`.

## Decisiones de tests

Las del MVP y de los PRD 01 a 03, más:

- **Integraciones** (`ramal-core/tests/integrations.rs`), con tests de tabla:
  - `RemoteUrl::parse` con todas las URLs de la [tabla de la investigación](../research/ajustes-del-repo-en-git-graph.md#urls-de-remotos-qué-saca-el-original), más `ssh://` con puerto, `http://` con puerto, `usuario:token@` (el token no aparece en nada) y una ruta `C:/…`;
  - `Provider::guess`: un host desconocido o Azure DevOps dan `None`, nunca Bitbucket;
  - plantillas de los tres proveedores y de uno propio: la rama `feat/a b#1` sale codificada, el project id de GitLab solo con valor, `$9` literal y una PR dentro del mismo repo;
  - validación: sin grupos, `(?:x)`, `\(`, un `$2` con un solo grupo, una URL sin `$n` y una `C:/x/evil.exe?$1`; un *lookahead* compila;
  - una regex catastrófica (`(a+)+$` sobre una cadena larga) llega al límite de pasos sin colgarse y no da enlace;
  - propuesta: los cuatro patrones, el umbral del 10 %, que `utf-8` no se propone y la URL de cada proveedor;
  - `openable`: `https://`, `http://`, `file://`, `javascript:`, `C:\…` y una ruta UNC;
  - capas: cada combinación de local, compartida y global, con su `Source`.
- **Configuración compartida** (`ramal-core/tests/shared_config.rs`): leer `.ramal.toml` con comentarios; un bloque que no vale se descarta solo él; exportar conserva los comentarios y lo que no toca; `vscode-git-graph.json` con todos los campos del esquema del original, con uno que no vale y con un JSON roto.
- **Persistencia:** ida y vuelta de los campos nuevos de `RepoState` (`ramal-core/tests/state.rs`) y de `[integrations]` (`ramal-core/tests/settings.rs`); un `state.json` de la v0.4 y un `settings.toml` sin `[integrations]` se siguen leyendo.
- **Vigilante** (`ramal-core/tests/watch.rs`): `.ramal.toml` y `.vscode/vscode-git-graph.json` dan `RepoConfig`; otro fichero de `.vscode/` sigue dando `WorkTree`.
- **Git** (`ramal-git/tests/`, con `TestRepo` y un `HOME` temporal para el global): `read_config` con un valor local, uno global y uno de un `includeIf`; `SetConfig`/`UnsetConfig` en los dos niveles; añadir, editar, renombrar (las ramas siguen a su upstream) y borrar remotos (la lista de ramas que lo seguían); `PruneRemote` contra un remoto local; `get-url` con `insteadOf`; ocultar un remoto con `--exclude`.
- **UI** (`ramal-ui/tests/repo_settings.rs`, con `TestRepo` y el `TestAppContext` de gpui):
  - el panel se abre desde la acción y cambiar una casilla de General marca Ver;
  - el nombre visible cambia la pestaña y vaciarlo vuelve a la carpeta;
  - renombrar un remoto mueve su ojo y su configuración de PR;
  - un enlace de issue en el detalle con la configuración global sola;
  - "Ver issue" con una y con varias coincidencias;
  - "Crear pull request…" atenuado sin configuración y con la URL esperada con ella (con `TestAppContext::opened_url`);
  - un `.ramal.toml` escrito en disco cambia los enlaces sin reiniciar.
- **Registro de acciones:** los comandos nuevos tienen etiqueta en los dos idiomas y no hay atajos repetidos en un mismo contexto.
- **Lo visual:** en la [lista de prueba manual](../prueba-manual.md), sección "Fase 4 (v0.5), solo Windows". Cada corte rellena su parte.

**Hecho de un corte:** como en el PRD 03:
- tests exigidos en verde;
- CI de la PR en verde;
- criterios de aceptación cumplidos;
- si toca UI, su parte de la lista de prueba manual pasada en Windows.

## Fuera de alcance

- Cualquier llamada a la API de un proveedor, tokens o credenciales para issues o PRs.
- Mostrar el estado o el título de los issues y de los PRs existentes.
- Los commits que solo nombran los reflogs.
- "Ramas al cargar" aparte del filtro de ramas, que ya se recuerda por repo.
- Opciones de vista en `.ramal.toml` y casillas de tres estados en `RepoState`.
- Enlaces de issues en las filas del grafo.
- Push de la rama antes de crear el PR, y elegir otra rama destino al crearlo.
- Importar `vscode-git-graph.json` copiándolo en el repo, o escribirlo.
- Vigilar el `~/.gitconfig` global, y editar otras claves de git que no sean `user.name` y `user.email`.
- Instaladores y validación en macOS y Linux.

## Notas

### Plan de cortes de la v0.5

Cortes verticales, cada uno una issue con la etiqueta `slice` en el milestone **Fase 4: configuración e integraciones**. No hay corte 0: GPUI Kit sigue fijado en 1.0.0 y no entra ningún crate nuevo (`fancy-regex` y `percent-encoding` ya se compilan como transitivos y pasan a ser directos). El corte 1 va primero; luego, el 2 y el 3 pueden ir en paralelo. El 4 va tras el 2 y el 3 (usa `openable` y la codificación del 3), y el 5 tras el 3 y el 4.

| # | Corte | Historias | Depende de |
|---|---|---|---|
| [1](https://github.com/fcohermoso/ramal/issues/140) | **Panel, General y Usuario:**<br>• `OpenRepoSettings` y el diálogo con sus seis secciones (Remotos, Issues, Pull requests y Compartir, vacías)<br>• General con el estado del menú Ver<br>• nombre visible en pestaña, recientes y título<br>• `read_config`, `SetConfig` y `UnsetConfig`; identidad local y global | 1–6 | — |
| [2](https://github.com/fcohermoso/ramal/issues/141) | **Remotos:**<br>• lista, añadir con fetch inmediato, editar con renombrado y borrar con aviso de upstreams<br>• fetch con Prune y Prune tags, y `PruneRemote`<br>• ojo por remoto y `hidden_remotes` | 7–14 | 1 |
| [3](https://github.com/fcohermoso/ramal/issues/142) | **Enlazado de issues:**<br>• `ramal-core::integrations` (`IssueLinking`, `IssueLinker`, propuesta, `openable`) y `fancy-regex` con límite de pasos<br>• sección Issues con validación y propuesta<br>• Preferencias › Integraciones con lo global<br>• enlaces en el detalle y `ViewIssue` | 15–21 | 1 |
| [4](https://github.com/fcohermoso/ramal/issues/143) | **Creación de PRs:**<br>• `RemoteUrl`, `Provider`, `PullRequestConfig` y plantillas con codificación<br>• sección Pull requests con el formulario<br>• proveedores propios en Preferencias › Proveedores de pull requests<br>• `CreatePullRequest`<br>• renombrar o borrar un remoto actualiza la configuración de PR | 11, 22–26 | 2, 3 |
| [5](https://github.com/fcohermoso/ramal/issues/144) | **Configuración compartida:**<br>• capas y `.ramal.toml`<br>• `vscode-git-graph.json` de solo lectura<br>• `Change::RepoConfig`<br>• sección Compartir y `ExportRepoConfig` | 27–32 | 3, 4 |
| [6](https://github.com/fcohermoso/ramal/issues/145) | **Validación y v0.5.0:** pasada de la lista de prueba manual en Windows y publicación. | — | 1–5 |
