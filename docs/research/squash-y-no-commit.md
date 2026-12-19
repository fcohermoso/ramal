# Squash, No Commit y Record Origin en git

Ticket: #82 (mapa #80). Bloquea a #87 y #95. Fecha de corte: 18 de diciembre de 2026.
Probado en Windows 11 con git 2.39.1.windows.1 (Git Bash, `LC_ALL=C`, `core.autocrlf=false`, `GIT_EDITOR=true` salvo donde se dice), en repos temporales fuera del repo. El código de git citado es el de la etiqueta `v2.39.1` [G1]-[G8]. El del Git Graph original es el de `mhutchie/vscode-git-graph` en el commit `d7f43f4` (rama `develop`) [O1]-[O3].

## Pregunta

¿Qué estado deja git con `merge --squash`, `merge --no-commit`, `cherry-pick --no-commit` (de uno y de varios commits), `cherry-pick -x` y `pull --squash`? Qué ficheros quedan en `.git`, qué mensaje propone git, cómo lo detectaría la barra de *operación en curso* (`Repo::operation()`), qué pasa con conflictos, qué hacen `--abort`, `--continue` o un `commit` a mano después, y qué hace el Git Graph original.

## Resumen

**Hechos (medidos o leídos en el código):**

- **`merge --no-commit` es un merge parado normal.** Deja `MERGE_HEAD`, `MERGE_MSG` (`Merge branch 'topic'`), `MERGE_MODE` y `AUTO_MERGE`, con o sin conflictos. `merge --continue` crea el commit de merge con dos padres y `merge --abort` lo deshace. `Repo::operation()` ya lo detecta como Merge y la barra funciona tal cual (sin conflictos, Continuar está activo desde el principio).
- **Pero `--no-commit` no para un fast-forward.** Si el merge puede avanzar, git avanza la rama y no deja nada que confirmar; la documentación lo dice y lo he medido. Para parar siempre hay que añadir `--no-ff` [G7]. El original no lo hace: con No Commit y la casilla de `--no-ff` desmarcada, avanza.
- **`merge --squash` no es una operación en curso para git.** No escribe `MERGE_HEAD` (lo dice la documentación [G7]). Deja el índice con el resultado, `SQUASH_MSG` ("Squashed commit of the following:" + el `git log` de cada commit traído) y HEAD sin mover. `merge --abort` y `merge --continue` fallan con "MERGE_HEAD missing". Se termina con `git commit` (usa `SQUASH_MSG`; el commit tiene **un solo padre**) y se deshace con `git reset --merge`. Con conflictos se añade `MERGE_MSG` con solo `# Conflicts:`, todavía sin `MERGE_HEAD`. **Hoy `Repo::operation()` no ve nada en ninguno de los dos casos.**
- **`SQUASH_MSG` es frágil.** Lo borran `commit`, `reset` (cualquier modo), `checkout`, `stash` y hasta un `merge` posterior que falla. En `checkout` y en el `merge` fallido **los cambios siguen en el índice** sin `SQUASH_MSG`. Con `merge.ff=false` en la configuración, `merge --squash` falla ("options '--squash' and '--no-ff.' cannot be used together") salvo que se pase `--ff` explícito.
- **`cherry-pick -n` de un commit no deja ninguna marca de operación.** Ni `CHERRY_PICK_HEAD` ni `sequencer/`: solo `MERGE_MSG` (el mensaje del commit) y `AUTO_MERGE`, también con conflictos. `cherry-pick --abort` y `--continue` fallan con "no cherry-pick or revert in progress". Un `git commit` posterior usa `MERGE_MSG`, pero **el autor pasa a ser quien confirma**, no el del commit original. Se deshace con `git reset --merge`.
- **`cherry-pick -n` de varios commits:** si no hay conflictos, no queda `sequencer/` y `MERGE_MSG` tiene **solo el mensaje del último**. Si se para en un conflicto, queda `sequencer/` (con `opts` = `no-commit = true`) y `MERGE_MSG`, sin `CHERRY_PICK_HEAD`. En ese estado **`--continue` falla siempre** mientras el índice difiera de HEAD [G2] (es decir, siempre, porque lleva los picks anteriores). Hay que hacer `commit` a mano y luego `--continue`. **`--skip` tira los picks anteriores del índice** (hace `reset --merge` a HEAD). `--abort` vuelve bien al HEAD de partida. Ramal hoy lo ve como cherry-pick pero con el paso mal ("1 de 2" cuando va por el 2 de 3) y unos botones Continuar y Saltar que fallan o pierden trabajo.
- **`-x` no cambia el estado,** solo el mensaje: añade una línea en blanco y `(cherry picked from commit <hash completo>)`. Con conflictos la línea **ya está en `MERGE_MSG`**, así que Continuar con `GIT_EDITOR=true` la conserva. Esto contradice la documentación ("only for cherry picks without conflicts" [G8]). También funciona con `-m` y con `-n` (en `MERGE_MSG`). Si el commit ya traía una línea igual, se acumulan.
- **`pull --squash` = fetch + `merge --squash FETCH_HEAD`**, con el mismo estado y el mismo `SQUASH_MSG`. Con `pull.rebase=true`, **`git pull --squash` ignora `--squash` y hace rebase** (medido). Con `pull.ff=only` falla si no puede avanzar. El Pull de Ramal no usa `git pull` (fetch + `MergeUpstream`), así que no le afecta `pull.rebase`.
- **El Git Graph original no detecta ningún estado** (no lee `MERGE_HEAD` ni `SQUASH_MSG`). Merge y Pull con Squash y sin No Commit lanzan, si el merge sale bien, un `git commit` automático cuando hay cambios en el índice, con `-m "Merge branch 'topic'"` (por defecto) o `--no-edit` (`SQUASH_MSG`, opción "Git SQUASH_MSG"). Con conflictos, con No Commit o con cherry-pick `-n`, deja el estado de git y el usuario sigue desde el panel de control de código de VS Code [O1][O2][O3].
- `AUTO_MERGE` **no sirve de señal**: sigue ahí tras un cherry-pick normal terminado y no aparece en un squash por fast-forward. `ORIG_HEAD` tampoco (queda tras casi todo).

**Recomendaciones para Ramal** (ver [Recomendaciones](#recomendaciones-para-ramal)):

- Ampliar `Repo::operation()` con dos tipos nuevos detectados por fichero: **Squash** (`SQUASH_MSG` sin `MERGE_HEAD`) y **cambios aplicados sin commit** (`MERGE_MSG` sin `MERGE_HEAD`, `CHERRY_PICK_HEAD`, `REVERT_HEAD`, `sequencer/` ni `SQUASH_MSG`). En los dos, Continuar = `git commit --no-edit` y Abortar = `git reset --merge`, sin Saltar. Que solo cuenten si el índice difiere de HEAD (o hay conflictos); si no, son restos.
- Squash sin No Commit: si sale limpio, confirmar en el acto (como el original). No Commit en merge: forzar `--no-ff`. Pasar siempre `--ff` junto a `--squash`.
- No lanzar nunca `cherry-pick -n` de varios commits. Si aparece uno de fuera (`sequencer/opts` con `no-commit = true`), dejar solo Abortar.

## Detalle por caso

Notación de los estados: ficheros en `.git` tras el comando (`ORIG_HEAD` aparte, que queda casi siempre). "UU" y "A" son entradas de `git status --porcelain`.

### `merge --squash`

| Caso | Salida de git | `.git` | Índice / HEAD |
|---|---|---|---|
| Limpio, ramas divergentes | `Squash commit -- not updating HEAD` / `Automatic merge went well; stopped before committing as requested`, código 0 | `SQUASH_MSG`, `AUTO_MERGE` | resultado en el índice; HEAD igual |
| Limpio, fast-forward posible | `Updating a..b` / `Fast-forward` / `Squash commit -- not updating HEAD`, código 0 | `SQUASH_MSG` (sin `AUTO_MERGE`) | cambios en el índice; HEAD **no** avanza |
| Ya al día | `Already up to date. (nothing to squash)`, código 0 | nada | nada |
| Con conflicto | `CONFLICT (content)...` / `Squash commit -- not updating HEAD` / `Automatic merge failed; fix conflicts and then commit the result.`, código 1 | `SQUASH_MSG`, `MERGE_MSG`, `AUTO_MERGE` | "A" + "UU" |
| Con `--no-ff`, o con `merge.ff=false` en la config | `fatal: options '--squash' and '--no-ff.' cannot be used together`, código 128 | nada | nada |
| `merge.ff=false` + `--squash --ff` | como "Limpio" | `SQUASH_MSG` | — |
| `--squash --ff-only` | igual que sin `--squash` si puede avanzar; si no, `fatal: Not possible to fast-forward, aborting.` | — | — |
| `--squash --no-commit` | igual que `--squash` (squash ya implica no confirmar [G1] `merge.c:1414-1425`) | — | — |

`SQUASH_MSG` (limpio) lo escribe `squash_message()` [G1] `merge.c:410-444`:

```
Squashed commit of the following:

commit 500cf4245e92dbdcf2dbc2bbff39d3663635b593
Author: T <t@t>
Date:   Fri Dec 18 20:05:44 2026 +0100

    topic two

commit 0ee825aa9bfc83ae35648b6273ec0bc859b0637d
...
```

Con conflicto, `MERGE_MSG` contiene solo una línea en blanco y `# Conflicts:` / `#	c`. `git commit` concatena `SQUASH_MSG` + `MERGE_MSG` [G3] `commit.c:819-845` (medido con `GIT_EDITOR=cat`), y las líneas `#` se quitan al limpiar el mensaje.

`git status` **no dice nada** de un squash pendiente (no hay "You are still merging"): solo "Changes to be committed" y, con conflictos, "Unmerged paths".

Después:

| Comando | Resultado |
|---|---|
| `merge --abort` | `fatal: There is no merge to abort (MERGE_HEAD missing).` (128) [G1] `merge.c:1342` |
| `merge --continue` | `fatal: There is no merge in progress (MERGE_HEAD missing).` (128) [G1] `merge.c:1377` |
| `commit` con conflictos sin resolver | `error: Committing is not possible because you have unmerged files.` (128) |
| `commit --no-edit` | commit con **un padre** y el mensaje de `SQUASH_MSG`; borra `SQUASH_MSG`, `MERGE_MSG` y `AUTO_MERGE` [G3] `commit.c:1843-1848` |
| `commit -m "..."` | el mensaje dado; también borra `SQUASH_MSG` |
| `reset --merge` | vuelve a HEAD (también con conflictos) y borra todo el estado [G4] `branch.c:813-818` |
| `reset` (mixed) | borra `SQUASH_MSG`; los ficheros nuevos quedan como no seguidos |
| `checkout -b otra` | **borra `SQUASH_MSG` y deja los cambios en el índice** |
| `stash` | guarda los cambios y borra `SQUASH_MSG` |
| otro `merge` (que falla por los cambios del índice) | **borra `SQUASH_MSG`** y deja los cambios en el índice |
| `cherry-pick` normal | falla: "your local changes would be overwritten by cherry-pick" |
| `cherry-pick -n` | funciona (con `-n` el índice no tiene que coincidir con HEAD [G8]) y se suma al squash |

### `merge --no-commit`

| Caso | `.git` | Notas |
|---|---|---|
| Limpio, divergente | `MERGE_HEAD`, `MERGE_MSG`, `MERGE_MODE`, `AUTO_MERGE` | `MERGE_MSG` = `Merge branch 'topic'`. `git status`: "All conflicts fixed but you are still merging." |
| Fast-forward posible | nada | **avanza la rama** y termina (código 0) [G7] |
| Fast-forward posible + `--no-ff` | como "Limpio" | para antes de confirmar |
| Con conflicto | igual que un merge con conflicto | `MERGE_MSG` = `Merge branch 'conf'` + `# Conflicts:` |
| HEAD separado | igual | `MERGE_MSG` = `Merge branch 'topic' into HEAD` (lo entiende `parse_merge_msg`) |

Después: `merge --continue` (o `commit --no-edit`, o `commit -m`) crea el commit de merge con dos padres; `merge --abort` vuelve a HEAD. Es exactamente el estado que la v0.2 ya maneja.

### `cherry-pick -n` de un commit

| Caso | `.git` | Índice |
|---|---|---|
| Limpio | `MERGE_MSG` (= mensaje del commit), `AUTO_MERGE` | cambios en el índice |
| Con conflicto | `MERGE_MSG` (mensaje + `# Conflicts:`), `AUTO_MERGE` | "UU" |

**No hay `CHERRY_PICK_HEAD`**: `do_pick_commit` solo lo escribe si `!opts->no_commit` [G2] `sequencer.c:2328-2339`. Como `rollback_single_pick` exige `CHERRY_PICK_HEAD` o `REVERT_HEAD` [G2] `sequencer.c:3204-3207`, `cherry-pick --abort` y `--continue` fallan con `error: no cherry-pick or revert in progress` (128), con y sin conflictos. Con conflicto, `git status` tampoco habla de cherry-pick: solo "Unmerged paths".

Después: `git commit --no-edit` usa `MERGE_MSG` y lo borra. **El autor es quien confirma**: medido, el commit original de `Orig` queda como de `T`, mientras que un cherry-pick normal conserva `Orig` (el autor sale de `CHERRY_PICK_HEAD`, que aquí no existe). `git reset --merge` deshace todo, también con conflictos.

Comparación: **`revert -n` sí escribe `REVERT_HEAD`**, incluso sin conflictos [G2] `sequencer.c:2340-2343` (medido: `MERGE_MSG` + `REVERT_HEAD`). Ramal hoy lo enseñaría como revert parado. Ramal no lanza `revert -n`, así que solo pasa si se empezó fuera.

### `cherry-pick -n` de varios commits

Probado con `cherry-pick -n topic~1 conf~1 topic` (el segundo choca):

- **Sin conflictos** (`-n A B`): no queda `sequencer/`; `.git` = `MERGE_MSG` + `AUTO_MERGE`, y `MERGE_MSG` tiene **solo el mensaje del último commit**.
- **Con conflicto en el segundo:** `.git` = `sequencer/`, `MERGE_MSG` y `AUTO_MERGE`, sin `CHERRY_PICK_HEAD`. El primero queda en el índice ("A b") y el segundo con conflicto ("UU c"). `git status` dice "Cherry-pick currently in progress" y sugiere `--continue`, `--skip` y `--abort`. `sequencer/`:

  ```
  head, abort-safety: <HEAD de partida>
  opts:  [options]
         	no-commit = true
  todo:  pick e4031ae conf change
         pick 374f954 topic two
  ```

- **`--continue` tras resolver y hacer `add`:** falla con `error: your local changes would be overwritten by cherry-pick.` (128). `sequencer_continue` exige que el índice coincida con HEAD [G2] `sequencer.c:5097-5100`, y con `-n` nunca coincide. La misma comprobación sigue en `master` de git (`sequencer.c:5668`).
- **`commit` a mano y luego `--continue`:** el commit sale con el mensaje del commit que chocó (`MERGE_MSG`). `--continue` aplica el resto con `-n`, borra `sequencer/` y deja otra vez `MERGE_MSG` + cambios en el índice, que es el estado de "un commit con `-n`".
- **`--skip`:** hace `reset --merge` a HEAD [G2] `sequencer.c:3214-3220`, así que **pierde los picks anteriores** del índice. Medido: tras saltar `conf change`, `topic one` desaparece y `topic two` choca por eso (modify/delete).
- **`--abort`:** vuelve a `sequencer/head` y deja el árbol limpio. Funciona bien.

Qué haría hoy `Repo::operation()`: entra en la rama `sequencer.is_dir()` y lo enseña como CherryPick sin sujeto. `commits_since(sequencer/head)` da 0 porque `-n` no crea commits, así que el paso sale "1 de 2" cuando va por el 2 de 3. Continuar falla, y Saltar pierde trabajo sin avisar.

### `cherry-pick -x` (Record Origin)

| Caso | Mensaje |
|---|---|
| Limpio | `topic one` + línea en blanco + `(cherry picked from commit 18346736bceaecdcbbad135cff96f105f8fe10b9)` |
| Con conflicto | la misma línea ya está en `MERGE_MSG`, antes de `# Conflicts:`; tras `--continue` el commit la lleva |
| `-x -n` | la línea va en `MERGE_MSG` |
| `-x -m 1` (merge) | igual, con el hash del merge |
| `-x` de un commit que ya la tenía | se añade otra línea justo debajo, sin línea en blanco (son *trailers*) |

El estado de `.git` es el mismo que sin `-x` (`CHERRY_PICK_HEAD` + `MERGE_MSG` con conflictos; nada más que `AUTO_MERGE` sin ellos). La documentación de 2.39 dice que la línea se añade "only for cherry picks without conflicts" [G8]. **Lo medido la contradice**: `do_pick_commit` añade la línea (`cherry_picked_prefix`, [G2] `sequencer.c:44` y `2259`) al mensaje y lo escribe en `MERGE_MSG` (`2309-2316`) tanto si el merge sale limpio como si choca, así que Continuar con el mensaje de git la conserva.

### `pull --squash`

`git pull --squash origin topic` hace `fetch` (escribe `FETCH_HEAD`) y `merge --squash FETCH_HEAD`, con el mismo estado y `SQUASH_MSG` que `merge --squash` (limpio, con conflicto y con fast-forward posible: los tres medidos). Particularidades de `git pull`:

- **`pull.rebase=true` gana:** `git -c pull.rebase=true pull --squash` hace un rebase normal y no deja `SQUASH_MSG` (medido).
- `pull.ff=only`: `fatal: Not possible to fast-forward, aborting.` si las ramas divergen.

El Pull de Ramal no es `git pull` sino `FetchUpstream` + `MergeUpstream` (`crates/ramal-git/src/sync.rs`, `action.rs`), así que el Squash es `merge --squash <ref de seguimiento>`. Así ignora `pull.rebase`, como el resto del Pull de Ramal. Con `--squash`, `PullFf::NoFf` (`--no-ff`) haría fallar a git (ver arriba).

### Qué hace el Git Graph original

- **Merge** [O1] `dataSource.ts:977-995`: `merge <obj>`, más `--squash` **o** (`else if`) `--no-ff`, más `--no-commit` y `-S` si se piden. Si git termina bien (`mergeStatus === null`) **y** Squash **y no** No Commit, llama a `commitSquashIfStagedChangesExist`.
- **Pull** [O1] `dataSource.ts:936-951`: `git pull <remoto> <rama>` con `--squash` **o** `--no-ff`; si termina bien con Squash, lo mismo. No tiene No Commit.
- **`commitSquashIfStagedChangesExist`** [O1] `dataSource.ts:1747-1767`: si `areStagedChanges` (hay algo en el índice), `git commit [-S]` con `-m "Merge branch 'topic'"` (`'Merge ' + actionOn.toLowerCase() + ' \'' + obj + '\''`: branch, remote-tracking branch o commit) si `squashMessageFormat` es Default, o `--no-edit` (usa `SQUASH_MSG`) si es "Git SQUASH_MSG" [O3] (`dialog.merge.squashMessageFormat`, `dialog.pullBranch.squashMessageFormat`). Si no hay nada en el índice, no hace nada.
- **Cherry-pick** [O1] `dataSource.ts:1062-1078`: `cherry-pick [--no-commit] [-x] [-S] [-m n] <hash>`. No hace nada después. Solo de un commit.
- **Diálogos** [O2]: cherry-pick con "Record Origin" y "No Commit" (`main.ts:1148-1157`; textos: "Record that this commit was the origin of the cherry pick by appending a line…" y "Cherry picked changes will be staged but not committed, so that you can select and commit specific parts of this commit."); merge con "Create a new commit even if fast-forward is possible", "Squash Commits" y "No Commit" (`main.ts:1681-1682`); pull con No fast-forward y Squash Commits (`main.ts:1280`). Valores por defecto en [O3] (`dialog.merge.noFastForward` = true, el resto false).
- **No detecta estados:** ni `dataSource.ts` ni `main.ts` mencionan `MERGE_HEAD`, `CHERRY_PICK_HEAD` ni `SQUASH_MSG`. Con conflicto, el error de git sale en un diálogo y la fila de cambios sin confirmar muestra lo que hay; el usuario confirma o aborta en VS Code.
- Consecuencias: un Squash con conflicto en el original se queda en el estado de `SQUASH_MSG` + `MERGE_MSG` sin aviso. Con No Commit y fast-forward posible (y `--no-ff` desmarcado) la rama avanza sin parar.

## Recomendaciones para Ramal

Son propuestas para los tickets de decisión (#87, #95); los hechos de arriba no dependen de ellas.

### Detección en `Repo::operation()`

Orden propuesto, de más a menos específico. Las cuatro primeras son las de hoy; el rebase (Fase 2) iría delante.

1. `CHERRY_PICK_HEAD` → CherryPick (como hoy).
2. `REVERT_HEAD` → Revert (como hoy; incluye un `revert -n` de fuera).
3. `MERGE_HEAD` → Merge (como hoy; cubre **`merge --no-commit`** sin cambios).
4. `sequencer/` → CherryPick/Revert (como hoy), **pero leyendo `sequencer/opts`**: si tiene `no-commit = true`, marcarlo (p. ej. `Operation { no_commit: true }`). Entonces Continuar y Saltar quedan desactivados ("Haz commit de los cambios y continúa en la terminal", o solo Abortar) y sin "n de m", porque `commits_since` no vale aquí.
5. **Nuevo: `SQUASH_MSG`** (sin `MERGE_HEAD`) → **Squash**. Sujeto: Ramal no lo puede sacar de `SQUASH_MSG` (lista commits, no la rama). Si se lanzó desde Ramal, puede guardarlo en memoria; si no, texto genérico ("Squash pendiente de confirmar"). Conflictos: los de `git status`, como hoy.
6. **Nuevo: `MERGE_MSG` sin ninguno de los anteriores** → **cambios aplicados sin commit** (cherry-pick `-n` de fuera o de Ramal). Sujeto: la primera línea de `MERGE_MSG`.

Para 5 y 6, que solo cuenten **si el índice difiere de HEAD o hay conflictos** (`git diff --cached --quiet` o el `status` que ya se lee). Si no, son restos: un usuario que hizo `restore --staged` de todo deja un `SQUASH_MSG` que git usaría en el siguiente `commit` sin avisar. En ese caso no se muestra la barra; opcionalmente, una limpieza discreta.

`AUTO_MERGE` y `ORIG_HEAD` no sirven para detectar nada. El vigilante (`crates/ramal-core/src/watch.rs`, `is_operation_file`) tendría que añadir `SQUASH_MSG` y `MERGE_MSG`.

### Botones por tipo

| Tipo | Continuar | Saltar | Abortar |
|---|---|---|---|
| Merge (`--no-commit` incluido) | `merge --continue` (como hoy) | no | `merge --abort` |
| Squash | `commit --no-edit` (mensaje de git: `SQUASH_MSG` + conflictos limpiados) | no | `reset --merge` |
| Cambios sin commit (cherry-pick `-n`) | `commit --no-edit` (mensaje del commit, **autor = el usuario**) | no | `reset --merge` |
| Secuencia con `no-commit = true` | no | no (pierde los picks anteriores) | `cherry-pick --abort` |

`reset --merge` deshace el índice entero, también lo que hubiera antes de la operación. Se puede, porque git (salvo `cherry-pick -n`) no deja lanzar merge ni cherry-pick con cambios en el índice, pero la confirmación de Abortar debería decirlo. Los bloqueos de la historia 35 del PRD 01 (no checkout, reset, stash… mientras dure) protegen además `SQUASH_MSG`, que `checkout` y `stash` borran sin perder los cambios.

### Lanzamiento

- **Squash (merge y pull):** `merge --squash --ff <obj>`. El `--ff` explícito evita el fallo con `merge.ff=false` y no cambia nada más; nunca con `--no-ff`. Sin No Commit, si git termina con 0 **y hay algo en el índice**, `git commit` en el acto, como el original. Si no hay nada ("nothing to squash", o el resultado ya estaba en HEAD), no se confirma. El mensaje (corto tipo "Merge branch 'topic'" del original o `SQUASH_MSG` de git) es decisión de #87/#95; `SQUASH_MSG` puede ser muy largo con muchos commits. Con conflictos, o con No Commit, queda el estado Squash y la barra.
- **No Commit en merge:** añadir `--no-ff` siempre (o forzar la casilla de `--no-ff` marcada y desactivada), porque si no, un fast-forward no se para. La barra de Merge sirve tal cual.
- **No Commit en cherry-pick:** `cherry-pick -n <commit>` de un solo commit (Ramal solo lanza de uno). Advertir en el tooltip que al confirmar el autor será el usuario.
- **Record Origin:** `-x`, sin nada más. Continuar ya conserva la línea.
- **Pull con Squash:** `FetchUpstream` + `MergeUpstream { squash: true }` → `merge --squash --ff <tracking>`, ignorando `pull.ff` (con `pull.ff=false`, el `--no-ff` haría fallar el squash; con `only`, `--ff-only --squash` es válido pero no aporta nada).

## Riesgos y preguntas abiertas

- Probado solo con git 2.39.1. La comprobación de índice limpio en `sequencer_continue` sigue igual en `master`. No he revisado si versiones posteriores escriben `CHERRY_PICK_HEAD` con `-n`, pero `do_pick_commit` en `master` mantiene la condición `!opts->no_commit` (`sequencer.c:2545`).
- El sujeto de la barra de Squash empezado fuera de Ramal no se puede saber.
- Por qué un `merge` fallido borra `SQUASH_MSG`: medido, no localizado en el código.

## Fuentes

- [G1] git v2.39.1 `builtin/merge.c` (`finish_up_to_date`, `squash_message` y escritura de `SQUASH_MSG` líneas 398-444; `--abort`/`--continue` sin `MERGE_HEAD` 1342 y 1377; incompatibilidad `--squash` con `--no-ff`/`--commit` 1414-1425): https://github.com/git/git/blob/v2.39.1/builtin/merge.c
- [G2] git v2.39.1 `sequencer.c` (`cherry_picked_prefix` 44; `CHERRY_PICK_HEAD` solo sin `no_commit`, `REVERT_HEAD` con `no_commit` 2328-2343; `rollback_single_pick`/`skip_single_pick` 3200-3221; `sequencer_continue` y `index_differs_from` 5057-5117): https://github.com/git/git/blob/v2.39.1/sequencer.c y https://github.com/git/git/blob/master/sequencer.c
- [G3] git v2.39.1 `builtin/commit.c` (`SQUASH_MSG` + `MERGE_MSG` como mensaje 819-845; borrado tras confirmar 1843-1848): https://github.com/git/git/blob/v2.39.1/builtin/commit.c
- [G4] git v2.39.1 `branch.c` (`remove_merge_branch_state`, `remove_branch_state` borra `SQUASH_MSG` 803-818): https://github.com/git/git/blob/v2.39.1/branch.c
- [G7] git v2.39.1 `Documentation/merge-options.txt` (`--no-commit`: "fast-forward updates do not create a merge commit … use --no-ff with --no-commit"; `--squash`: "do not actually make a commit, move the HEAD, or record $GIT_DIR/MERGE_HEAD"): https://github.com/git/git/blob/v2.39.1/Documentation/merge-options.txt
- [G8] git v2.39.1 `Documentation/git-cherry-pick.txt` (`-x`: "This is done only for cherry picks without conflicts"; `-n`: "your index does not have to match the HEAD commit"): https://github.com/git/git/blob/v2.39.1/Documentation/git-cherry-pick.txt
- [O1] Git Graph `src/dataSource.ts` (`pullBranch`, `merge`, `cherrypickCommit`, `commitSquashIfStagedChangesExist`): https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/src/dataSource.ts
- [O2] Git Graph `web/main.ts` (diálogos de cherry-pick, merge y pull): https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/web/main.ts
- [O3] Git Graph `package.json` (`git-graph.dialog.*` y `squashMessageFormat`) y `src/types.ts` (`SquashMessageFormat`): https://github.com/mhutchie/vscode-git-graph/blob/d7f43f429a9e024e896bac9fc65fdc530935c812/package.json
- [E] Experimentos propios: scripts en Git Bash sobre repos temporales con `main`, una rama `topic` limpia (2 commits, autor `Orig`) y una rama `conf` que choca con `main` en un fichero. Cada caso anota la salida de git, el código de salida, los ficheros de `.git` (`MERGE_HEAD`, `MERGE_MSG`, `MERGE_MODE`, `SQUASH_MSG`, `CHERRY_PICK_HEAD`, `REVERT_HEAD`, `sequencer/`, `AUTO_MERGE`, `ORIG_HEAD`) y `git status`. `pull --squash` contra un clon local.
