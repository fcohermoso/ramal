# PRD 01 — Fase 1 (v0.2): sincronizar y stash

Mapa de planificación: [Mapa: Ramal v0.2, sincronizar y stash](https://github.com/fcohermoso/ramal/issues/53). Parte del [PRD del MVP](00-mvp.md), cuyas decisiones siguen vigentes. Términos en cursiva o en negrita salen del [glosario](../../GLOSSARY.md).

## Problema

Con el MVP (v0.1.0), Ramal solo trabaja en local: para traer o publicar cambios y para guardar trabajo a medias hay que salir a la terminal. Además, cuando un merge, cherry-pick o revert se para por conflictos, Ramal enseña el error de git y deja el repo a medias sin decir qué hacer. Y la única *acción de red* que ya existe, Push Tag, se puede colgar para siempre en Windows con la OpenSSH del sistema y no se puede cancelar.

## Solución

La **v0.2.0** añade la sincronización con remotos (fetch, pull, push y ramas remotas), los *stashes* en el *grafo* y el menú de la *fila de cambios sin confirmar*, y una barra de *operación en curso* común a pull, merge, cherry-pick y revert. Todas las *acciones de red* comparten una vía nueva: muestran su progreso, se pueden cancelar sin dejar procesos vivos, piden credenciales dentro de Ramal cuando hace falta y explican sus errores con un mensaje claro y un botón de acción.

Sale **solo para Windows** (macOS y Linux en pausa); lo que depende de la plataforma se diseña para Windows sin cerrar la puerta a macOS. Toda la fase sale junta como v0.2.0; entretanto solo hay parches 0.1.x.

Investigaciones: [credenciales-sin-terminal](../research/credenciales-sin-terminal.md) y [progreso-y-cancelacion](../research/progreso-y-cancelacion.md).

## Historias de usuario

### Acciones de red: progreso y cancelación

1. Como usuario, quiero ver en la franja de acción de la pestaña la fase de una acción de red traducida (Recibiendo objetos, Resolviendo deltas…; las desconocidas tal cual), su porcentaje y una barra, para saber cuánto falta.
2. Como usuario, quiero que antes de que haya porcentaje la franja muestre una barra indeterminada con "Conectando con <remoto>…", y que tras 5 s añada "Puede haber una ventana de credenciales esperando".
3. Como usuario, quiero un botón **Cancelar** en toda acción de red (fetch, pull, push de rama y de tag, borrar rama remota, Fetch into local branch) que la pare sin dejar procesos de git vivos; en el pull se desactiva al acabar el fetch y la franja dice "Fusionando…".
4. Como usuario, quiero que un push cancelado refresque y deje un aviso ámbar que no se cierra solo: "Push cancelado: puede que el remoto ya tenga los cambios; se comprobará en el próximo fetch".
5. Como usuario, quiero seguir navegando (grafo, detalle, vista de diff, otras pestañas) mientras corre una acción de red; las escrituras de ese repo quedan bloqueadas, como en el MVP.
6. Como usuario, quiero que cada pestaña tenga sus acciones por su cuenta, y que una pestaña de fondo muestre un spinner pequeño mientras corre una y un punto rojo si termina en error.
7. Como usuario, quiero que al cerrar una pestaña o la app con un push o un pull en marcha se me pida confirmación ("¿Cancelarlo y cerrar?"), y que un fetch se cancele sin preguntar.
8. Como usuario, quiero que las acciones de red no tengan límite de tiempo: solo se cancelan a mano.
9. Como usuario, quiero que Push Tag (del MVP) use esta misma vía: progreso, Cancelar y sin cuelgues de SSH.

### Fetch

10. Como usuario, quiero un botón **Fetch** en la barra de la pestaña que traiga todos los remotos sin diálogo (un `fetch --atomic <remoto>` por remoto, en orden; ver [Fetch, pull y push](#fetch-pull-y-push)).
11. Como usuario, quiero un desplegable junto a Fetch con "Fetch de <remoto>" por remoto y las casillas **Prune** y **Prune tags**, recordadas por repo y desmarcadas al principio.
12. Como usuario, quiero un *fetch periódico* en la pestaña activa con la ventana enfocada, cada 5 min por defecto y desactivable por repo, que nunca use la franja (solo un icono discreto en la pestaña).
13. Como usuario, quiero que el fetch periódico ceda ante mí: si lanzo una acción mientras corre, se cancela y la mía empieza al momento; si le toca mientras corre otra acción, se salta ese ciclo.
14. Como usuario, quiero que el fetch periódico nunca me pida credenciales; si las necesita o falla, el icono lo dice ("El fetch periódico necesita credenciales: haz un fetch manual") y se pausa hasta un fetch manual correcto.

### Pull y Push

15. Como usuario, quiero botones **Pull** y **Push** en la barra que actúen sobre la rama actual y su *upstream* sin diálogo, con contadores **↓n** y **↑n** calculados en local contra el upstream.
16. Como usuario, quiero que Pull haga fetch y luego merge del upstream, respetando `pull.ff` (`only`: falla si no puede avanzar; `false`: siempre crea commit de merge; sin configurar: avanza si puede y si no crea merge) e ignorando `pull.rebase`, con un tooltip que lo explica. Sin `--autostash`.
17. Como usuario, quiero que con HEAD desenganchado Pull y Push estén desactivados, y que sin upstream Pull esté desactivado ("La rama no sigue ninguna remota") y Push abra el diálogo Push Branch con **Set Upstream** marcado y `origin` (o el único remoto) elegido.
18. Como usuario, quiero un diálogo **Push Branch…** (menú de rama local) con casillas de remotos (preseleccionado el del upstream u `origin`), **Set Upstream** (marcada si no hay upstream) y modo **Normal / Force With Lease / Force**, que empieza siempre en Normal. No sube tags.
19. Como usuario, quiero que **Force With Lease** falle si el remoto cambió desde lo que veo en el grafo, aunque el fetch periódico haya movido la ref remota por detrás.

### Ramas remotas

20. Como usuario, quiero **Delete Remote Branch…** en el menú de rama remota, con confirmación.
21. Como usuario, quiero que Delete Branch muestre, si la rama tiene upstream, la casilla "Borrar también `<remoto>/<rama>`", desmarcada y sin recordar.
22. Como usuario, quiero **Fetch into local branch…** en el menú de una rama remota cuando existe una local con el mismo nombre que no es la actual, con la casilla **Force Fetch** desmarcada.
23. Como usuario, quiero **Pull into current branch…** en el menú de rama remota, con la casilla **No fast-forward** recordada y desmarcada al principio.
24. Como usuario, quiero que el checkout de una rama remota cuyo nombre ya existe en local me ofrezca "Checkout de la rama existente y pull" u otro nombre; ese pull es solo fast-forward y, si han divergido, se hace el checkout, no se fusiona y se me avisa.

### Credenciales y errores

25. Como usuario, quiero que cuando git necesite un usuario, una contraseña, una passphrase o aceptar un host desconocido, Ramal me lo pregunte en un diálogo dentro de la pestaña que lanzó la acción (contraseñas y passphrases ocultas; el host con su huella, Aceptar o Cancelar; cualquier otra pregunta, tal cual). Ramal no guarda nada.
26. Como usuario, quiero que si esa pestaña no es la activa se marque como "necesita atención" y la ventana parpadee en la barra de tareas, sin cambiarme de pestaña.
27. Como usuario, quiero que cancelar una de esas preguntas termine la acción con un aviso neutro, "Cancelado", sin franja roja.
28. Como usuario, quiero que Ramal respete mis propios `GIT_ASKPASS`, `SSH_ASKPASS` o `core.askPass` si los tengo.
29. Como usuario, quiero que en Windows la ventana de Git Credential Manager salga encima de Ramal.
30. Como usuario, quiero que los errores de red empiecen con un mensaje claro y un botón de acción, con la salida de git plegada en "Detalles" (ver la tabla en [Decisiones de implementación](#errores-de-red)). Una identidad de host cambiada nunca se ofrece aceptar.

### Operación en curso

31. Como usuario, quiero una franja ámbar fija bajo la barra de la pestaña mientras haya un merge, cherry-pick o revert parado (también uno empezado o terminado fuera de Ramal), con el texto que da git ("Merge de origin/main en main", "Cherry-pick de a1b2c3d", "2 de 5" en secuencias) y el número de ficheros en conflicto. Un pull con conflictos se ve como su merge.
32. Como usuario, quiero **Continuar** (desactivado mientras queden conflictos: "Resuelve 3 conflictos para continuar"), **Saltar** (solo en cherry-pick y revert) y **Abortar** (con confirmación); Continuar usa el mensaje que propone git.
33. Como usuario, quiero un grupo **"En conflicto"** arriba del todo en el detalle de la fila de cambios sin confirmar, con **Abrir** (app predeterminada), **Abrir mergetool** (solo si `merge.tool` está configurado) y **Marcar resuelto** por fichero.
34. Como usuario, quiero que Marcar resuelto me pida confirmación si el fichero aún tiene marcas de conflicto.
35. Como usuario, quiero que mientras dure estén desactivados, con el tooltip "Hay un merge en curso", checkout, merge, cherry-pick, revert, reset, pull, Stash y Apply/Pop; fetch, push, tags, crear o borrar ramas que no son la actual, copiar y navegar siguen disponibles.

### Stashes

36. Como usuario, quiero ver cada stash en el grafo como un vértice cuadrado en un carril corto propio que sale de su *commit base*, en la fila que le toca por su fecha, con la etiqueta `stash@{n}` y su mensaje.
37. Como usuario, quiero que los stashes no muevan filas ya mostradas al cargar más commits, y que un stash cuyo base aún no está cargado se dibuje como un *padre no cargado*.
38. Como usuario, quiero que viendo todas las ramas no se pierda ningún stash aunque su base no esté en ninguna rama, y que con una rama filtrada solo vea los stashes cuyo base está en la historia de esa rama.
39. Como usuario, quiero abrir el detalle de un stash (mensaje, fecha, `stash@{n}`, enlace a su commit base y ficheros cambiados respecto al base, con los no seguidos en un grupo "Sin seguimiento") y su vista de diff.
40. Como usuario, quiero un menú de stash con Apply y Pop (casilla **Reinstate Index**, desmarcada y recordada), Drop (con confirmación), Create Branch from Stash, Copy Name y Copy Hash.
41. Como usuario, quiero que si Apply o Pop dan conflictos se me enseñe el mensaje de git, los ficheros en conflicto aparezcan en la fila de cambios sin confirmar y, en Pop, se me avise de que el stash no se ha borrado.
42. Como usuario, quiero ir al stash siguiente con Ctrl/Cmd+S y al anterior con Ctrl/Cmd+Shift+S.

### Cambios sin confirmar

43. Como usuario, quiero **Stash…** en el menú de la fila de cambios sin confirmar, con mensaje opcional y **Include Untracked** (marcada al principio y recordada).
44. Como usuario, quiero **Reset…** con Mixed (quita lo preparado del índice) o Hard (descarta los cambios), que empieza siempre en Mixed; Hard pide confirmación.
45. Como usuario, quiero **Clean untracked…**, que borra ficheros y directorios sin seguimiento pero nunca los ignorados, con una confirmación que dice cuántos se borrarán.
46. Como usuario, quiero que esas tres entradas se desactiven si no hay nada que hacer.

### Diálogos

47. Como usuario, quiero que las opciones destructivas (Force Fetch, el modo de push forzado, borrar en el remoto, Reset Hard y Force Delete) empiecen siempre en el valor seguro, y que el resto de opciones se recuerde. **Force Delete deja de recordarse** (cambia el MVP).

## Decisiones de implementación

### Vía de red

Según [Progreso y cancelación de procesos git de red](https://github.com/fcohermoso/ramal/issues/55) y [Progreso, cancelación y concurrencia en la UI](https://github.com/fcohermoso/ramal/issues/56).

- **Procesos:** las acciones de red se lanzan con `process-wrap` 11.1: Job Object con kill-on-close en Windows y grupo de procesos propio (`process_group(0)`) en Unix, con la misma API y sin `unsafe` en Ramal. `Child::kill` no basta: `cmd\git.exe` es un lanzador y un push siguió enviando tras matarlo. Cancelar en Unix: SIGTERM al grupo, 1–2 s y SIGKILL. Ojo: arrastra `windows` 0.101 además del 0.62 de gpui; la alternativa era `win32job` más un módulo pequeño con `unsafe` permitido. **Decidido en el corte 1 (#63):** se acepta la copia de `windows` 0.101 (el lock ya tenía 0.57, 0.61 y 0.62); solo cuesta tiempo de compilación y mantiene `unsafe_code = "forbid"` sin excepciones.
- **Órdenes:** `--progress`, `COLUMNS=1000`, `-c maintenance.autoDetach=false -c gc.autoDetach=false` (para que el mantenimiento automático corra dentro del job o grupo y se cancele con la acción) y `fetch --atomic`. Git no acepta `--atomic` con `--all` ni con varios remotos ("--atomic can only be used when fetching from one remote"), así que el fetch de todos es un `fetch --atomic` por remoto.
- **Progreso:** se parsea stderr partiendo por `\r` y `\n` (`Fase: NN% (n/total)[, tamaño | velocidad]`, `, done.` al acabar la fase; líneas `remote: ` aparte). Lo que no encaja va al log. No hay alternativa estable: `GIT_TRACE2` y `push --porcelain` no dan porcentajes.
- **Cola de acciones:** `ActionQueue` gana una vía con `spawn` para las acciones de red, que emite eventos de progreso, devuelve un handle de cancelación y refresca siempre al final, también tras cancelar. Las acciones locales siguen como en el MVP, sin Cancelar.
- **Pull** = fetch del upstream (cancelable) + `merge` del upstream (no cancelable), con `--ff-only` o `--no-ff` según `pull.ff`, y `--no-rebase` implícito al no usar `git pull`.
- **Push cancelado:** estado desconocido; se refresca y se avisa (historia 4), sin red extra para verificarlo.
- **Fetch periódico** ([#13](https://github.com/fcohermoso/ramal/issues/13)): solo pestaña activa y ventana enfocada; si el usuario lanza una acción, se cancela (es seguro); si le toca mientras corre otra, se salta.
- **Push Tag** migra a esta vía.

### Fetch, pull y push

Según [Diálogos de fetch, pull y push](https://github.com/fcohermoso/ramal/issues/57).

- **Contadores ↓n ↑n:** `git rev-list --left-right --count <rama>...<upstream>`, en local; se recalculan con cada refresco.
- **Force With Lease** con valor esperado explícito: `--force-with-lease=<rama>:<hash de <remoto>/<rama> en el grafo>`.
- **Fetch into local branch:** `git fetch <remoto> <rama>:<local>` (con `+` si Force Fetch).
- **Checkout y pull:** checkout de la local y `merge --ff-only` de la remota; si falla por divergencia, el checkout se queda y se avisa.
- **Estado de diálogos:** Prune, Prune tags y el fetch periódico (por repo), No fast-forward del pull, Reinstate Index e Include Untracked se recuerdan en `state.json`; Force Delete sale de `DialogChoices`.
- **Decidido en el corte 2 (#64, PR #77):**
  - **Fetch de todos:** un `fetch --atomic <remoto>` por remoto, en orden, parando en el primero que falle, como Push Tag a varios remotos. `fetch --all --atomic` no existe con dos o más remotos.
  - Prune tags solo se puede marcar con Prune, como en git. El fetch periódico nunca hace prune.
  - Prune, Prune tags y el fetch periódico activado se guardan por repo en `state.json` (`RepoState.fetch`), no en `DialogChoices`.
  - El intervalo es fijo (5 min); solo se activa o desactiva por repo, desde el desplegable de Fetch. El primero llega 5 min después de abrir la pestaña; si al volver el foco ya toca, corre en menos de 10 s.
  - El icono del fetch periódico va junto al botón Fetch, no en la etiqueta de la pestaña.
  - El fetch de un pull trae solo la rama del upstream, así que no cuenta como fetch manual para reanudar el periódico.
- **Decidido en el corte 3 (#65, PR #75):**
  - El fetch del pull usa un refspec explícito (`+refs/heads/<rama>:refs/remotes/<remoto>/<rama>`), así el merge siempre usa lo recién traído. Si el upstream es otra rama local, Pull es solo el merge.
  - Los contadores solo aparecen si no son cero. Sin remotos y sin upstream, Push está desactivado.
  - Con varios remotos marcados, Set Upstream se aplica solo al primero. Al remoto del upstream se sube a la rama del upstream; a los demás, con el nombre de la rama local.
  - Force With Lease usa el nombre completo (`--force-with-lease=refs/heads/<rama>:<hash>`). Si Ramal nunca vio la rama remota, exige que no exista.
  - Durante el merge del pull la franja dice "Fusionando…" con Cancelar desactivado, y cerrar la pestaña sigue pidiendo confirmación.
- **Decidido en el corte 8 (#70, PR #76):**
  - Stash con solo ficheros sin seguimiento: la entrada está activa, pero OK espera a que se marque Include Untracked.
  - Clean sigue disponible durante una operación en curso (la historia 35 no lo bloquea). Su recuento es el de `clean -nd`: una carpeta entera sin seguimiento cuenta una vez.
  - Reset… sobre HEAD no ofrece Soft, que no haría nada.
- **Decidido en el corte 4 (#66):**
  - Delete Remote Branch es `git push <remoto> --delete refs/heads/<rama>`: una acción de red de envío (cancelarla deja el aviso ámbar y cerrar la pestaña pide confirmación). No espera a la operación en curso.
  - "Borrar también" sale solo si el upstream es de un remoto y Ramal aún ve su rama remota; borra en el remoto la rama del upstream (que puede tener otro nombre) y solo si la local se ha borrado.
  - Fetch into local branch usa refs completas (`refs/heads/<rama>:refs/heads/<rama>`), no cuenta como fetch manual para reanudar el periódico y no espera a la operación en curso.
  - Pull into current branch es como Pull (fetch con refspec explícito y merge), pero manda la casilla y no `pull.ff`: marcada, `--no-ff`; desmarcada, el merge por defecto. Desactivado con HEAD desenganchado y durante una operación en curso.
  - Checkout y pull no hace fetch: fusiona con `--ff-only` la rama remota que se ve en el grafo. Elegir otro nombre empieza con el campo vacío y no acepta el de una rama local existente. Si el merge falla, el aviso va sobre la salida de git en la franja de error.

### Credenciales

Según [Credenciales sin terminal (Windows y macOS)](https://github.com/fcohermoso/ramal/issues/54) y [Autenticación y errores de red](https://github.com/fcohermoso/ramal/issues/61).

- Se mantienen `GIT_TERMINAL_PROMPT=0`, stdin nulo y `CREATE_NO_WINDOW`.
- **`ramal --askpass`:** modo auxiliar del binario. Se exportan `GIT_ASKPASS`, `SSH_ASKPASS` y `SSH_ASKPASS_REQUIRE=force` solo si el usuario no tiene los suyos (entorno ni `git config --get core.askPass`). El proceso auxiliar recibe la pregunta como único argumento, la envía a la instancia principal por el **socket de instancia única** con un token por acción en una variable de entorno, y escribe la respuesta en stdout; sale con código ≠ 0 si se cancela. No escribe nada en disco. El mismo canal servirá a `--rebase-todo` en la Fase 2.
- **Preguntas reconocidas:** `Username for '…': ` (visible), `Password for '…': ` y `Enter passphrase for key '…': ` (ocultas), `…(yes/no/[fingerprint])? ` (host con huella). Cualquier otra, como texto.
- **Fetch periódico:** askpass en modo "cancelar siempre" y `GCM_INTERACTIVE=never`, solo para él.
- **Windows:** `GCM_MODAL_PARENTHWND` con el `HWND` de la ventana principal en las acciones de red.
- **Casos sin tratamiento propio:** OpenSSH < 8.4 y plink/Pageant; los cubre Cancelar.
- **Decidido en el corte 5 (#67):**
  - git y ssh lanzan el askpass sin shell y solo con la pregunta, así que `GIT_ASKPASS` y `SSH_ASKPASS` apuntan al propio `ramal.exe`, que entra en modo askpass cuando tiene `RAMAL_ASKPASS_TOKEN` en el entorno (o con `--askpass`). El nombre del socket va en `RAMAL_ASKPASS_SOCKET`.
  - Por el socket: una línea JSON `{"askpass":{"token":…,"prompt":…}}` y la respuesta, un string JSON o `null` al cancelar. Cada conexión tiene su hilo, para que una pregunta abierta no bloquee a otra instancia. Un token desconocido o de una acción ya terminada se cancela.
  - Qué se exporta, por variable: `GIT_ASKPASS` solo si el usuario no tiene `GIT_ASKPASS`, `core.askPass` ni `SSH_ASKPASS` (git usa los tres); `SSH_ASKPASS` solo si no tiene `SSH_ASKPASS`, y `SSH_ASKPASS_REQUIRE=force` solo si además no tiene `SSH_ASKPASS_REQUIRE`.
  - El fetch periódico pone siempre el askpass de Ramal (que cancela todo), aunque el usuario tenga el suyo: nunca debe preguntar.
  - Sin socket de instancia única no hay askpass: git pregunta con la ventana de GCM o falla como antes. `GCM_MODAL_PARENTHWND` va igual.
  - Cancelar una pregunta cancela la acción: termina en "Cancelado" (franja neutra), también en un push, sin el aviso ámbar.
  - Una pregunta no reconocida se oculta si nombra `password`, `passphrase`, `PIN` o `token`. Aceptar un host responde `yes`.
  - El parpadeo usa `Window::request_attention` de gpui (`FlashWindowEx` dentro de gpui, una vez y solo con la ventana sin foco): sin `unsafe` en Ramal.
  - El clasificador solo explica escrituras con una acción de red (el merge de un pull incluido). Un host desconocido no aceptado (`Host key verification failed.` sin el aviso de cambio) no está en la tabla y sale como desconocido, pero para el fetch periódico cuenta como "necesita credenciales". Sin host en la salida, el mensaje usa el nombre del remoto.
  - Botones: Reintentar repite las mismas acciones; Pull y Fetch son los de la barra; Push… abre Push de la rama actual; Stash… el diálogo de Stash. "Detalles" despliega la orden y la salida de git.

### Errores de red

Clasificación por stderr (git sale con 128 en todos; tabla completa en la [investigación](../research/credenciales-sin-terminal.md#clasificar-errores)). La franja roja empieza con el mensaje y el botón, y la salida de git va plegada en "Detalles".

| Caso | Mensaje | Acción |
|---|---|---|
| Auth HTTPS fallida o repo inexistente (GitHub responde igual) | "No se pudo autenticar en <host>, o el repositorio no existe" | Reintentar |
| SSH rechaza la clave | "<host> rechazó la clave SSH" | pista: `ssh-add` |
| Host cambiado | "¡La identidad de <host> ha cambiado!" | ninguna |
| DNS o sin conexión | "No hay conexión con <host>" | Reintentar |
| TLS | "Certificado no válido de <host>" | ninguna |
| Push non-fast-forward | "El remoto tiene commits que no tienes" | Pull |
| Lease caducado | "El remoto cambió desde lo que ves" | Fetch |
| Hook o rama protegida | las líneas `remote:` tal cual | — |
| El upstream ya no existe | "La rama remota ya no existe" | Push… |
| Cambios locales chocan con el pull | "Tus cambios locales chocan con lo que llega" | Stash… |
| Desconocido | la salida de git, como en el MVP | — |

Se clasifica por la primera línea específica, nunca por `Could not read from remote repository.`, que sale en todos los fallos SSH.

### Operación en curso

Según [Barra de operación en curso](https://github.com/fcohermoso/ramal/issues/59).

- **Detección** por `MERGE_HEAD`, `CHERRY_PICK_HEAD`, `REVERT_HEAD` y `sequencer/` (con `sequencer/todo` para "n de m"); el texto del merge sale de `MERGE_MSG`. El vigilante de refresco gana esos ficheros.
- **Continuar** con `GIT_EDITOR=true` (`merge --continue`, `cherry-pick --continue`, `revert --continue`); **Saltar** con `--skip`; **Abortar** con `--abort`.
- **Conflictos:** ficheros sin fusionar de `git status --porcelain=v2` (entradas `u`). Abrir mergetool con `git mergetool --no-prompt -- <ruta>` solo si `merge.tool` está configurado. Marcar resuelto = `git add -- <ruta>`, con aviso si quedan líneas `<<<<<<<`, `=======` o `>>>>>>>`.
- El diseño de la barra debe servir sin cambios para el rebase de la Fase 2.

### Stashes

Según [Comportamiento del grafo](https://github.com/fcohermoso/ramal/issues/11) y [Stashes en el grafo y menú de cambios sin confirmar](https://github.com/fcohermoso/ramal/issues/58).

- **Carga:** `git stash list` (hash, padres, fecha, mensaje) al abrir el repo y en cada refresco que toque `logs/refs/stash`. Cada stash se inserta en el historial por su fecha mientras llega el streaming; como se conocen desde el principio, las *filas estables* se mantienen ([ADR 0001](../adr/0001-layout-del-grafo-por-filas-estables.md)).
- **Bases:** viendo todas las ramas, los commits base de los stashes se añaden a las revisiones del `git log` para que su historia se cargue. Con una rama filtrada, se muestran solo los stashes cuyo base aparece en esa historia.
- **Layout:** carril corto propio; solo la arista al base (primer padre). Los padres de índice y de no seguidos se ocultan.
- **Detalle:** `git diff-tree` del stash contra su primer padre, más los ficheros del tercer padre (no seguidos) si existe.
- **Acciones:** `stash apply [--index]`, `stash pop [--index]`, `stash drop`, `stash branch <nombre> <stash>`; del menú de cambios sin confirmar, `stash push [-u] [-m]`, `reset --mixed HEAD`, `reset --hard HEAD`, `clean -fd` (con `clean -nd` para contar).

## Decisiones de tests

Las del MVP, más:

- Parser de progreso con snapshots de stderr real (con `\r`, `remote:` y líneas partidas con `COLUMNS` bajo).
- Clasificador de errores con una tabla de stderr reales (de la investigación) y un caso por fila de la tabla.
- Cancelación en `ramal-core` con un remoto lento falso (el `fake-git` de `ramal-git` o un servidor local): al cancelar no queda ningún proceso hijo y la cola vuelve a estar libre.
- `ramal --askpass` con un fake que simula git llamando al askpass y una instancia principal de prueba que responde por el socket; cancelar sale con código ≠ 0.
- Force With Lease, pull con `pull.ff=only`/`false` y fetch into local branch con `TestRepo` y un remoto `file://`.
- Operación en curso: conflictos generados con `TestRepo` para merge, cherry-pick (también en secuencia) y revert; detección, Continuar, Saltar y Abortar.
- Stashes: layout con `proptest` incluyendo stashes (filas estables con base no cargado) y snapshots ASCII nuevos.
- Lo visual, en la [lista de prueba manual](../prueba-manual.md), solo en Windows; las pruebas de macOS quedan en su sección pendiente.

**Hecho de un corte:** como en el MVP: tests exigidos en verde, CI de la PR en verde (Windows y Linux) y macOS en verde tras fusionar, criterios de aceptación cumplidos y, si toca UI, su parte de la lista de prueba manual en Windows.

## Fuera de alcance

- **Rebase** (también `pull.rebase`), **Squash** del pull y del merge, y **"Editar mensaje"** al continuar una operación en curso: Fase 2 ([PRD 02](02-historial-avanzado.md)).
- Ocultar stashes y demás opciones de vista: Fase 2.
- `--autostash` en el pull y subir tags junto con la rama.
- Instaladores y validación en macOS y Linux; el `PATH` de los procesos hijos en macOS (Finder solo da `/usr/bin:/bin:/usr/sbin:/sbin`) se decide al retomar macOS.
- Detectar OpenSSH < 8.4 o plink/Pageant.
- Guardar credenciales en Ramal.

## Notas

### Plan de cortes de la v0.2

Cortes verticales, cada uno una issue con la etiqueta `slice` en el milestone **Fase 1: sincronizar y stash**. Los cortes 1, 6 y 7 pueden empezar ya y en paralelo.

| # | Corte | Historias | Depende de |
|---|---|---|---|
| 1 | **Vía de red:** `process-wrap`, cola con `spawn`, progreso y Cancelar, `COLUMNS` y `autoDetach=false`, franja con fase, porcentaje y Cancelar, confirmación al cerrar; Push Tag migra. | 1–9 | — |
| 2 | **Fetch:** botón con desplegable (remotos, Prune, Prune tags), `--atomic` por remoto; fetch periódico. | 10–14 | 1 |
| 3 | **Pull y Push:** botones con ↓n ↑n, pull con `pull.ff`, Push sin upstream, Push Branch, Force With Lease explícito, regla de lo destructivo. | 15–19, 47 | 1 |
| 4 | **Ramas remotas:** Delete Remote Branch, casilla en Delete Branch, Fetch into local branch, Pull into current branch, checkout y pull. | 20–24 | 3 |
| 5 | **Askpass y errores:** `ramal --askpass` por el socket, diálogos, `GCM_MODAL_PARENTHWND`, fetch periódico sin preguntas, mensajes de error con acción. | 25–30, 14 (credenciales) | 2, 3, 8 |
| 6 | **Operación en curso:** detección y vigilante, franja ámbar, Continuar, Saltar y Abortar, grupo "En conflicto", Marcar resuelto, bloqueos. | 31–35 | — |
| 7 | **Stashes en el grafo:** carga, carril, base no cargado, filtro, detalle, menú y atajos. | 36–42 | — |
| 8 | **Menú de cambios sin confirmar:** Stash…, Reset…, Clean…. | 43–46 | 7 |
| 9 | **Validación y v0.2.0:** pasada de la lista de prueba manual en Windows, `ramal-bench` y publicación. | — | 1–8 |
