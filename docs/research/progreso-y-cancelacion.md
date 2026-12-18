# Progreso y cancelación de procesos git de red

Ticket: #55 (mapa #53). Bloquea a #56 y #60. Fecha de corte: 17 de diciembre de 2026.
Probado en Windows 11 con git 2.39.1.windows.1 (`C:\Program Files\Git\cmd\git.exe`, el que elige `locate.rs`) y Rust 1.100. Crates revisados: `process-wrap` 11.1.0 (9-12-2026) [C1], `win32job` 2.1.0 (10-11-2026) [C4], `command-group` 5.0.1 (abandonado) [C3].
macOS 13+ en Apple Silicon: **solo investigación de escritorio, sin Mac ni CI de macOS**. El comportamiento Unix genérico (grupos de procesos, señales, restos en disco) se midió en Linux (WSL2, Ubuntu 22.04, git 2.34.1). Ver [macOS](#macos).

## Pregunta

¿Cómo se lee el progreso de un `git fetch` / `pull` / `push` largo y cómo se cancela sin dejar el repo dañado, en Windows? Incluye el formato de `--progress` con stderr redirigido y `LC_ALL=C`, si hay algo más estable (`GIT_TRACE2`, `push --porcelain`), cómo matar el árbol de procesos entero, qué queda a medias tras cancelar y cómo encaja con la cola de acciones (`crates/ramal-core/src/actions.rs`).

## Resumen

- **El progreso solo sale con `--progress` explícito.** Con stderr en un pipe, git no escribe progreso si no se le pide [P3][P4]. Con `--progress` escribe en stderr líneas `Fase: NN% (actual/total)[, tamaño | velocidad]` separadas por `\r`, y `, done.` + `\n` al terminar cada fase. Las líneas del servidor llevan el prefijo `remote: ` y terminan en 8 espacios en vez de `\e[K` (no es una terminal) [P2]. Con `LC_ALL=C` los títulos salen en inglés. Los del servidor (`remote:`) no dependen de Ramal. Medido en la máquina; ver [Progreso](#progreso).
- **Hay que fijar `COLUMNS` alto.** Si la línea no cabe en `term_columns()` (que lee `COLUMNS`, 80 por defecto), git parte la línea en `Fase:\n` + `  NN% (...)\r` [P1]. Medido con `COLUMNS=20`. Con `COLUMNS` grande el parser no tiene que manejar ese caso.
- **No hay nada más estable que stderr.** `GIT_TRACE2_EVENT` solo da el inicio y el fin de cada fase (`region_enter`/`region_leave` con categoría `progress`) y los totales al final, sin porcentajes intermedios, y solo si el progreso está activo [P1]. `push --porcelain` solo cambia el informe final de refs (a stdout, separado por tabuladores), no el progreso [P4]. Recomendación: parsear stderr partiendo por `\r` y `\n`, y tratar cualquier línea que no encaje como texto libre para el log.
- **`Child::kill` no sirve para cancelar.** `cmd\git.exe` es un lanzador que arranca `mingw64\bin\git.exe`. Matar el proceso que devuelve `spawn` deja vivo al git real y a sus hijos, y el fetch **sigue hasta el final** (medido). Además git lanza `git remote-https`, `git-remote-https.exe`, `git index-pack`, `git pack-objects`, `ssh`, `git-credential-manager`, `git maintenance run --auto`...
- **La solución es un Job Object** con `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`: los hijos heredan el job, `TerminateJobObject` mata a todos y, si Ramal muere, se mueren con él [W1][W2][W3]. Probado: tras cancelar no queda ningún proceso git. Hay que crear el proceso suspendido, meterlo en el job y luego reanudarlo, o el lanzador puede crear al git real antes de entrar en el job.
- **Crate recomendado: `process-wrap` 11.1** (sucesor oficial de `command-group`, mantenido por watchexec, API síncrona sobre `std::process::Command`, sin tokio). Hace bien lo del proceso suspendido (`CREATE_SUSPENDED` + `NtResumeProcess`) y deja el `unsafe` dentro del crate, lo que respeta `unsafe_code = "forbid"` del workspace [C1][C2]. Coste: trae `windows` 0.101 (gpui usa 0.62, así que habría dos copias). `win32job` usa `windows` 0.62, pero no crea el proceso suspendido, y reanudarlo a mano exige `unsafe`. Rust estable no tiene API de Job Objects, y `raw_attribute` (para pasar `PROC_THREAD_ATTRIBUTE_JOB_LIST` al crear el proceso) sigue siendo inestable [R1].
- **Cancelar un fetch es seguro.** Probado matando en «Receiving objects 21 %» y al empezar «Resolving deltas»: refs intactas, `FETCH_HEAD` vacío y un `objects/pack/tmp_pack_*` huérfano (40 MB en el primer caso). `git count-objects -v` lo cuenta como `garbage`, `git prune` lo borra cuando caduca (2 semanas por defecto) y el siguiente fetch funciona [P6]. El riesgo real es un `.lock` huérfano si se mata justo mientras se escriben las refs: entonces el siguiente fetch falla en esa ref, pero **actualiza las demás**. Con `fetch --atomic` (git ≥ 2.31, el mínimo de Ramal) no actualiza ninguna [P3][P7]. Probado.
- **Cancelar un push no garantiza que no se haya hecho.** Si el pack ya salió entero, el servidor actualiza la ref aunque el cliente muera. Probado en local: matando solo el `git push` incluso al 0 % de «Writing objects», la ref remota quedó actualizada, porque `git pack-objects` es otro proceso que siguió enviando [P5]. Con el job entero muerto a mitad de envío, el servidor no actualizó nada. Ramal debe tratar un push cancelado como **estado desconocido**: refrescar las refs remotas con `fetch` o `ls-remote` antes de afirmar nada.
- **Pull: separarlo en fetch (cancelable) + merge/rebase (no cancelable).** La parte de red es el fetch. Matar un merge o un rebase a medias deja `index.lock`, `MERGE_HEAD` o `rebase-merge/`, y el siguiente comando falla con «Unable to create '.../index.lock': File exists» (probado). Es local y rápido, así que no aporta nada cancelarlo.
- **macOS (sin verificar en un Mac):** la herramienta es un grupo de procesos (`process_group(0)` al lanzar, `killpg` al cancelar). `process-wrap` 11.1 lo da con el envoltorio `ProcessGroup` y la misma API que `JobObject`, así que **un solo crate cubre Windows y macOS sin `unsafe` en Ramal**. Diferencias con Windows: se puede cancelar con `SIGTERM` primero (git borra sus `.lock`; medido en Linux) y `SIGKILL` después; `/usr/bin/git` probablemente hace `exec` y no deja un lanzador vivo; el `git gc`/`maintenance` automático se separa con `setsid` y **se escapa del grupo** (medido en Linux), y no hay equivalente a `KILL_ON_JOB_CLOSE` si Ramal se cae. Ver [macOS](#macos).
- **Encaje con la cola:** hoy `run_action` llama a `.output()` y espera. Hace falta un camino de ejecución aparte para las acciones de red: `spawn` en un job, un hilo que lee stderr y emite eventos de progreso, y un *handle* de cancelación que haga `TerminateJobObject`. Al terminar o cancelar se refresca siempre. Ver [Encaje con la cola de acciones](#encaje-con-la-cola-de-acciones).

## Progreso

### Cuándo sale

La documentación de `fetch` y `push` dice que el progreso se escribe en stderr «por defecto cuando está conectado a una terminal» y que `--progress` lo fuerza aunque no lo esté [P3][P4]. Medido clonando `BurntSushi/ripgrep` con stderr a fichero:

| Invocación | stderr |
|---|---|
| `git clone URL` | solo `Cloning into 'rg-noflag'...\n` (28 bytes) |
| `git clone --progress URL` | 19.279 bytes: 404 `\r` y 7 `\n` |

`-q` gana a `--progress` para el progreso local: con `clone -q --progress` solo salieron las líneas `remote:`.

### Formato

Ejemplo real de `clone --progress` (los `\r` como saltos y solo la primera y la última línea de cada fase):

```
Cloning into 'rg-flag'...
remote: Enumerating objects: 14736, done.        
remote: Counting objects:   0% (1/567)        
remote: Counting objects: 100% (567/567), done.        
remote: Compressing objects: ...
remote: Total 14736 (delta 450), reused 301 (delta 301), pack-reused 14169 (from 3)        
Receiving objects:   0% (1/14736)
Receiving objects: 100% (14736/14736), 6.19 MiB | 6.84 MiB/s, done.
Resolving deltas:   0% (0/10284)
Resolving deltas: 100% (10284/10284), done.
```

Y de `push --progress` a un repo local:

```
Enumerating objects: 14262, done.
Counting objects: 100% (14262/14262), done.
Delta compression using up to 16 threads
Compressing objects: 100% (3846/3846), done.
Writing objects: 100% (14262/14262), 5.88 MiB | 41.83 MiB/s, done.
Total 14262 (delta 10169), reused 14262 (delta 10169), pack-reused 0
remote: Resolving deltas: 100% (10169/10169), done.        
```

Lo que dice el código (`progress.c`) [P1]:

- Cada actualización es `"%3u%% (%"PRIuMAX"/%"PRIuMAX")%s"`: porcentaje con 3 caracteres, `(actual/total)` y, si hay *throughput*, `, <tamaño> | <velocidad>`. Si no hay total, solo el número.
- Se escribe al cambiar el porcentaje o cada segundo (temporizador `SIGALRM`). En el clon de ripgrep salieron 102 líneas de «Receiving objects» (una por cada 1 %).
- Fin de línea `\r` mientras dura la fase. Al acabar, `, done.` y `\n`.
- Algunas fases son diferidas (`start_delayed_progress`, p. ej. «Checking connectivity»): solo aparecen si duran más de unos segundos.
- **Partición de línea:** si `título + contador` no cabe en `term_columns()`, git escribe `Título:` + `\n` y desde ahí solo `  contador\r`. `term_columns()` lee `COLUMNS` y, si no hay terminal, usa 80. Medido con `COLUMNS=20`: `Receiving objects:  \n    0% (1/14554)\r...`. Con 80 columnas no se parte en los casos medidos (la línea más larga, de git/git, tenía 63 caracteres), pero un repo con decenas de millones de objetos y velocidades en GiB se acerca al límite. **Recomendación: lanzar las acciones de red con `COLUMNS=1000` o similar.**
- Las líneas `remote:` las genera el servidor y git las reenvía por la banda lateral 2. Si stderr no es una terminal, git añade 8 espacios (`DUMB_SUFFIX`) en vez de `\e[K` para borrar el resto de la línea [P2]. El texto (idioma, fases) lo decide el servidor: GitHub manda inglés, pero no está garantizado.

Fases que se pueden ver: `remote: Enumerating/Counting/Compressing objects`, `Receiving objects`, `Resolving deltas`, `Unpacking objects` (en vez de los dos anteriores cuando llegan menos de `fetch.unpackLimit` objetos, 100 por defecto [P8]), `Checking objects`, `Checking connectivity`, `Updating files` (checkout del clon), y en push `Enumerating/Counting/Compressing/Writing objects` + `remote: Resolving deltas`. Los títulos llevan `_()` en el código, así que sin `LC_ALL=C` saldrían traducidos. Ramal ya lo fija en `git.rs`.

### Alternativas descartadas

- **`GIT_TRACE2_EVENT`:** medido con un clon. Solo emite `region_enter` (categoría `progress`, `label` = título de la fase), `data` con `total_objects` / `total_bytes` y `region_leave` al terminar la fase [P1]. No hay porcentajes intermedios, y sin `--progress` no emite nada de esto. Sirve para saber en qué fase se está, no para una barra. Además obliga a leer un segundo canal (fichero o *named pipe*).
- **`push --porcelain`:** cambia el informe final por ref (`*\trefs/heads/master:refs/heads/master\t[new branch]`, a stdout, con `Done` al final) [P4]. Es útil para saber qué refs se aceptaron, pero no tiene nada que ver con el progreso.
- **`fetch --porcelain`** (git 2.41+ [P11]) tampoco da progreso y queda por encima de la versión mínima (2.31).

### Parser propuesto

Leer stderr en bloques y cortar en `\r` o `\n`. Para cada trozo:

1. Quitar el prefijo `remote: ` (y marcarlo como fase remota) y los espacios finales.
2. Encajar `^(?P<fase>[^:]+):\s+(?P<pct>\d+)% \((?P<cur>\d+)/(?P<total>\d+)\)(?P<resto>.*)$`. `resto` puede traer `, X MiB | Y MiB/s` y/o `, done.`.
3. Si es un trozo que empieza por dos espacios y viene tras un `Fase:` suelto, pertenece a esa fase (solo si no se fija `COLUMNS`).
4. Todo lo demás (`Cloning into`, `From https://...`, líneas de refs, `hint:`, errores) es texto para el log de la acción.

Conviene reducir los eventos (un evento como mucho cada ~100 ms o por cambio de porcentaje) antes de pasarlos a la UI.

## Cancelación en Windows

### Árbol de procesos

Un `git clone` de `git/git`, a los 6 s:

```
6000  git.exe (C:\Program Files\Git\cmd\git.exe, el lanzador)
└─ 5056  git.exe clone --progress ...            (mingw64\bin\git.exe)
   ├─ 14156 git.exe remote-https origin ...
   │  └─ 13044 git-remote-https.exe origin ...
   └─ 5360  git.exe index-pack --stdin -v --fix-thin ...
```

Además, según el caso: `git pack-objects` (push), `ssh.exe` (remotos SSH), `git credential-manager` y su ventana `git-credential-manager-ui.exe` (HTTPS con GCM), `git rev-list` y `git maintenance run --auto` (al final del fetch, por defecto; se puede quitar con `--no-auto-maintenance` [P3]).

### Qué pasa con `Child::kill`

`std::process::Child::kill` termina solo ese proceso (`TerminateProcess`) [R2]. Medido:

1. **Matando el lanzador (6000):** el git real y sus hijos siguieron vivos. El clon habría terminado sin que Ramal lo supiera.
2. **Matando el git real (5056):** `git-remote-https` e `index-pack` murieron solos al romperse sus tuberías. Pero eso es casualidad, no una garantía: en el push, matar `git push` dejó vivo a `git pack-objects`, que terminó de enviar el pack y **el servidor actualizó la ref** (ver [push](#push)).

Además, `TerminateProcess` no ejecuta los manejadores `atexit` ni de señales con los que git borra sus `.lock` y ficheros temporales [P9], así que todo lo que quede a medias se queda en disco.

### Job Objects

Lo que dice Microsoft [W1][W2][W3]:

- Un proceso asignado a un job hace que sus hijos creados con `CreateProcess` entren en el mismo job, salvo que el job permita *breakaway* (`JOB_OBJECT_LIMIT_BREAKAWAY_OK` / `SILENT_BREAKAWAY_OK`). Sin esos límites, el job abarca el árbol entero.
- `TerminateJobObject` termina todos los procesos del job (y de sus jobs anidados).
- `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` termina todos los procesos al cerrarse el último *handle* del job, así que si Ramal se cae no quedan gits huérfanos.
- Desde Windows 8 los jobs se pueden anidar, así que funciona aunque Ramal ya esté dentro de un job (por ejemplo, lanzado desde un terminal o un IDE que use uno).

**Carrera al asignar:** si se lanza el proceso y luego se mete en el job, el lanzador `cmd\git.exe` puede haber creado ya el git real, que se quedaría fuera. Hay que crearlo con `CREATE_SUSPENDED`, asignarlo y reanudarlo. `std` no expone el *handle* del hilo principal para hacer `ResumeThread`. La alternativa de crear el proceso ya dentro del job (`PROC_THREAD_ATTRIBUTE_JOB_LIST` vía `CommandExt::raw_attribute`) es inestable (`windows_process_extensions_raw_attribute`, #114854) [R1].

### Crates

| Crate | Versión | Estado | Notas |
|---|---|---|---|
| `process-wrap` | 11.1.0 (9-12-2026) | Activo (watchexec); 6 versiones desde agosto | API `std` (feature `std`, sin tokio) y `tokio1` aparte. Envoltorios `JobObject`, `KillOnDrop` y `CreationFlags`. Crea el proceso con `CREATE_SUSPENDED`, lo asigna y lo reanuda con `NtResumeProcess`. `start_kill()` llama a `TerminateJobObject`, y `wait()` espera a que el job quede vacío (puerto de finalización). Licencia Apache-2.0 o MIT, MSRV 1.88. Depende de `windows` 0.101 [C1][C2]. |
| `command-group` | 5.0.1 (nov. 2023) | **Abandonado.** El README dice que su sucesor es `process-wrap` y que no habrá más trabajo [C3]. | — |
| `win32job` | 2.1.0 (10-11-2026) | Mantenido, de bajo ritmo | API segura de jobs (límites, `assign_process`, `kill_on_job_close`). No crea procesos, así que la carrera queda de parte de Ramal, y reanudar un proceso suspendido requiere `unsafe`. Depende de `windows` ^0.62, la misma que gpui [C4]. |
| `windows` / `windows-sys` a pelo | 0.101 / 0.62 en el lock | — | Exige `unsafe`, que el workspace prohíbe (`unsafe_code = "forbid"`). Habría que hacer una excepción en un módulo. |

Probado con `process-wrap` 11.1.0 (`features = ["std", "job-object", "creation-flags", "kill-on-drop"]`, programa en el apéndice), lanzando `cmd\git.exe` con `CREATE_NO_WINDOW`:

- El progreso se lee en vivo por el `stderr` del hijo: primera línea a 1,9 s y 232 líneas en 8 s de fetch de git/git.
- `start_kill()` + `wait()` tarda 2–3 ms, y después **no queda ningún proceso git** (comprobado con `Win32_Process`).
- El código de salida es 1 (el que pasa `start_kill` a `TerminateJobObject`). Ramal debe distinguir «cancelado» por su propia marca, no por el código.

Un efecto a tener en cuenta: `wait()` de `process-wrap` espera a que se vacíe el job, no solo al proceso principal. Si git dejara algo en segundo plano (p. ej. `git maintenance run --auto`), la acción no acabaría hasta que eso termine. En la prueba no pasó: el mantenimiento corre en primer plano dentro del propio fetch.

No hay cancelación «amable» útil en Windows: git no lee nada por stdin para pararse, y `GenerateConsoleCtrlEvent` exige consola compartida, que `CREATE_NO_WINDOW` no da. La cancelación es siempre forzosa, así que lo que importa es qué queda en disco.

## Estado tras cancelar

### Fetch

Probado sobre un repo vacío con `origin` = `github.com/git/git`, cancelando con el job:

| Momento | Refs | `FETCH_HEAD` | Residuo |
|---|---|---|---|
| «Receiving objects 21 %» (8 s) | sin cambios (0) | creado, 0 bytes | `objects/pack/tmp_pack_kj0IX8` (40 MB) |
| Primera línea de «Resolving deltas» (ripgrep) | sin cambios (0) | — | `objects/pack/tmp_pack_haimZX` (6,3 MB, el pack ya entero) |

- `git count-objects -v` avisa: `warning: garbage found: .git/objects/pack/tmp_pack_...` y `garbage: 1`. `git prune` borra los `tmp_*` con más antigüedad que `--expire` (`gc.pruneExpire`, 2 semanas por defecto) [P6][P10]. Probado con `prune --expire=now`.
- El siguiente fetch funciona sin hacer nada: vuelve a descargar todo, porque el pack a medias no se aprovecha.
- **`.lock` huérfano:** si el job muere mientras git escribe las refs (ventana muy corta, al final), puede quedar `refs/remotes/origin/x.lock` o `packed-refs.lock`. Simulado creando el lock a mano: el siguiente `git fetch` imprime «cannot lock ref 'refs/remotes/origin/master': Unable to create '...master.lock': File exists» y una explicación, sale con código 1 y **sí actualiza las demás refs** (tags, por ejemplo). Con `git fetch --atomic` sale con 254 y no actualiza ninguna. Al quitar el lock, el siguiente fetch va bien. `--atomic` está en git desde la 2.31 [P7], la versión mínima de Ramal.
- Fases y riesgo: durante la negociación, «Receiving objects» y «Resolving deltas», cancelar solo deja `tmp_pack_*`. El riesgo de `.lock` está en la actualización de refs y en `git maintenance run --auto`, que van después de «Resolving deltas» y no tienen línea de progreso propia.

### Clone

Matar un clon deja el directorio a medias (`.git` + `tmp_pack_*`). git solo lo borra cuando falla por sí mismo, no cuando lo matan. Ramal tendría que borrar el directorio que creó, si el clon entra en el alcance.

### Pull

`git pull` = `git fetch` + `git merge` o `git rebase` en el mismo proceso. Cancelar en la parte de fetch equivale a cancelar un fetch. Cancelar en la de merge/rebase puede dejar `index.lock`, `MERGE_HEAD` o un `rebase-merge/` a medias. Con un `index.lock` huérfano, `git merge` sale con 128 y «fatal: Unable to create '.../index.lock': File exists.» (probado). Opción natural: que Ramal haga el pull como dos acciones encadenadas (`fetch` cancelable y luego `merge --ff-only`/`merge`/`rebase` sin cancelar), como ya hace `start_all`.

### Push

Probado con un repo *bare* local por `file://` (el `git daemon` de Git for Windows se cuelga al aceptar conexiones, `unable to set SO_KEEPALIVE`, y no sirvió como servidor externo):

| Qué se mata | Momento | Ref remota |
|---|---|---|
| Solo el `git push` (sin job) | primera línea «Writing objects 0 %» | **actualizada** |
| Solo el `git push` (sin job) | «Writing objects 100 %» | **actualizada** |
| El job entero (cliente y, en local, también `receive-pack`) | «Writing objects 0 %» | sin cambios, sin residuos en el *bare* |

En git 2.39, `send-pack` lanza `git pack-objects` como proceso aparte que escribe el pack directamente en la conexión [P5]. Por eso, matando solo al padre, el pack llegó entero y el servidor completó la actualización. Con un servidor real, `receive-pack` no está en el job de Ramal:

- Si se corta antes de que el pack salga entero, el servidor recibe un pack truncado, lo descarta (cuarentena de `receive-pack`) y no toca refs.
- Si el pack ya salió entero, el servidor actualiza las refs aunque el cliente haya muerto. El cliente nunca recibe el informe.

No hay forma de saber desde el cliente en cuál de los dos casos se está, y la ventana entre «Writing objects 100 %» y el informe incluye los hooks del servidor, que pueden tardar. **Un push cancelado tiene que tratarse como resultado desconocido** y verificarse refrescando las refs remotas. `push --atomic` hace que el servidor aplique todas las refs o ninguna, pero no resuelve esto [P4].

## Encaje con la cola de acciones

Hoy (`actions.rs` + `Repo::run_action` en `ramal-git/src/action.rs`): un hilo `ramal-action` ejecuta las acciones en serie con `Command::output()`, junta stdout+stderr en un `String`, silencia el watcher mientras tanto y llama a `done` al terminar. No hay progreso ni cancelación, y `.output()` no daría progreso aunque se pasara `--progress`, porque solo devuelve stderr al acabar.

Lo que haría falta, sin decidir la UI:

- **En `ramal-git`:** un `Git::spawn_tracked` (nombre provisional) que lance el comando con `process-wrap` (`JobObject` + `KillOnDrop` + `CreationFlags(CREATE_NO_WINDOW)`), con `--progress` y `COLUMNS` fijados, y que devuelva un handle con `cancel()` y un lector de stderr que emita `Progress { remote: bool, phase, percent, current, total }` o `Line(String)`. Las acciones de red (`PushTag` hoy; `Fetch`, `Push` y `Pull` más adelante) irían por ahí, y el resto puede seguir con `.output()`.
- **En `ActionQueue`:** `start`/`start_all` reciben además un `progress: impl Fn(Progress) + Send` y devuelven un `CancelHandle` (o `Arc<AtomicBool>` + el job). Cancelar marca la acción como cancelada, mata el job y deja que el hilo siga su camino normal: `unmute`, `busy = false`, `done(Err(Cancelled))`. En una secuencia de `start_all`, cancelar detiene también las acciones siguientes.
- **Refresco siempre**, también tras cancelar o fallar: un fetch cancelado puede haber actualizado algunas refs (sin `--atomic`) y un push cancelado puede haber llegado al servidor.
- **Comprobaciones de limpieza** que la UI puede usar o no: al fallar con «Unable to create '…\.lock': File exists», el mensaje de git ya explica qué pasa. Ramal podría detectar el patrón y ofrecer borrar el lock si no hay ningún git vivo en el job (y no lo habrá, porque el job está vacío). Los `tmp_pack_*` no necesitan nada: los recoge `gc`.
- **Flags a valorar** para las acciones de red: `fetch --atomic` (sin refs a medias), `-c maintenance.autoDetach=false -c gc.autoDetach=false` (en macOS/Linux el mantenimiento automático se separa del grupo; ver [macOS](#macos)), `--no-auto-maintenance` (quita del camino cancelable un `git maintenance` que puede tardar y tomar locks; a cambio el usuario pierde el mantenimiento automático tras el fetch) y `--progress` siempre.

## macOS

Alcance: macOS 13+ en Apple Silicon. **No hay Mac ni CI de macOS**, así que todo esto sale de fuentes primarias (código de git, de `process-wrap`, de OpenSSH y de XNU, y documentación de Rust y Apple). Lo que es Unix genérico se midió en Linux (WSL2, Ubuntu 22.04, git 2.34.1) con el script del [apéndice](#apéndice-prueba-de-grupos-de-procesos-en-linux). Cada punto lleva su nivel de confianza; **nada de esta sección está verificado en un Mac**.

### Resumen macOS

| Tema | Conclusión | Confianza |
|---|---|---|
| `/usr/bin/git` | Es un *shim* de Xcode CLT que hace `exec` del git real (mismo PID), no un lanzador con hijo como `cmd\git.exe` | Media (fuente: reimplementación de Darling, no código de Apple) |
| Matar el árbol | `process_group(0)` + `killpg`. Todos los hijos de git se quedan en el grupo, salvo los que se separan a propósito | Alta (código de git, medido en Linux) |
| Se escapan del grupo | `git gc --auto` / `git maintenance run --auto --detach` (hacen `setsid`) y el *master* de SSH con `ControlPersist` | Alta (código, medido en Linux el de gc) |
| Crate | `process-wrap` 11.1 con `ProcessGroup` en Unix y `JobObject` en Windows: misma API, sin `unsafe` en Ramal | Alta (código del crate); sin compilar para macOS |
| Cancelación amable | `SIGTERM` al grupo: git borra sus `.lock`. `SIGKILL` los deja | Alta (código de git, medido en Linux) |
| Si Ramal se cae | No hay `KILL_ON_JOB_CLOSE`. Con `--progress`, git muere por `SIGPIPE` al escribir el siguiente progreso (≤ ~1 s) | Media-alta (medido en Linux) |
| Progreso, `COLUMNS`, pipes | Igual que en Windows | Alta |
| Restos | `tmp_pack_*` siempre; `.lock` solo con `SIGKILL`; push en estado desconocido igual que en Windows | Alta (medido en Linux) |

### `/usr/bin/git` y el *shim* de Xcode

`/usr/bin/git` no es git: es un *stub* que, a través de `libxcselect` (`xcselect_invoke_xcrun`), busca la herramienta en el *developer dir* activo (`xcode-select -p`, normalmente `/Library/Developer/CommandLineTools`) y la ejecuta. Sin las CLT instaladas abre el diálogo de instalación (por eso `locate.rs` marca `requires_xcode_tools`).

Apple no publica el código de `libxcselect`. La reimplementación de Darling (que imita el comportamiento observable) termina con `execv(buf, argv2)` sobre la ruta resuelta, y solo imprime un error si `execv` falla [M1]. Si Apple hace lo mismo, el proceso que devuelve `spawn` **es** el git real tras el `exec`: mismo PID, sin lanzador vivo. Es la diferencia importante con `cmd\git.exe` en Windows, donde matar el PID devuelto dejaba el fetch corriendo.

Aun así da igual para el diseño: el grupo de procesos se fija **antes** del `exec` y se hereda a través de `exec` y `fork` [M2], así que tanto si el *shim* hace `exec` como si lanzara un hijo, todo queda en el grupo. Y `Child::kill` seguiría sin bastar, porque git tiene sus propios hijos (abajo). Confianza media en el `exec`; el diseño no depende de ello.

Notas de entorno (sin verificar en un Mac):

- **Versión de git de Apple.** Las CLT traen un git propio («Apple Git-NNN»). Xcode 26 trae la corrección de CVE-2025-48384 [M14], pero Apple no publica el número de versión. En Xcode 16 era de la rama 2.39 (de memoria, sin fuente primaria). En cualquier caso cumple el mínimo de Ramal (2.31).
- **PATH de una app lanzada desde Finder.** launchd da a las apps un `PATH` mínimo (`/usr/bin:/bin:/usr/sbin:/sbin`), sin `/opt/homebrew/bin`. Como `locate.rs` recorre el `PATH` **antes** que `/opt/homebrew/bin/git`, una Ramal lanzada desde el Dock elegiría `/usr/bin/git` aunque haya un git de Homebrew más nuevo. No afecta a la cancelación, pero conviene revisarlo cuando se retome macOS.
- **Credenciales.** El gitconfig de sistema de las CLT configura `credential.helper=osxkeychain`. `git-credential-osxkeychain` es hijo de git y entra en el grupo. El diálogo del llavero lo pinta un proceso del sistema (`SecurityAgent`), fuera del grupo: cancelar mataría a git, pero quizá no cierre el diálogo. Confianza baja.

### Matar el árbol: grupos de procesos

El equivalente Unix del Job Object es el **grupo de procesos**:

- `std::os::unix::process::CommandExt::process_group(0)` (estable desde Rust 1.64) hace que el hijo sea líder de un grupo nuevo con PGID = su PID. Es «equivalente a `setpgid` en el hijo» y se aplica antes del `exec` [M3], así que **no hay la carrera de Windows** (no hace falta crear el proceso suspendido). Es API segura, sin `unsafe`.
- Los hijos heredan el grupo a través de `fork` y `exec`. `run-command.c` de git (lo que usa para lanzar `remote-https`, `index-pack`, `pack-objects`, `ssh`, `credential-*`, hooks…) no llama ni a `setpgid` ni a `setsid` [M7], así que todos se quedan.
- `killpg(pgid, sig)` manda la señal a todo el grupo. **`std` no la tiene en estable:** `Child::kill` solo manda `SIGKILL` al PID, y `ChildExt::send_signal`, `send_process_group_signal` y `kill_process_group` siguen en *nightly* (`unix_send_signal` #141975, `unix_kill_process_group` #156537) [M4]. Hace falta un crate (`nix::sys::signal::killpg` es segura) o `process-wrap`.

Medido en Linux (fetch de `git/git` por HTTPS, script en el apéndice), justo antes de cancelar:

```
  PID  PPID  PGID   SID  ARGS
 1117  1116  1117  1111  git -C .../pd fetch --progress origin
 1118  1117  1117  1111  git remote-https origin https://github.com/git/git.git
 1119  1118  1117  1111  git-remote-https origin https://github.com/git/git.git
 1131  1117  1117  1111  git index-pack --stdin -v --fix-thin --keep=fetch-pack ...
```

Todo el árbol en el grupo 1117. Con `killpg(SIGTERM)` o `killpg(SIGKILL)`, a los 0,5 s no quedaba ningún git.

**Lo que se escapa del grupo** (porque se separa a propósito con `setsid`, que crea sesión y grupo nuevos):

1. **El mantenimiento automático.** Al final de `fetch` (y de `pull`, `merge`, `commit`…) git lanza `git maintenance run --auto`. En git ≥ 2.47 se lanza con `--detach` salvo que `maintenance.autoDetach` (o, si no está, `gc.autoDetach`) sea `false` [M7][M8]; en versiones anteriores, el `git gc --auto` que lanza el mantenimiento se separa él mismo con `gc.autoDetach` (por defecto `true`) [M9]. En ambos casos usa `daemonize()`: `fork`, el padre sale y el hijo hace `setsid()` [M6]. En Windows `daemonize()` devuelve `ENOSYS` (`NO_POSIX_GOODIES`), y por eso allí el mantenimiento corría en primer plano dentro del job. Medido en Linux con `gc.auto=5` y 40.000 objetos sueltos:

   ```
     PID  PPID  PGID   SID  ARGS              (fetch lanzado con PGID 642)
     654   544   654   654  git gc --auto --no-quiet
     655   654   654   654  git repack -d -l --no-write-bitmap-index
     656   655   654   654  git pack-objects ... --all --reflog --indexed-objects ...
   ```

   El fetch ya había terminado (código 0) y el `gc` seguía, en su propia sesión y fuera del alcance de `killpg`. Tiene sus propios locks (`gc.pid`, y `packed-refs.lock` durante `pack-refs`), así que la siguiente acción de Ramal podría chocar con él. **Recomendación (también vale en Windows): lanzar las acciones de red con `-c maintenance.autoDetach=false -c gc.autoDetach=false`**, para que el mantenimiento corra en primer plano, dentro del grupo/job, cancelable y cubierto por la espera de la acción. La alternativa es `--no-auto-maintenance`, que lo quita del todo.
2. **El *master* de SSH con `ControlPersist`.** Si el usuario tiene `ControlMaster`/`ControlPersist` en `~/.ssh/config`, la primera conexión deja un *master* en segundo plano: `control_persist_detach()` hace `fork` y luego `daemon(1, 1)`, que también hace `setsid` [M12]. Es lo que pide el usuario (reutilizar la conexión) y no tiene locks de git; basta con saber que existe.

### `process-wrap` en Unix: un solo crate para las dos plataformas

En `process-wrap` 11.1.0 [C1][M5]:

- `ProcessGroup::leader()` llama en `pre_spawn` a `command.process_group(0)` (la API estable de `std`, nada de `pre_exec`).
- `start_kill()` hace `killpg(pgid, SIGKILL)`. `signal(sig)` (solo `#[cfg(unix)]`, en el *trait* `ChildWrapper`) hace `killpg(pgid, sig)` con cualquier señal, por ejemplo `SIGTERM`.
- `wait()` espera al líder y luego hace `waitpid(-pgid)` hasta `ECHILD` para recoger zombis. Ojo: eso solo recoge hijos **directos** de Ramal; los nietos que sobrevivan pasan a `launchd`. A diferencia del Job Object, `wait()` no garantiza que el grupo esté vacío, así que tras `SIGTERM` conviene mandar `SIGKILL` igualmente (o comprobar que ya no queda nadie).
- `KillOnDrop` funciona igual en Unix: al soltar el hijo llama a `kill()` → `killpg(SIGKILL)` + `wait()`.
- El `unsafe` (`waitpid` con estado crudo) está dentro del crate. En Unix depende de `nix` 0.32 (no de `windows`), así que el coste de dependencias de macOS es pequeño.

Con eso la parte de Ramal queda con una sola API y `cfg` solo al construir:

```rust
let mut w = CommandWrap::from(cmd);
#[cfg(windows)]
w.wrap(CreationFlags(CREATE_NO_WINDOW)).wrap(JobObject);
#[cfg(unix)]
w.wrap(ProcessGroup::leader());
w.wrap(KillOnDrop);
let mut child = w.spawn()?;
// cancelar:
#[cfg(unix)]
{
    let _ = child.signal(15); // SIGTERM (15 en macOS y Linux); o nix::sys::signal::Signal::SIGTERM
    // esperar ~1-2 s con try_wait() y, si sigue vivo...
}
child.start_kill()?; // TerminateJobObject / killpg(SIGKILL)
child.wait()?;
```

Sin `unsafe` en Ramal, con las *features* `std`, `job-object`, `creation-flags`, `process-group` y `kill-on-drop`. **Sin compilar para macOS** (no hay *target* ni CI); el código del crate es el mismo que en Linux, donde se usa en watchexec.

### Señales y restos en disco

En Unix hay cancelación amable, que en Windows no había: git registra con `sigchain_push_common` un manejador para `SIGINT`, `SIGHUP`, `SIGTERM`, `SIGQUIT` y `SIGPIPE` que borra sus *tempfiles* y `.lock` antes de morir [M10]. `SIGKILL` no se puede atrapar. Medido en Linux con un `git commit -a` parado en un hook `pre-commit` (que tiene `index.lock` cogido):

| Señal al grupo | `index.lock` después |
|---|---|
| `SIGTERM` | borrado |
| `SIGKILL` | **queda** (el siguiente comando falla con «File exists», como en Windows) |

En cambio, el `tmp_pack_*` de `index-pack` **queda con las dos señales** (medido: 35 MB tras `SIGTERM` y tras `SIGKILL` en «Receiving objects 20 %»; refs sin tocar, `garbage: 1`). `index-pack` lo crea con `odb_mkstemp`, que no lo registra como *tempfile* [M11]. Lo recoge `gc`/`prune` igual que en Windows.

**Recomendación:** cancelar con `SIGTERM` al grupo, esperar un poco (1–2 s) y `SIGKILL` si queda alguien. Así se reduce el riesgo de `.lock` huérfanos que en Windows solo se podía mitigar con `fetch --atomic`. Lo demás de [Estado tras cancelar](#estado-tras-cancelar) se aplica igual: fetch seguro con `tmp_pack_*` de basura, clone deja el directorio a medias, pull mejor partido en dos y **push en estado desconocido** (el servidor decide igual, sea cual sea el sistema del cliente).

### Si Ramal se cae

No hay `KILL_ON_JOB_CLOSE`. Linux tiene `PR_SET_PDEATHSIG`, pero macOS no, y `process-wrap` no usa ninguno; `KillOnDrop` solo actúa si se ejecuta el `Drop`, no si Ramal aborta o lo matan. Lo que salva en la práctica es la tubería: medido en Linux matando con `SIGKILL` al proceso padre a mitad de fetch, **en menos de 3 s no quedaba ningún git** y el `tmp_pack_*` se había quedado en 21 MB (no siguió descargando). git muere con `SIGPIPE` al escribir el siguiente progreso en un stderr sin lector, y el temporizador de progreso escribe al menos cada segundo [P1]. Esto depende de que la acción lleve `--progress` y stderr en un pipe; un comando silencioso seguiría hasta acabar. Confianza media-alta para macOS (misma semántica POSIX de `SIGPIPE`).

### Progreso, `COLUMNS` y pipes

- **Formato:** `progress.c` y `sideband.c` son el mismo código en todas las plataformas [P1][P2]; el temporizador es `setitimer`/`SIGALRM` nativo en Unix (en Windows es una emulación). Se esperan las mismas líneas `\r`/`\n`.
- **`COLUMNS`:** `term_columns()` mira `COLUMNS` y, si no está, `ioctl(1, TIOCGWINSZ)` sobre **stdout**. Con stdout en un pipe el `ioctl` falla y usa 80 [M13]. La recomendación de fijar `COLUMNS` alto vale igual.
- **Idioma:** Ramal ya fija `LC_ALL=C`. Es posible que el git de Apple venga sin `gettext` y salga siempre en inglés; no cambia nada.
- **Pipes:** la capacidad de una tubería en XNU empieza en 16 KiB y crece hasta 64 KiB [M15]. Como en Windows, hay que vaciar stderr (y stdout, o mandarlo a `/dev/null`) en un hilo mientras corre el proceso, o git se bloquea al llenarse. Rust deja `SIGPIPE` en su valor por defecto en los hijos, así que git se comporta como en una terminal si Ramal cierra la lectura [M16].
- **`SIGALRM` y `SIGPIPE` en Ramal:** no afectan a Ramal; son del proceso git.

### Qué probar en un Mac

Con `process-wrap` y el programa del apéndice de Windows adaptado (`ProcessGroup` en vez de `JobObject`), en macOS 13+ Apple Silicon, con el git de las CLT (`/usr/bin/git`) y, aparte, con el de Homebrew:

1. **El *shim*:** lanzar `/usr/bin/git fetch` y comprobar con `ps -o pid,ppid,pgid,comm` que el PID devuelto por `spawn` es el git real (`/Library/Developer/CommandLineTools/usr/bin/git`) y no hay un proceso intermedio. Probar también `Child::kill` a pelo, para confirmar que el lanzador no deja el fetch vivo.
2. **El árbol en el grupo:** fetch de `git/git` por HTTPS y por SSH; ver que `git remote-https`, `git-remote-https`, `index-pack`, `ssh` y `git-credential-osxkeychain` tienen el mismo PGID, y que tras `killpg` no queda ninguno.
3. **`SIGTERM` frente a `SIGKILL`:** repetir la prueba del hook `pre-commit` (`index.lock`) y la del fetch cancelado (`tmp_pack_*`, refs, `FETCH_HEAD`).
4. **Mantenimiento separado:** `gc.auto=5` con muchos objetos sueltos; confirmar que el `gc` se separa sin los `-c …autoDetach=false` y que con ellos se queda en el grupo y se cancela.
5. **Ramal muerto:** matar a Ramal con `kill -9` a mitad de fetch y comprobar que git muere por `SIGPIPE`.
6. **Push cancelado** con `SIGTERM` a mitad de «Writing objects» contra un repo real: ref remota y lo que dice `ls-remote`.
7. **Llavero:** un remoto HTTPS sin credenciales guardadas; cancelar con el diálogo del llavero abierto y ver qué pasa con el diálogo.
8. **Formato de progreso** con el git de Apple: mismo `\r`, `remote:` con 8 espacios, y partición con `COLUMNS=20`.
9. **App lanzada desde Finder:** qué git elige `locate.rs` con el `PATH` de launchd.

## Riesgos y preguntas abiertas

- **Coste de dependencias:** `process-wrap` 11 trae `windows` 0.101 además de la 0.62 de gpui (más tiempo de compilación). Alternativa: `win32job` (0.62) + una excepción a `unsafe_code = "forbid"` en un módulo pequeño para `CREATE_SUSPENDED`/`ResumeThread`. Hay que decidirlo en la implementación.
- **Credenciales:** `git-credential-manager` puede abrir su propia ventana (`git-credential-manager-ui.exe`) dentro del job, y una acción parecerá colgada sin progreso mientras espera al usuario. Cancelar la cierra. Cómo se presentan las credenciales es otro ticket.
- **SSH:** no probado (no hay `sshd` local). `ssh.exe` es hijo de git y entra en el job igual. Con `GIT_TERMINAL_PROMPT=0` y stdin nulo, una pregunta de *host key* hace fallar la conexión en vez de colgarla, pero conviene comprobarlo con un remoto SSH real.
- **Push contra servidor real:** el caso «pack enviado, cliente muerto» se probó con `receive-pack` local fuera del job. Contra GitHub debería comportarse igual (la actualización ocurre en el servidor), pero no se ha medido.
- **macOS/Linux** (en pausa): ver [macOS](#macos). Todo lo de macOS está sin verificar en un Mac; la lista de pruebas a mano está en [Qué probar en un Mac](#qué-probar-en-un-mac).
- **Servidores que no son GitHub:** las líneas `remote:` pueden traer otro idioma u otras fases. El parser debe tolerar líneas que no encajen.

## Fuentes

- [P1] git `progress.c` (formato `%3u%% (%lu/%lu)%s`, `\r`, partición por `term_columns()`, temporizador de 1 s, `trace2_region_enter("progress", title)` y `total_objects`/`total_bytes`): https://github.com/git/git/blob/master/progress.c
- [P2] git `sideband.c` (`DUMB_SUFFIX "        "` cuando stderr no es terminal): https://github.com/git/git/blob/master/sideband.c
- [P3] git `Documentation/fetch-options.adoc` (`--progress`, `--atomic`, `--[no-]auto-maintenance`, `--[no-]write-fetch-head`): https://github.com/git/git/blob/master/Documentation/fetch-options.adoc
- [P4] git `Documentation/git-push.adoc` (`--progress`, `--porcelain`, `--atomic`): https://github.com/git/git/blob/master/Documentation/git-push.adoc
- [P5] git v2.39.1 `send-pack.c` (`pack_objects()` lanza `git pack-objects` con `start_command`): https://github.com/git/git/blob/v2.39.1/send-pack.c
- [P6] git `builtin/prune.c` (`remove_temporary_files`, `prune_tmp_file` para `tmp_*` más antiguos que `--expire`): https://github.com/git/git/blob/master/builtin/prune.c
- [P7] git `Documentation/RelNotes/2.31.0.adoc` («"git fetch" learns to treat ref updates atomically ... with the new "--atomic" option»): https://github.com/git/git/blob/master/Documentation/RelNotes/2.31.0.adoc
- [P8] git `Documentation/config/fetch.adoc` (`fetch.unpackLimit`): https://github.com/git/git/blob/master/Documentation/config/fetch.adoc
- [P9] git `lockfile.h` (los locks se limpian con un manejador `atexit` y uno de señales): https://github.com/git/git/blob/master/lockfile.h
- [P10] git `Documentation/config/gc.adoc` (`gc.pruneExpire`, 2 semanas): https://github.com/git/git/blob/master/Documentation/config/gc.adoc
- [P11] git `Documentation/RelNotes/2.41.0.adoc` («"git fetch" learned the "--porcelain" option»): https://github.com/git/git/blob/master/Documentation/RelNotes/2.41.0.adoc
- [W1] Microsoft, *Job Objects* (herencia del job por los hijos, *breakaway*, anidamiento): https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects
- [W2] Microsoft, `TerminateJobObject`: https://learn.microsoft.com/en-us/windows/win32/api/jobapi2/nf-jobapi2-terminatejobobject
- [W3] Microsoft, `JOBOBJECT_BASIC_LIMIT_INFORMATION` (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, `JOB_OBJECT_LIMIT_BREAKAWAY_OK`): https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-jobobject_basic_limit_information
- [C1] `process-wrap` en crates.io (11.1.0, 9-12-2026; 11.0.0 24-11; 10.0.0 24-8; features `std`, `job-object`, `kill-on-drop`, `creation-flags`): https://crates.io/crates/process-wrap · docs: https://docs.rs/process-wrap
- [C2] Código de `process-wrap` 11.1.0: `src/std/job_object.rs` (`start_kill` → `terminate`, `wait` → `wait_on_job`), `src/windows.rs` (`CREATE_SUSPENDED`, `KILL_ON_JOB_CLOSE`), `src/windows_resume.rs` (`NtResumeProcess`): https://github.com/watchexec/process-wrap
- [C3] `command-group` README («The successor of command-group is process-wrap. No further work will be done on command-group.»): https://github.com/watchexec/command-group
- [C4] `win32job` en crates.io (2.1.0, 10-11-2026; depende de `windows` ^0.62): https://crates.io/crates/win32job · https://github.com/ohadravid/win32job-rs
- [R1] Rust `std::os::windows::process::CommandExt::raw_attribute`, inestable (`windows_process_extensions_raw_attribute`, #114854): https://doc.rust-lang.org/std/os/windows/process/trait.CommandExt.html
- [R2] Rust `std::process::Child::kill`: https://doc.rust-lang.org/std/process/struct.Child.html#method.kill
- [M1] Darling (reimplementación libre de macOS), `src/xcselect/xcselect.c`: `xcselect_invoke_xcrun` resuelve la herramienta y hace `execv`. No es código de Apple: https://github.com/darlinghq/darling/blob/master/src/xcselect/xcselect.c
- [M2] POSIX `setpgid` y `fork` (el hijo hereda el grupo; `exec` lo conserva): https://pubs.opengroup.org/onlinepubs/9799919799/functions/setpgid.html · https://pubs.opengroup.org/onlinepubs/9799919799/functions/fork.html
- [M3] Rust `std::os::unix::process::CommandExt::process_group` (estable desde 1.64, «equivalent to a `setpgid` call in the child process»): https://doc.rust-lang.org/std/os/unix/process/trait.CommandExt.html#tymethod.process_group
- [M4] Rust `std::os::unix::process::ChildExt` (`send_signal`, `send_process_group_signal`: inestable `unix_send_signal` #141975; `kill_process_group`: inestable `unix_kill_process_group` #156537): https://doc.rust-lang.org/std/os/unix/process/trait.ChildExt.html
- [M5] Código de `process-wrap` 11.1.0: `src/std/process_group.rs` (`process_group(0)` en `pre_spawn`, `killpg`, `waitpid(-pgid)`), `src/std/core.rs` (`start_kill` → `SIGKILL`, `signal()` con `#[cfg(unix)]`), `src/std/kill_on_drop.rs`; `Cargo.toml` (`nix` 0.32 en Unix): https://github.com/watchexec/process-wrap
- [M6] git `setup.c`, `daemonize()` (`fork`, el padre sale, `setsid()`; `ENOSYS` con `NO_POSIX_GOODIES`): https://github.com/git/git/blob/master/setup.c
- [M7] git `run-command.c` (`start_command` sin `setpgid`/`setsid`; `prepare_auto_maintenance` añade `--detach` según `maintenance.autoDetach` / `gc.autoDetach`, `true` por defecto): https://github.com/git/git/blob/master/run-command.c
- [M8] git `Documentation/config/maintenance.adoc` (`maintenance.autoDetach`) y `Documentation/RelNotes/2.47.0.adoc` («Maintenance tasks other than "gc" now properly go background»): https://github.com/git/git/blob/master/Documentation/config/maintenance.adoc · https://github.com/git/git/blob/master/Documentation/RelNotes/2.47.0.adoc
- [M9] git v2.39.5 `builtin/gc.c` (`gc --auto` llama a `daemonize()` si `gc.autoDetach`): https://github.com/git/git/blob/v2.39.5/builtin/gc.c
- [M10] git `sigchain.c` (`sigchain_push_common`: `SIGINT`, `SIGHUP`, `SIGTERM`, `SIGQUIT`, `SIGPIPE`) y `tempfile.c` (`remove_tempfiles_on_signal`): https://github.com/git/git/blob/master/sigchain.c · https://github.com/git/git/blob/master/tempfile.c
- [M11] git `builtin/index-pack.c` (`odb_mkstemp(..., "pack/tmp_pack_XXXXXX")`, sin registrarlo como *tempfile*): https://github.com/git/git/blob/master/builtin/index-pack.c
- [M12] OpenSSH `ssh_config(5)` (`ControlPersist`: el *master* sigue «in the background») y `ssh.c` (`control_persist_detach()` → `fork` + `daemon(1, 1)`): https://github.com/openssh/openssh-portable/blob/master/ssh_config.5 · https://github.com/openssh/openssh-portable/blob/master/ssh.c
- [M13] git `pager.c`, `term_columns()` (`COLUMNS`; si no, `ioctl(1, TIOCGWINSZ)`; si no, 80): https://github.com/git/git/blob/master/pager.c
- [M14] Apple, *About the security content of Xcode 26* (sección Git, CVE-2025-48384, sin número de versión): https://support.apple.com/en-us/125117
- [M15] XNU `bsd/sys/pipe.h` (`PIPE_SIZE 16384`, `BIG_PIPE_SIZE (64*1024)`): https://github.com/apple-oss-distributions/xnu/blob/main/bsd/sys/pipe.h
- [M16] Rust `library/std/src/sys/process/unix/unix.rs` (los hijos arrancan con `SIGPIPE` en `SIG_DFL`, salvo con `-Zon-broken-pipe`): https://github.com/rust-lang/rust/blob/main/library/std/src/sys/process/unix/unix.rs
- Pruebas propias: ver los apéndices.

## Apéndice: programa de prueba

`Cargo.toml`: `process-wrap = { version = "11.1.0", default-features = false, features = ["std", "job-object", "creation-flags", "kill-on-drop"] }`.

Uso: `probe <repo> <texto que dispara la cancelación o ""> <segundos máx.> -- <argumentos de git>`. Con `NOJOB=1` lanza `mingw64\bin\git.exe` sin job y mata solo ese proceso (para reproducir el caso de `Child::kill`).

<details>
<summary>src/main.rs</summary>

```rust
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::Instant;
use process_wrap::std::*;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (repo, trigger) = (&a[1], a[2].clone());
    let secs: f64 = a[3].parse().unwrap();
    let nojob = std::env::var("NOJOB").is_ok();
    let mut cmd = Command::new(if nojob { r"C:\Program Files\Git\mingw64\bin\git.exe" } else { r"C:\Program Files\Git\cmd\git.exe" });
    cmd.arg("-C").arg(repo).args(&a[5..])
        .env("LC_ALL", "C").env("LANGUAGE", "").env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut w = CommandWrap::from(cmd);
    w.wrap(CreationFlags(0x0800_0000)); // CREATE_NO_WINDOW
    if !nojob { w.wrap(JobObject).wrap(KillOnDrop); }
    let t = Instant::now();
    let mut child = w.spawn().unwrap();
    let mut err = child.stderr().take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        let (mut buf, mut line) = ([0u8; 4096], Vec::new());
        loop {
            let n = err.read(&mut buf).unwrap_or(0);
            if n == 0 { break; }
            for &b in &buf[..n] {
                if b == b'\r' || b == b'\n' {
                    if !line.is_empty() { tx.send(String::from_utf8_lossy(&line).into_owned()).ok(); }
                    line.clear();
                } else { line.push(b); }
            }
        }
    });
    let mut last = String::new();
    loop {
        match rx.recv_timeout(std::time::Duration::from_millis(50)) {
            Ok(l) => {
                if l.split(':').next() != last.split(':').next() {
                    println!("{:7.3}s first: {}", t.elapsed().as_secs_f64(), l.trim_end());
                }
                last = l.clone();
                if !trigger.is_empty() && l.contains(&trigger) { println!("TRIGGER: {l}"); break; }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(_) => {}
        }
        if t.elapsed().as_secs_f64() > secs { println!("TIMEOUT last: {last}"); break; }
        if let Ok(Some(s)) = child.try_wait() { println!("exited {s:?}"); break; }
    }
    let k = Instant::now();
    child.start_kill().ok();
    println!("killed: {:?} in {:?}", child.wait(), k.elapsed());
}
```

</details>

Comprobaciones tras cada prueba: `Get-CimInstance Win32_Process` filtrando por `git` (procesos vivos), `find .git -newer .git/config` (ficheros nuevos), `git count-objects -v` (basura) y `git for-each-ref` (refs).

## Apéndice: prueba de grupos de procesos en Linux

Para las mediciones Unix de la sección [macOS](#macos), en WSL2 (Ubuntu 22.04, kernel 5.15, git 2.34.1, Python 3.10). Es Python porque en WSL no había Rust: `preexec_fn=os.setpgrp` equivale a `process_group(0)` y `os.killpg` a `ProcessGroupChild::signal`.

Uso: `python3 -u pgprobe.py <repo> <texto que dispara o ""> <segundos máx.> <SIGTERM|SIGKILL|PARENTDIE> -- <argumentos de git>`. `PARENTDIE` mata con `SIGKILL` al proceso que lanzó git (simula que Ramal se cae) y mira qué queda a los 3 y 13 s. Ojo con el disparador: el porcentaje ocupa 3 caracteres, así que `"Receiving objects:  1"` dispara entre el 10 y el 19 %.

Pruebas hechas: fetch de `https://github.com/git/git.git` en un repo vacío, cancelado con `SIGTERM` y con `SIGKILL`; `git commit -a -m b` con un hook `pre-commit` que hace `sleep 30` (tiene `index.lock` cogido), cancelado a los 1,5 s con cada señal; fetch de un remoto local en un repo con `gc.auto=5` y 40.000 blobs sueltos (`hash-object -w --stdin-paths`); y `PARENTDIE` durante el fetch de `git/git`.

<details>
<summary>pgprobe.py</summary>

```python
#!/usr/bin/env python3
# Uso: pgprobe.py <repo> <trigger|""> <segundos> <SIGTERM|SIGKILL|PARENTDIE> -- git args...
# Lanza git en un grupo de procesos nuevo (como process_group(0)), lee stderr
# partiendo por \r y \n, y al ver el trigger manda la señal al grupo (killpg).
import os, sys, signal, subprocess, time

repo, trigger, secs, mode = sys.argv[1], sys.argv[2], float(sys.argv[3]), sys.argv[4]
args = sys.argv[6:]
env = dict(os.environ, LC_ALL="C", LANGUAGE="", GIT_TERMINAL_PROMPT="0", COLUMNS="1000")


def ps(tag):
    out = subprocess.run(["ps", "-eo", "pid,ppid,pgid,sid,stat,args"], capture_output=True, text=True).stdout
    rows = [l for l in out.splitlines()[1:] if "git" in l or "ssh" in l]
    rows = [l for l in rows if "pgprobe" not in l and " ps " not in l]
    print(f"--- {tag}")
    for l in rows:
        print("   ", l)


if mode == "PARENTDIE":
    # Un hijo intermedio hace de "Ramal": lanza git y muere con SIGKILL al ver el trigger.
    pid = os.fork()
    if pid:
        os.waitpid(pid, 0)
        time.sleep(3)
        ps("3 s después de morir el padre")
        time.sleep(10)
        ps("13 s después de morir el padre")
        sys.exit(0)

p = subprocess.Popen(["git", "-C", repo] + args, stdin=subprocess.DEVNULL,
                     stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env,
                     preexec_fn=os.setpgrp)
pgid = os.getpgid(p.pid)
print(f"pid={p.pid} pgid={pgid}")
t0 = time.time(); buf = b""; last = ""; fired = False
os.set_blocking(p.stderr.fileno(), False)
while True:
    try:
        chunk = p.stderr.read(4096)
    except BlockingIOError:
        chunk = None
    if chunk == b"" and p.poll() is not None:
        break
    if chunk:
        buf += chunk
        while True:
            i = min([x for x in (buf.find(b"\r"), buf.find(b"\n")) if x >= 0], default=-1)
            if i < 0:
                break
            line, buf = buf[:i].decode(errors="replace"), buf[i + 1:]
            if line and line.split(":")[0] != last.split(":")[0]:
                print(f"{time.time()-t0:7.3f}s {line.rstrip()}")
            if line:
                last = line
            if trigger and trigger in line and not fired:
                fired = True
                break
    if fired or time.time() - t0 > secs:
        break
    time.sleep(0.01)

if not fired and p.poll() is not None:
    print("terminó solo:", p.returncode)
    ps("al terminar")
    sys.exit(0)
print("DISPARO en:", last.rstrip())
ps("antes de la señal")
if mode == "PARENTDIE":
    os.kill(os.getpid(), signal.SIGKILL)
sig = signal.SIGTERM if mode == "SIGTERM" else signal.SIGKILL
k = time.time()
os.killpg(pgid, sig)
rc = p.wait()
print(f"señal {sig.name} al grupo; código {rc} en {(time.time()-k)*1000:.0f} ms")
time.sleep(0.5)
ps("0,5 s después")
```

</details>
