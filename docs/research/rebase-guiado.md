# Rebase guiado por git: editores, estado y opciones

Ticket: #81 (mapa #80). Bloquea a #86 y #95. Fecha de corte: 18 de diciembre de 2026.
Probado en Windows 11 Pro (10.0.26300) con git 2.39.1.windows.1 (`C:\Program Files\Git\cmd\git.exe`, el que elige `locate.rs`). El código fuente citado es git `v2.39.1` [G0]. Para saber desde qué versión existe algo se compararon los ficheros de git en las etiquetas `v2.28.0`, `v2.29.0`, `v2.31.0` y `v2.32.0`. No se probó con git 2.31 (el mínimo de Ramal, `MIN_GIT_VERSION`).

Los experimentos usan un editor falso (`ed itor.exe`, con espacio en la ruta) que guarda en un log su `argv`, su directorio, las variables `GIT_*`, el fichero que recibe y todo `.git/rebase-merge`, y después sustituye el fichero por una respuesta preparada. Es en la práctica un prototipo de `ramal --rebase-todo`. Ver el [apéndice](#apéndice-cómo-se-probó).

En este documento, **Hecho** es algo que se comprobó en la máquina o que dice el código o la documentación de git, con su fuente. **Recomendación** es una propuesta para Ramal.

## Pregunta

¿Cómo se comporta git en un `rebase -i` guiado por `GIT_SEQUENCE_EDITOR` y `GIT_EDITOR` (el modo `ramal --rebase-todo` decidido en #15)? Orden y fichero de cada llamada al editor con reword, squash, fixup y edit, y cómo saber para qué commit es cada mensaje, también después de una parada. Qué hay en `.git/rebase-merge` y en qué se diferencia de `rebase-apply`. Qué hacen `--continue`, `--skip`, `--abort` y "Editar mensaje". Ignore Date en el rebase normal y en el interactivo. Cómo se hace un Drop y cuándo se puede. Cómo poner la orden del editor en Windows y qué versión mínima de git hace falta.

## Resumen

**Hechos:**

- **Cómo lanza git el editor.** Primero lee `GIT_SEQUENCE_EDITOR`, luego `sequence.editor` y, si no hay ninguno, usa el de `GIT_EDITOR`. Para los mensajes el orden es `GIT_EDITOR`, `core.editor`, `VISUAL` (si la terminal no es *dumb*), `EDITOR` y por último `vi` [G1]. Git añade como **último argumento** la ruta absoluta del fichero, con barras `/` (`C:/…/.git/rebase-merge/git-rebase-todo` o `C:/…/.git/COMMIT_EDITMSG`). El editor arranca en la raíz del árbol de trabajo y sin `GIT_DIR`. El valor especial `:` no lanza nada [G1].
- **El valor es una orden de shell.** Si contiene un espacio, una barra invertida, comillas o cualquier carácter de `|&;<>()$`\"' *?[#~=%`, git la ejecuta con `sh -c '<valor> "$@"'` [G2]. En Windows es el `sh` de Git for Windows, que se encuentra aunque el `PATH` de Ramal solo tenga `System32`, porque `cmd\git.exe` añade `usr\bin` (comprobado). Una ruta de Windows **sin comillas falla** (`C:UsersfcoheAppData…: No such file`), **aunque no tenga espacios**, porque `sh` se come las `\`. Con comillas simples funciona siempre, también con espacios, tildes y un apóstrofo escapado como `'\''` (comprobado).
- **Sin `GIT_EDITOR`, Ramal se puede colgar.** Git for Windows pone `TERM=cygwin` si falta [G3]. Sin `core.editor`, abre entonces `vim.exe` en la consola oculta y se queda esperando para siempre (comprobado al quitar `GIT_EDITOR` y `TERM`: `git commit --amend -e` → `vim.exe`, matado a mano). **Cualquier** orden de rebase que pueda hacer commit tiene que llevar `GIT_EDITOR`, también `--continue` y `--skip`.
- **Cuándo llama git al editor de mensajes en un `rebase -i` sin paradas:** una vez por cada `reword` y una vez al **final de cada grupo** que tenga al menos un `squash`. Un grupo que solo tiene `fixup` no lo abre. `pick` y `edit` tampoco. En un `edit`, git hace el commit y se detiene **después**.
- **Después de una parada (conflicto o `edit` con cambios en el índice), `rebase --continue` abre siempre el editor**: `commit_staged_changes` hace el commit con `EDIT_MSG` [G4], también para un `pick` y también en un rebase **no interactivo** (comprobado en los dos casos). La única excepción es el último fixup de un grupo sin ningún squash, que solo limpia el mensaje. Si el conflicto está a mitad de un grupo con squash, el editor se abre **dos veces**: al continuar y al cerrar el grupo. Un `--skip` del último squash de un grupo también lo abre. El número de llamadas al editor depende, por tanto, de los conflictos.
- **Para qué commit es cada mensaje:** en cada llamada, la **última línea de `rebase-merge/done`** es la orden que se está aplicando (`reword <sha completo> …`, el último `squash`/`fixup` del grupo o el `pick` que se paró). `GIT_REFLOG_ACTION` lo confirma: `rebase (reword)`, `rebase (squash)`, `rebase (fixup)` o `rebase (continue)`. `current-fixups` lista el grupo en curso. `msgnum` **no** sirve como clave: cuenta órdenes, no mensajes.
- **Si el editor del mensaje termina con error, el reword se pierde sin aviso:** git hace el commit con el mensaje original y se para como si fuera un `edit` (`amend` = HEAD). `--continue` sigue adelante sin volver a preguntar (comprobado). Si falla el editor de la lista, el rebase no empieza (`There was a problem with the editor…`, código 1, sin `rebase-merge`).
- **Estado en `.git/rebase-merge`** (la variante `merge` es la de todos los rebases desde git 2.26, interactivos o no [G9]): `head-name` (rama o `detached HEAD`), `onto`, `orig-head`, `msgnum` (n), `end` (m, cuenta también los `drop`), `done`, `git-rebase-todo`, `stopped-sha` (commit original donde se paró), `amend` (solo en un `edit` o un squash/fixup pendiente: el HEAD que `--continue` enmendará), `message`, `author-script`, `message-squash`, `message-fixup` y `current-fixups`. Además están `.git/REBASE_HEAD` y `.git/MERGE_MSG` [G5]. El fichero `interactive` existe **siempre**, también sin `-i` [G6], así que no sirve para saber si el rebase era interactivo.
- **`rebase-apply`** es del backend antiguo (`rebase --apply`) y de `git am`. Se distinguen porque el primero tiene el fichero `rebasing` y `git am` tiene `applying` [G7]. El paso es `next`/`last` y el commit original está en `original-commit`.
- **`--continue`** se niega si quedan cambios sin añadir al índice. **`--skip`** hace `reset --hard` y sigue con el siguiente. **`--abort`** vuelve a `orig-head` y a `head-name` y borra el directorio [G8]. Todo comprobado.
- **Ignore Date** = `--reset-author-date` (sinónimo oculto `--ignore-date`). Pone la fecha actual como fecha de autor e **implica `--force-rebase`** [G8][D1]. Con `-i` funciona **desde git 2.29**: hasta 2.28 la documentación la daba por incompatible con `--interactive` [D2]. Comprobado con `-i`, con reword incluido: **reescribe todos los commits del rango**, también los que sin la opción git habría reutilizado tal cual (mismo hash), y los que ya cuelgan de la base.
- **Drop** se puede hacer con `drop` en la lista o con `git rebase --onto X^ X`. Los dos funcionan, pero **`--onto` aplana los merges sin avisar**: un merge posterior a X desaparece (comprobado). Un commit raíz solo se puede quitar con `rebase -i --root`. Si es el único commit de la rama, git deja la rama en un commit vacío sin mensaje (comprobado).
- **Versiones:** con el mínimo actual de Ramal (2.31) funciona todo lo necesario. `fixup -C` necesita **2.32** [D3], `--update-refs` 2.38 y `rebase.updateRefs` 2.38.

**Recomendaciones:**

- **Escribir los mensajes antes de lanzar, en commits y no a través del editor.** Para cada reword, y para el primer commit de cada grupo de squash, Ramal crea con `git commit-tree` un commit con el mismo árbol, padre y autor y el mensaje nuevo, y lo pone en la lista como `pick <nuevo>` seguido de `fixup` para el resto del grupo. Así la lista solo usa `pick`, `fixup`, `edit` y `drop`, y **git nunca pide un mensaje durante el rebase**, salvo en la parada que se continúa. El mensaje se queda tal cual, también con líneas que empiezan por `#`, el autor y la fecha se conservan y funciona con git 2.31 (comprobado, con conflictos en medio). El modo auxiliar `ramal --rebase-todo` solo hace falta como `GIT_SEQUENCE_EDITOR`. Esto cambia un detalle de #15 (los mensajes ya no los entrega `GIT_EDITOR`). Ver la [alternativa al editor](#alternativa-mensajes-escritos-antes-con-commit-tree).
- **Fijar el entorno de cada orden de rebase:** `GIT_SEQUENCE_EDITOR='<ramal.exe>' --rebase-todo '<plan>'` (comillas simples y `'\''` para el apóstrofo) solo al lanzar, y `GIT_EDITOR=:` en todas (lanzar, continuar, saltar). Añadir `-c core.commentChar=auto -c rebase.updateRefs=false -c rebase.missingCommitsCheck=ignore -c rebase.autoSquash=false`, escribir los `drop` explícitos y usar `--no-autosquash`.
- **"Editar mensaje" al continuar:** si hay cambios en el índice (conflicto, o un `edit` con cambios), poner `GIT_EDITOR='<ramal.exe>' --rebase-todo --message '<fichero>'` con `-c commit.cleanup=whitespace`. Si no hay nada en el índice (un `edit` sin cambios), primero `git commit --amend --only -F <fichero>` y después `--continue`. No hacer `git commit -F` en una parada por conflicto: pone como autor al usuario actual y la fecha de hoy (comprobado).
- **Barra de operación en curso:** `Rebase msgnum/end` desde `rebase-merge`. Paso: `stopped-sha` y la última línea de `done`. Rama: `head-name`. `rebase-apply` + `rebasing` → rebase antiguo (paso `next`/`last`). `rebase-apply` + `applying` → `git am` (fuera de alcance; mostrarlo como "am" o no mostrarlo).
- **Drop = la misma vía que el rebase interactivo** (una lista que deja todo como está salvo un `drop`), con base `X^` o `--root`. Solo se permite si X es antepasado de HEAD, no es un merge, no hay merges en `X..HEAD`, no hay operación en curso y X no es el único commit. Ignore Date no se aplica al Drop.

## Cómo lanza Ramal git hoy

`command_for` (`crates/ramal-git/src/git.rs`) pone `LC_ALL=C`, `GIT_TERMINAL_PROMPT=0`, stdin a `null` y `CREATE_NO_WINDOW`. `Action::command` (`crates/ramal-git/src/action.rs`) solo añade `GIT_EDITOR=true` en `Continue`. `Repo::operation` (`crates/ramal-git/src/operation.rs`) reconoce `MERGE_HEAD`, `CHERRY_PICK_HEAD`, `REVERT_HEAD` y `sequencer/`, pero todavía no `rebase-merge` ni `rebase-apply`. `crates/ramal/src/main.rs` despacha `--askpass` antes de abrir la ventana. `--rebase-todo` iría en el mismo sitio.

`GIT_EDITOR=true` funciona porque `true` no tiene caracteres especiales y git lo ejecuta directamente desde el `PATH` que pone el lanzador. Con `:` git ni siquiera crea un proceso [G1]. **Recomendación:** cambiarlo a `:` y ponerlo también en `Skip` (un `--skip` puede hacer commit, ver más abajo) y en cualquier rebase.

## 1. Cómo y cuándo llama git a cada editor

### Selección y forma de la llamada

`git_sequence_editor()` mira `GIT_SEQUENCE_EDITOR`, luego `sequence.editor` y luego `git_editor()`. `git_editor()` mira `GIT_EDITOR`, `core.editor`, `VISUAL` (si `TERM` no es `dumb`), `EDITOR` y por último `vi` [G1]. `launch_specified_editor` monta `argv = [editor, realpath(fichero)]` con `use_shell = 1`. Si el editor devuelve algo distinto de 0, falla con `There was a problem with the editor '…'` [G1].

`prepare_shell_cmd` solo pasa por `sh -c` si `argv[0]` contiene algún carácter de `|&;<>()$`\"' \t\n*?[#~=%`. En ese caso ejecuta `sh -c '<argv0> "$@"' <argv0> <fichero>` [G2]. Por eso la orden puede llevar argumentos propios (`--rebase-todo`) y el fichero llega siempre el último.

Lo que vio el editor falso (comprobado):

```
argv: ["C:\…\tool dir\ed itor.exe", "--rebase-todo", "C:/…/exp1/.git/rebase-merge/git-rebase-todo"]
cwd: "C:\…\exp1"                       (raíz del árbol de trabajo)
env: GIT_EXEC_PATH, GIT_PREFIX="", GIT_CHERRY_PICK_HELP, GIT_EDITOR, GIT_SEQUENCE_EDITOR
     y en las llamadas de mensaje además GIT_AUTHOR_NAME/EMAIL/DATE,
     GIT_INDEX_FILE=".git/index", GIT_REFLOG_ACTION="rebase (reword)"
```

No hay `GIT_DIR`. **Recomendación:** que el modo auxiliar saque el directorio de git **de la ruta que recibe** (el padre de `rebase-merge/` o de `COMMIT_EDITMSG`) en vez de buscar `.git`, porque en un worktree enlazado `.git` es un fichero. Esto se dedujo del código y no se probó en un worktree.

### Orden de las llamadas sin paradas

Lista `pick A; reword B; squash C; fixup D; edit E` (experimento `exp1`):

| Llamada | Fichero | `GIT_REFLOG_ACTION` | Última línea de `done` | Contenido inicial |
|---|---|---|---|---|
| 1 | `rebase-merge/git-rebase-todo` | (ninguna) | (no existe) | la lista generada + ayuda comentada |
| 2 | `COMMIT_EDITMSG` | `rebase (reword)` | `reword 99417d9… B` | `B` + comentarios |
| 3 | `COMMIT_EDITMSG` | `rebase (fixup)` | `fixup 7ed471f… D` | `# This is a combination of 3 commits.` … mensaje de B ya cambiado, `C`, `# D` (saltado) |

Después git aplica `edit E`, hace el commit y se para. No se llama al editor para `pick`, para `edit` ni para cada squash intermedio. En el momento de la llamada 3, `current-fixups` = `squash 1046fb6…\nfixup 7ed471f…`, `rewritten-pending` = los commits originales del grupo y `message-squash` = la plantilla.

### Después de una parada

`commit_staged_changes` (lo que hace `--continue` antes de seguir) empieza con `flags = ALLOW_EMPTY | EDIT_MSG` y solo quita `EDIT_MSG` en el último fixup de una cadena sin ningún `squash` [G4]. Si el árbol está limpio y no es el final de una cadena, no hace commit. Comprobado:

| Parada | ¿Abre el editor `--continue`? | Contenido |
|---|---|---|
| Conflicto en `pick` (rebase `-i`) | Sí, 1 vez (`rebase (continue)`) | mensaje original + `# Conflicts:` comentado |
| Conflicto en `pick` (rebase **sin** `-i`) | Sí, 1 vez | igual |
| Conflicto en `reword` | Sí, 1 vez | mensaje **original** (el reword se hace aquí) |
| Conflicto en un `squash` a mitad de grupo | Sí, **2 veces**: al continuar y al cerrar el grupo | plantilla "combination of N commits" |
| Conflicto en un `fixup` sin squash en el grupo | Sí, 1 vez | plantilla con el mensaje del primero y `# B` saltado |
| `edit` sin cambios en el índice | No | (git solo sigue) |
| `edit` con cambios en el índice | Sí (enmienda HEAD) | mensaje del commit |
| `--skip` del último `squash` de un grupo | Sí | plantilla del grupo |

Con `GIT_EDITOR=:` el mensaje que queda es la plantilla limpiada con `commit.cleanup=strip`: se quitan las líneas que empiezan por `#` (comprobado: `B`, sin `# Conflicts`).

### Cómo saber para qué commit es cada mensaje

- La **última línea de `rebase-merge/done`** es la orden en curso, con el hash **completo** del commit original. Es lo único que vale en todos los casos de las dos tablas anteriores.
- `GIT_REFLOG_ACTION` dice el motivo: `rebase (reword)`, `rebase (squash)`, `rebase (fixup)` o `rebase (continue)`. Si el usuario tiene definida `GIT_REFLOG_ACTION`, git usa su valor como prefijo. Comprobado sin querer al ponerla vacía: salió ` (continue)`.
- `current-fixups` = las órdenes `squash`/`fixup` del grupo en curso. El `pick` que abre el grupo está en `rewritten-pending`.
- `msgnum` cuenta **órdenes** (incluidos `drop` y `pick`), no mensajes. `COMMIT_EDITMSG` se reutiliza en todas las llamadas.

**Recomendación si se mantiene la idea de #15 (mensajes por `GIT_EDITOR`):** el modo auxiliar recibe un mapa `sha original → mensaje` (todos los commits de un grupo de squash apuntan al mensaje del grupo) y, en cada llamada, busca la última línea de `done`. Si la encuentra, **sobrescribe** el fichero. Si no, lo deja como está. Es idempotente, así que aguanta las llamadas extra por conflictos. Aun así tiene tres problemas:

1. Las líneas del mensaje que empiezan por `#` se pierden: `commit.cleanup=strip` las quita (comprobado: `#12 es la issue` desaparece). `core.commentChar=auto` no lo arregla, porque git elige el carácter con el mensaje **original**, antes de que el auxiliar escriba el suyo (comprobado).
2. Si se cambia a `commit.cleanup=whitespace`, cuando el auxiliar **no** sobrescribe el fichero (un `pick` que se continúa), las líneas de ayuda de git (`# Please enter the commit message…`) acaban **dentro del mensaje** (comprobado).
3. Si el auxiliar falla (por ejemplo, no encuentra su fichero de plan), git hace el commit con el mensaje original y se para como en un `edit`. El reword se pierde sin aviso.

Por eso se propone la alternativa siguiente.

### Alternativa: mensajes escritos antes, con `commit-tree`

**Hecho (comprobado, experimentos `p1`, `h2`, `k2` y `k3`):** se puede dejar el mensaje fijado antes de empezar el rebase.

- **Reword de B:** `B' = git commit-tree B^{tree} -p B^ -m "<mensaje>"` con `GIT_AUTHOR_NAME/EMAIL/DATE` de B (`%an`, `%ae`, `%ad --date=raw`). En la lista va `pick B'`. El cherry-pick conserva mensaje y autor.
- **Grupo de squash S1, S2, S3 con mensaje M:** `S1'` = S1 con el mensaje M. En la lista va `pick S1'`, `fixup S2`, `fixup S3`. `fixup` conserva el mensaje y el autor del primero, igual que `squash`. Funciona con git 2.31. Con git ≥ 2.32 también vale `fixup -C S3'` [D3], pero no hace falta.
- Con esa lista git **no abre el editor de mensajes** en ningún momento, salvo en `--continue` de una parada (y ahí con `GIT_EDITOR=:` basta). En la prueba con conflictos en el `pick B'` y en el `fixup -C`, el editor se llamó solo 1 vez, la de la lista. Resultado: `B reescrito` y `C+A juntos`, con el autor y la fecha originales.
- El mensaje queda **literal**, también con líneas que empiezan por `#` (`pick` no pasa por el editor). Si ese commit tiene un conflicto, el `--continue` lo pasaría por `strip`. Con `-c core.commentChar=auto` en el `--continue`, git elige un carácter de comentario que no empiece ninguna línea del mensaje y el mensaje sobrevive (comprobado: sin la opción se pierde `#12 es la issue`, con ella se conserva).
- Coste: los commits `B'`/`S1'` son objetos sueltos hasta que el rebase los usa. Si se aborta, `gc` los borra pasado el plazo. La lista de reescritos (`rewritten-list`, el hook `post-rewrite` y las notas) apunta de B a `B'`, no a la copia final. No afecta a Ramal.

**Recomendación:** usar esta vía. Con ella la lista del rebase solo tiene `pick`, `fixup`, `edit` y `drop`, y `GIT_EDITOR` solo hace falta para "Editar mensaje" al continuar. Lo que decidió #15 sigue en pie: los mensajes se escriben en el panel antes de lanzar y nunca se abre un editor externo. Solo cambia el mecanismo, que pasa de `GIT_EDITOR` a `commit-tree`.

### "Editar mensaje" al continuar

- En una parada **con cambios en el índice** (conflicto resuelto, o `edit` con cambios), `--continue` hace el commit y abre el editor (tabla anterior). "Editar mensaje" = `GIT_EDITOR='<ramal.exe>' --rebase-todo --message '<fichero>'` (o cualquier modo que copie el fichero) y `-c commit.cleanup=whitespace`, para que el mensaje del diálogo se use literal. Con esta vía es la **única** llamada a `GIT_EDITOR` en ese `--continue`, porque las órdenes que vienen detrás no abren el editor (ver la alternativa). Comprobado que el mensaje entra con el autor original intacto (`B editado | T 2020-01-03`).
- En una parada **sin cambios en el índice** (un `edit` sin tocar nada), `--continue` no hace commit. "Editar mensaje" = `git commit --amend --only -F <fichero>` (HEAD es el commit parado; `amend` = HEAD) y después `--continue`.
- **No** hacer `git commit -F` antes de continuar en una parada por conflicto: el commit sale con el usuario y la fecha actuales en vez del autor original (comprobado: `B editado | Otro 2026-12-18`).
- Sin "Editar mensaje": `GIT_EDITOR=:` y `-c core.commentChar=auto`.

Con esto queda resuelto el punto "si Editar mensaje necesita un modo editor distinto" del mapa: hace falta un submodo que **copie un fichero dado** sobre el que recibe. Puede ser el mismo binario con otro argumento.

## 2. Estado en disco

### `.git/rebase-merge`

Lo que define `sequencer.c` [G5] y lo que se vio en los experimentos:

| Fichero | Qué es | Cuándo existe |
|---|---|---|
| `head-name` | `refs/heads/<rama>` o `detached HEAD` | siempre |
| `onto` | hash de la nueva base | siempre |
| `orig-head` | HEAD antes de empezar (adonde vuelve `--abort`) | siempre |
| `interactive` | vacío; se escribe **siempre** en el backend merge [G6] | siempre |
| `git-rebase-todo` | lo que falta | siempre (vacío al final) |
| `git-rebase-todo.backup` | la lista original | siempre |
| `done` | órdenes ya tratadas; la última es la actual | desde la primera orden |
| `msgnum` / `end` | paso n de m. Cuenta órdenes, `drop` incluidos [G5] | desde la primera orden |
| `stopped-sha` | hash del commit original donde se paró | parada por conflicto o `edit` |
| `amend` | HEAD que `--continue` enmendará | `edit`, reword fallido, squash/fixup a medias |
| `message` | mensaje propuesto para el commit pendiente | parada |
| `author-script` | `GIT_AUTHOR_*` del commit en curso | parada |
| `message-squash`, `message-fixup`, `current-fixups`, `rewritten-pending` | estado del grupo de squash/fixup | dentro de un grupo |
| `rewritten-list` | `viejo nuevo` por cada commit hecho | tras el primer commit reescrito |
| `drop_redundant_commits` | lo escribe el rebase **no** interactivo (`--empty=drop`) | rebase sin `-i` |
| `patch` | diff del commit parado | parada |

En `.git` además: `REBASE_HEAD` (commit original parado), `MERGE_MSG` (mensaje + `# Conflicts:`), `AUTO_MERGE`, `ORIG_HEAD` y, durante un grupo, `SQUASH_MSG`. `CHERRY_PICK_HEAD` **no** aparece en un rebase.

`wt-status.c` dice "interactive rebase in progress" si existe `rebase-merge/interactive` [G7]. Como el backend merge lo escribe siempre [G6], hasta un `git rebase main` sin `-i` sale como interactivo (comprobado). Para la barra da igual.

### `.git/rebase-apply`

Lo deja el backend antiguo (`rebase --apply`, o `rebase.backend=apply`) y también `git am`. `wt-status.c` los distingue por `rebase-apply/applying` (am) frente a lo demás (rebase) [G7]. Lo que se vio con `rebase --apply` y un conflicto: `rebasing` (vacío), `next` = 1, `last` = 2, `head-name`, `onto`, `orig-head`, `original-commit` y los parches `0001`, `0002`. `--continue/--skip/--abort` son las mismas órdenes.

### Qué hacen las órdenes [G8]

- `--continue`: refresca el índice. Si quedan cambios sin añadir: `You must edit all merge conflicts and then mark them as resolved using git add`, código 1. Si no, `commit_staged_changes` y sigue.
- `--skip`: `rerere clear` + `reset --hard HEAD` y sigue. En un grupo de squash puede hacer commit (y abrir el editor) para cerrar el grupo [G4].
- `--abort`: `reset --hard` a `orig-head`, vuelve a la rama de `head-name` y borra el directorio (comprobado: HEAD original, en `main`, sin `rebase-merge`).
- `--quit`: borra el estado sin tocar HEAD. No hace falta en Ramal.

**Recomendación para la barra:** `Rebase <msgnum>/<end>` de `rebase-merge`, o `<next>/<last>` de `rebase-apply` con `rebasing`. El commit parado es `stopped-sha` (o `REBASE_HEAD`). El motivo de la parada sale de la última línea de `done`: `edit`, o un conflicto si hay ficheros sin fusionar. La rama es `head-name`. `operation.rs` puede añadir `OperationKind::Rebase` con `command() = "rebase"` y `can_skip() = true`. El refresco ante cambios externos ya vigila `.git`.

## 3. Ignore Date

- `--reset-author-date` y su sinónimo oculto `--ignore-date` ponen `ignore_date`. Junto con `--committer-date-is-author-date`, activan `REBASE_FORCE` [G8], que pone `allow_ff = 0` en el sequencer [G8]. La documentación: "use the current time as the author date of the rebased commit. This option implies `--force-rebase`" [D1].
- Hasta git 2.28, `--ignore-date` estaba en la lista de opciones incompatibles con `--interactive`, `--merge`, etc. En 2.29 sale de esa lista [D2]. Con el mínimo de Ramal (2.31) vale en los dos modos.
- Comprobado con 2.39: `rebase --ignore-date <base>` con la base sin cambios reescribe los 5 commits con fecha de autor de hoy. `rebase -i --ignore-date` con `pick D; reword E` da la fecha de hoy en los dos, y el editor del reword recibe ya `GIT_AUTHOR_DATE` con la fecha nueva. Sin la opción, un `pick` cuya base no cambia **se reutiliza** (mismo hash, misma fecha).
- **Consecuencia para Ramal:** con Ignore Date marcada por defecto (#15), cualquier rebase, también uno interactivo que solo reordena el final, cambia el hash y la fecha de todos los commits del rango. Es lo esperado, pero conviene decirlo en el diálogo. **Recomendación:** pasar `--reset-author-date` (el nombre documentado) solo cuando la casilla está marcada.

## 4. Drop

Hecho (comprobado):

- `git rebase --onto X^ X` quita X y no necesita editor. Si X es HEAD también funciona (equivale a `reset --hard HEAD^`). Con un merge en `X..HEAD`, **lo aplana**: el merge desaparece y su rama lateral queda en línea, sin aviso (antes `Merge side S E D C B A base`, después `S E D B A base`).
- Si X es la raíz, `X^` no existe (`fatal: Does not point to a valid commit`). `rebase -i --root` con `drop X` funciona.
- Si X es el **único** commit, `rebase -i --root` con `drop` termina "bien" pero deja la rama en un commit vacío sin mensaje.
- Con `rebase.missingCommitsCheck=error`, quitar una línea de la lista **detiene** el rebase antes de empezar, con `rebase-merge` creado y esperando `--edit-todo`. Con un `drop` explícito pasa sin problema.

**Recomendación:** Drop = rebase interactivo con la lista "todos `pick` menos `drop X`", base `X^` (o `--root` si X es la raíz). Reutiliza la misma vía, la misma barra y el mismo `--abort`, y no hace falta un segundo camino con `--onto`. Es **topológicamente posible** si:

1. X es antepasado de HEAD (`git merge-base --is-ancestor X HEAD`) y HEAD está en una rama (o se acepta un HEAD separado),
2. X no es un merge y `git rev-list --merges X..HEAD` está vacío (sin `--rebase-merges`, fuera de alcance, se perderían los merges),
3. X no es el único commit de la rama,
4. no hay ninguna operación en curso.

Si el árbol tiene cambios, git se niega a empezar ("cannot rebase: You have unstaged changes") salvo con `rebase.autoStash`. Ramal puede comprobarlo antes, como en el resto de acciones.

## 5. Cómo escribir la orden en Windows

Pruebas con `GIT_SEQUENCE_EDITOR` lanzado desde bash y desde PowerShell con `PATH=C:\Windows\System32` y `cmd\git.exe` (`q1`, `ps1`):

| Valor | Resultado |
|---|---|
| `C:\…\tool dir\ed itor.exe` (sin comillas) | falla: `C:UsersfcoheAppData…: No such file` |
| `C:\…\nospace\ed.exe` (sin espacios ni comillas) | **falla igual**: la `\` hace que se use `sh` y `sh` se come las barras |
| `C:/…/nospace/ed.exe` (barras `/`, sin espacios) | funciona sin `sh` |
| `"C:\…\tool dir\ed itor.exe"` | funciona (dentro de comillas dobles `sh` no toca `\X`, pero sí `$`, `` ` ``, `\\` y `\"`) |
| `'C:\…\tool dir\ed itor.exe' --rebase-todo` | funciona |
| `'C:\…\O'\''Brien José dir\ed.exe' --rebase-todo` | funciona (apóstrofo y tildes) |
| ejecutable con `windows_subsystem = "windows"` | git **espera** a que termine (1,7 s con una pausa de 1,5 s) |

**Recomendación:** construir el valor con comillas simples de shell: `'` + ruta con cada `'` cambiado por `'\''` + `'`, seguido de los argumentos propios también entre comillas simples. La ruta sale de `std::env::current_exe()`, como el askpass. El último argumento siempre lo pone git, así que el modo auxiliar coge `args.last()` como fichero de destino. No hace falta ninguna versión nueva de git: el paso por `sh -c` y el `"$@"` son así desde mucho antes de 2.31. La lógica de `prepare_shell_cmd` es la misma en 2.39.1 [G2].

## Versión mínima

| Necesidad | Desde |
|---|---|
| backend merge por defecto, `rebase-merge` también sin `-i` | 2.26 [G9] |
| `--reset-author-date` / `--ignore-date` con `-i` | 2.29 [D2] |
| todo lo demás de este documento (`drop`, `--root`, `fixup`, `GIT_SEQUENCE_EDITOR`, `core.commentChar=auto`, `commit-tree`) | ≤ 2.31 |
| `fixup -C` / `-c` | 2.32 [D3] (no hace falta con la vía de `commit-tree`) |
| `--update-refs`, `rebase.updateRefs` | 2.38 |

**Recomendación:** mantener `MIN_GIT_VERSION = 2.31`. No usar `--no-update-refs` (no existe en 2.31). Usar `-c rebase.updateRefs=false`, que las versiones antiguas ignoran.

## Configuración del usuario que afecta

- `rebase.autoSquash=true` reordena la lista antes del editor. Ramal la sobrescribe entera, pero conviene `--no-autosquash` (existe en 2.31).
- `rebase.updateRefs=true` (2.38+) añade líneas `update-ref` que Ramal borraría al sobrescribir. Se neutraliza con `-c rebase.updateRefs=false`.
- `rebase.missingCommitsCheck=error` se cumple con `drop` explícitos.
- `rebase.autoStash=true`: git guarda los cambios en `rebase-merge/autostash` y los recupera al final. Ramal debería exigir el árbol limpio, como hace hoy, o tenerlo en cuenta.
- `commit.cleanup` y `core.commentChar` afectan al `--continue` (ver [§1](#después-de-una-parada)).
- `rebase.instructionFormat` y `rebase.abbreviateCommands` no importan porque la lista se sobrescribe.

## Preguntas abiertas para el mapa

- Aceptar o no el cambio de mecanismo para los mensajes (`commit-tree` en vez de `GIT_EDITOR`). Afecta al texto de #15 y del PRD 02, "git guiado por `--rebase-todo` como `GIT_SEQUENCE_EDITOR` / `GIT_EDITOR`".
- Qué hace Ramal con un `rebase-apply` + `applying` (`git am` empezado fuera): ¿mostrarlo en la barra o ignorarlo?
- Si el diálogo de rebase debe avisar de que Ignore Date cambia los hashes de todo el rango.

## Fuentes

- [G0] git v2.39.1, código fuente. https://github.com/git/git/tree/v2.39.1
- [G1] `editor.c`: `git_editor` y `git_sequence_editor` (L18-49), `launch_specified_editor` (L51-116: `:` no lanza nada, `use_shell`, "There was a problem with the editor"). https://github.com/git/git/blob/v2.39.1/editor.c#L18-L116
- [G2] `run-command.c`: `prepare_shell_cmd` (L269-294). https://github.com/git/git/blob/v2.39.1/run-command.c#L269-L294
- [G3] `compat/mingw.c` L2622-2623: `if (!getenv("TERM")) setenv("TERM", "cygwin", 1);`. https://github.com/git/git/blob/v2.39.1/compat/mingw.c#L2622-L2623
- [G4] `sequencer.c`: `commit_staged_changes` (L4912-5055: `EDIT_MSG` por defecto L4916, `CLEANUP_MSG` solo en una cadena sin squash L4997). https://github.com/git/git/blob/v2.39.1/sequencer.c#L4912-L5055
- [G5] `sequencer.c` L55-140: rutas y comentarios de `rebase-merge/*` (`done`, `msgnum`, `end`, `message`, `message-squash`, `message-fixup`, `current-fixups`, `author-script`, `amend`, `stopped-sha`). `count_commands` (L2648) cuenta todo lo que no es comentario. https://github.com/git/git/blob/v2.39.1/sequencer.c#L55-L140
- [G6] `builtin/rebase.c`: `init_basic_state` crea `rebase-merge/interactive` siempre (L227-243). `run_specific_rebase` pone `GIT_SEQUENCE_EDITOR=:` si no es `-i` explícito (L742-745). https://github.com/git/git/blob/v2.39.1/builtin/rebase.c#L227-L243
- [G7] `wt-status.c` L1680-1700: `rebase-apply/applying` → am; `rebase-merge/interactive` → "interactive rebase". https://github.com/git/git/blob/v2.39.1/wt-status.c#L1680-L1700
- [G8] `builtin/rebase.c`: `--reset-author-date` / `--ignore-date` (L1064-1069), implican `REBASE_FORCE` (L1384-1385), `allow_ff = !(flags & REBASE_FORCE)` (L147), `--continue/--skip/--abort/--quit` (L1264-1345). https://github.com/git/git/blob/v2.39.1/builtin/rebase.c#L1264-L1345
- [G9] Notas de la versión 2.26.0: "git rebase" usa por defecto el backend merge; `rebase.backend=apply` vuelve al antiguo. https://github.com/git/git/blob/v2.39.1/Documentation/RelNotes/2.26.0.txt
- [D1] `Documentation/git-rebase.txt` (2.39.1), `--ignore-date`/`--reset-author-date`. https://github.com/git/git/blob/v2.39.1/Documentation/git-rebase.txt#L492-L497
- [D2] `Documentation/git-rebase.txt`, sección INCOMPATIBLE OPTIONS en v2.28.0 (incluye `--ignore-date`) frente a v2.29.0 (ya no). https://github.com/git/git/blob/v2.28.0/Documentation/git-rebase.txt y https://github.com/git/git/blob/v2.29.0/Documentation/git-rebase.txt
- [D3] `rebase-interactive.c`: la ayuda `fixup [-C | -c] <commit>` aparece en v2.32.0 y no en v2.31.0. https://github.com/git/git/blob/v2.32.0/rebase-interactive.c
- [D4] `Documentation/config/core.txt` (`core.commentChar`, `auto`) y `Documentation/config/rebase.txt` (`autoSquash`, `autoStash`, `updateRefs`, `missingCommitsCheck`). https://github.com/git/git/tree/v2.39.1/Documentation/config

## Apéndice: cómo se probó

- Editor falso en Rust (`logger.rs`, compilado con `rustc -O` en una carpeta con espacio: `tool dir\ed itor.exe`). En cada llamada añade a `LOG_DIR/log.txt` el `argv`, el directorio, las variables `GIT_*`, el contenido del fichero, todo `rebase-merge`/`rebase-apply` (contenido si ocupa menos de 400 bytes) y `COMMIT_EDITMSG`, `MERGE_MSG`, `SQUASH_MSG`, `REBASE_HEAD`, `AUTO_MERGE` y `ORIG_HEAD`. Después sustituye el fichero por `LOG_DIR/todo` (si es la lista) o por `LOG_DIR/msg-<n>` (n-ésima llamada de mensaje). `EXIT_CODE` fuerza un código de salida. Hay una variante con `windows_subsystem = "windows"` y una pausa de 1,5 s.
- Repos de prueba creados por script: `base, A, B, C, D, E` con fechas fijas (2020-01-0N) para ver Ignore Date. Para los conflictos se usó `base, A (x=1), B (x=2), C (y)`: reordenar A y B produce conflictos seguros. Para Drop con merges se añadió una rama lateral fusionada con `--no-ff`.
- Experimentos: `exp1` (orden de llamadas), `e1a`/`e1b` (continuar un `edit` con y sin cambios), `c1` a `c6` (conflictos en reword, squash, fixup, rebase no interactivo, `--apply`), `s1` (`--skip` en un grupo), `n1` (`msgnum`/`end` con `drop`), `d1`/`m1`/`solo` (Drop), `id1`/`id2` (Ignore Date), `q1`/`ps1` (comillas y `PATH` mínimo), `x1`-`x3` (editor que falla, lista vacía, `missingCommitsCheck`), `p1`/`h1`-`h3`/`k1`-`k3` (`commit-tree`, `#` en mensajes, `commit.cleanup`, `core.commentChar`), `y1` ("Editar mensaje" con `git commit` frente a `GIT_EDITOR`), `g1` (editor GUI).
- El cuelgue con `vim` se provocó en PowerShell quitando `TERM`, `GIT_EDITOR`, `EDITOR` y `VISUAL` y lanzando un `reword`. Se mató el árbol a mano.
