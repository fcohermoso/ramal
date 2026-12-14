# Backend git: git CLI vs gitoxide vs git2 para leer el historial

Ticket: #4 (mapa #1). Bloquea a #7. Fecha de corte: 14 de diciembre de 2026.
Código analizado: `asispts/neo-git-graph` en el commit `f8ed5df` (8-9-2026), licencia MIT [N0].
Versiones comparadas: git 2.39.1.windows.1, `gix` 0.91.0 (22-11-2026) [G1], `git2` 0.21.0 (18-5-2026; con 0.22.0-rc.1 sobre libgit2 2.0 en camino) [L1].

## Pregunta

¿Cómo debe leer Ramal el historial y las referencias para cumplir el objetivo (más de 100.000 commits, abrir en menos de 1 s, carga incremental)? Investiga cómo neo invoca y parsea `git log` y las referencias, el coste de lanzar procesos de git en Windows, y si gitoxide o git2 dan una mejora medible solo en las lecturas. Las escrituras (checkout, merge, push...) usan siempre el CLI del sistema, eso ya está decidido. Incluye cómo detectar la versión mínima de git y qué hacer si git no está instalado.

## Resumen

- **Recomendación: leer también con el CLI de git en el MVP, sin librería.** Medido sobre rust-lang/rust (357.121 commits), la primera página en `--date-order` tarda lo mismo con el CLI (≈ 280–360 ms) que con `gix` (≈ 280–320 ms). `git2` tarda ≈ 3,4 s, porque su revwalk ordenado recorre todo el historial antes de devolver el primer commit. Ninguna librería mejora la métrica que importa: el tiempo hasta la primera pantalla.
- **Lo que de verdad decide el "< 1 s" es el fichero `commit-graph`, no el backend.** Sin él, la primera página en `--date-order` pasa a ≈ 2,2 s con el CLI y a ≈ 6,8 s con `gix`. Con él queda en ≈ 0,3 s. Ramal debe detectar si falta y ofrecer escribirlo (`git commit-graph write --reachable`, ≈ 3 s en este repo). Esto es una pregunta nueva para el mapa.
- **neo no hace carga incremental de verdad:** cada "Load more" relanza `git log --max-count=N+100` desde cero, y el coste total crece de forma cuadrática [N3][N5]. Ramal debe usar **un único proceso `git log` en streaming**, leer su stdout por páginas y no relanzarlo al pedir más.
- **Lanzar un proceso de git en Windows cuesta ≈ 19–21 ms** (desde Rust, `std::process::Command`). Es aceptable para unas pocas llamadas al abrir un repo, pero descarta llamar a git una vez por commit. Para lecturas puntuales repetidas conviene un proceso largo (`git cat-file --batch`).
- **`gix` solo gana en la lectura del historial completo** (≈ 2,6 s frente a ≈ 5 s del CLI parseado en Rust, para 357k commits). Esa lectura ocurre en segundo plano y no bloquea la UI. A cambio, `gix` saca una versión con cambios incompatibles cada 2–6 semanas, no implementa todavía partes que el CLI sí (Bloom filters, reftable, partial clone; ver [Coste de una librería](#coste-de-añadir-una-librería)) y su rendimiento sin `commit-graph` es peor que el del CLI. Conviene dejar un *seam* (`HistoryReader`) para poder añadirlo después si un perfilado lo justifica.
- **Versión mínima propuesta: git ≥ 2.31,** que es cuando el `commit-graph` pasó a usar fechas corregidas para los recorridos topológicos [R4]. Se detecta con `git --version` al arrancar. Si git falta, Ramal muestra una pantalla de bloqueo con el enlace de instalación por plataforma. En macOS hay que comprobar antes con `xcode-select -p`, para no disparar el diálogo de instalación de Xcode.

## Cómo lo hace neo-git-graph

neo usa `simple-git` 3.x como envoltorio del CLI (`maxConcurrentProcesses: 6`, `trimmed: false`) y el binario de `git.path` de VS Code, o `git` si no está definido [N1][N7]. Todo son llamadas `git.raw([...])` con la salida parseada a mano.

### Historial (`loadCommits.ts`) [N3]

```
git log --max-count=<N+1> --format=%H<SEP>%P<SEP>%an<SEP>%ae<SEP>%ct<SEP>%s --date-order <rama | --branches --tags [--remotes]>
```

- `SEP` es una cadena aleatoria fija (`XX7Nal-YARtTpjCikii9nJxER19D6diSyk-AWkPb`), no un byte de control. Las líneas se separan con `/\r\n|\r|\n/`. Si una línea no tiene exactamente 6 campos, **se corta el parseo en silencio** (`break`).
- Pide `N+1` commits para saber si hay más (`moreCommitsAvailable`).
- `%at` o `%ct` según el ajuste `dateType`.
- `%P` vacío (commit raíz) produce `[""]` al hacer `split(" ")`.
- Cualquier error devuelve `[]` sin mensaje.

### Referencias [N3]

```
git show-ref [--heads --tags] -d --head
```

Se lanza en paralelo con `git log` (`Promise.all`). Las líneas `refs/tags/x^{}` (tag anotado pelado) se asignan al commit. `HEAD` se detecta por la línea `HEAD`. Las ramas para el desplegable salen de otra llamada, `git branch` / `git branch -a` vía `simple-git` [N4].

### Cambios sin confirmar [N3]

Si `HEAD` está entre los commits cargados, ejecuta `git status`, cuenta los ficheros y, si hay alguno, inserta un commit sintético `"*"` con padre `HEAD`.

### Detalle de un commit (`commitDetails.ts`) [N6]

Tres procesos en paralelo:

```
git show --quiet <hash> --format=%H<SEP>%P<SEP>%an<SEP>%ae<SEP>%ct<SEP>%cn%n%B
git diff-tree --name-status -r -m --root --find-renames --diff-filter=AMDR <hash>
git diff-tree --numstat     -r -m --root --find-renames --diff-filter=AMDR <hash>
```

### Carga incremental [N5][N8]

`initialLoadCommits` = 300 y `loadMoreCommits` = 100 en `package.json` (75 en el valor de reserva de `config.ts`). "Load more" hace `maxCommits += loadMoreCommits` y **repite la consulta completa**, `git log` + `show-ref` (+ `status`). No hay cursor ni proceso persistente.

### Versión de git y ausencia de git [N9][N2]

Al activarse llama a `git --version` (`simpleGit().version()`) y solo **lo escribe en el log**. No hay versión mínima ni aviso al usuario. Si git no existe, las consultas fallan y devuelven listas vacías.

### Qué conservar y qué cambiar en Ramal

| neo | Ramal |
|---|---|
| `--date-order` (los hijos siempre antes que sus padres; el layout lo necesita, ver #5) | Igual. |
| Separador de texto aleatorio y líneas separadas por `\n` | Separador `%x1f` (byte US) y registros terminados en `%x00` (`-z`), parseados como bytes. `%s` nunca contiene saltos de línea, y es muy improbable que nombres o emails contengan esos bytes; aun así, el parser debe rechazar registros con un número de campos distinto [R6]. |
| `break` silencioso ante una línea mal formada | Error explícito con la línea ofendida en el log. |
| "Load more" relanza `git log` desde cero | Un único `git log` en streaming. Se leen páginas del pipe bajo demanda o se vuelca todo a memoria en segundo plano. |
| `show-ref` | `git for-each-ref --format='%(objectname) %(objecttype) %(refname) %(*objectname)'`, que da el tipo y el commit pelado de un tag anotado en una línea. |
| Versión solo en el log | Comprobación de versión mínima y pantalla de bloqueo. |

## Medidas

**Entorno:** Windows 11, AMD Ryzen 7 6800H, 15 GB de RAM, SSD, git 2.39.1.windows.1, Rust 1.100 en `--release`. **Repo:** clon `--bare --filter=tree:0` de rust-lang/rust, con 357.121 commits alcanzables desde `--branches --tags` y 177 refs. El formato es el de neo (`%H %P %an %ae %ct %s`) con separador `%x1f`. Cada lector decodifica autor, email, asunto y padres de cada commit. Hay dos rondas por caso y se muestran los rangos. El programa está en el [apéndice](#apéndice-programa-de-medida).

**Limitaciones:** solo se midió Windows; macOS queda sin medir. Además, al ser un repo *bare* sin árboles, no se midieron `git status` ni los diffs.

### Coste de lanzar un proceso (desde Rust)

| Comando | ms por proceso |
|---|---|
| `git --version` | 18–19 |
| `git -C <repo> rev-parse HEAD` | 21 |
| `git for-each-ref` (177 refs) | 34–44 |

Desde Git Bash el mismo bucle da ≈ 37 ms por proceso, porque se suma el `fork` de MSYS. Ese número no es representativo de lo que verá Ramal.

### Historial: primera página (300 commits) y completo

| Lector | Orden | Con commit-graph: 1.ª página | Con commit-graph: completo | Sin commit-graph: 1.ª página | Sin commit-graph: completo |
|---|---|---|---|---|---|
| CLI (`git log`, pipe parseado en Rust) | `--date-order` | **280–365 ms** | 5,0–5,9 s | 2,2 s | 3,6 s |
| CLI | `--topo-order` | 284–364 ms | — | 2,2 s | — |
| CLI | por defecto (sin orden) | 41–49 ms | 5,0 s | 44 ms | 4,7 s |
| `gix` 0.91 (`rev_walk`) | `DateOrder` | **278–323 ms** | 2,6–2,7 s | 6,8 s | 12,9 s |
| `gix` | `TopoOrder` | 287–312 ms | — | 6,7 s | — |
| `gix` | `BreadthFirst` | 15–17 ms | 2,2 s | 14 ms | 3,0 s |
| `git2` 0.21 (`Revwalk`) | `TIME` | 3,4–3,7 s | 4,3 s | 3,3 s | 4,4 s |
| `git2` | `TIME \| TOPOLOGICAL` | 3,4–3,5 s | 4,3 s | 3,5 s | 4,3 s |

Lectura de la tabla:

1. **Con `commit-graph`, el CLI y `gix` empatan en la primera página** (≈ 0,3 s). Esa es la cifra que cuenta para "abrir en menos de 1 s".
2. **`git2` queda descartado para el historial.** Su revwalk ordenado no es incremental y no aprovecha el `commit-graph`: tarda lo mismo con y sin él.
3. **Sin `commit-graph`, `--date-order` cuesta ≈ 2,2 s en el CLI** y no se cumple el objetivo. El orden por defecto sí es rápido (≈ 45 ms), pero no garantiza que los hijos salgan antes que los padres, que es lo que necesita el layout (#5).
4. **El historial completo con el CLI tarda ≈ 5 s** para 357k commits, y extrapolando unos 1,4 s para 100k. Es una carga de fondo y no bloquea la primera pantalla. `gix` lo hace en la mitad de tiempo. La diferencia viene sobre todo del coste de serializar a texto, pasarlo por el pipe y parsearlo (68 MB de salida).
5. **Medidas desde Git Bash, sin pasar por Rust:** con `commit-graph`, `git log --date-order --max-count=301` tarda 350 ms y el historial completo a `/dev/null` 3,3 s. Sin `commit-graph`, la misma primera página tarda 4,6 s (2,3 s con `--topo-order`). `git rev-list --all --count` baja de 2,1 s a 0,29 s con `commit-graph`.

### Escribir el `commit-graph`

`git commit-graph write --reachable` tardó ≈ 3 s en este repo y generó un fichero de 21 MB en `objects/info/commit-graph`. git lo lee por defecto (`core.commitGraph`=true) y `git gc` lo regenera por defecto (`gc.writeCommitGraph`=true). En cambio, `fetch.writeCommitGraph` está desactivado por defecto [R1][R2][R3]. Por eso un clon recién hecho o un repo que nunca pasó un `gc --auto` **puede no tener `commit-graph`**, como le pasó a este clon.

**Cuidado:** `--changed-paths` (Bloom filters) en un clon parcial sin árboles provocó descargas perezosas de árboles. Hubo que abortarlo. Si Ramal lo escribe, debe ser sin `--changed-paths` o tras comprobar que el repo no es un clon parcial.

## Opciones

### A. Solo CLI de git (recomendada)

- **Lectura inicial:** `git for-each-ref` (≈ 40 ms) y un `git log -z --date-order --format=…` lanzados en paralelo. El `git log` se lee en streaming y se pinta en cuanto llegan los primeros cientos de commits (≈ 0,3 s con `commit-graph`). El proceso sigue llenando un vector compacto en segundo plano, o se pausa por *backpressure* del pipe hasta que la UI pide más.
- **Detalle de commit:** como neo (`show` + `diff-tree`), en procesos puntuales, o mejor con un `git cat-file --batch` persistente para metadatos.
- **Pros:** un solo motor que ya es la fuente de verdad para las escrituras, con semántica idéntica a la de git (replace refs, grafts, shallow, partial clone, reftable, SHA-256, `safe.directory`, `includeIf`...). Sin dependencias nativas extra y sin pinning de versiones de librería.
- **Contras:** ≈ 20 ms por proceso en Windows. Hay que parsear texto y mantener un contrato de formato estable. El historial completo es ≈ 2× más lento que con `gix`.

### B. CLI para escrituras y `gix` para leer el historial

- **Pros:** el historial completo tarda la mitad. No hay procesos por lectura. Licencia MIT/Apache-2.0.
- **Contras:** no mejora la primera página. Sin `commit-graph` es 3× peor que el CLI. Tiene una API 0.x que rompe compatibilidad cada 2–6 semanas (0.87.1 → 0.91.0 entre agosto y noviembre de 2026; `Repository::rev_walk` con `Sorting::DateOrder` y `TopoOrder` se expuso justo en 0.91.0) [G1][G2]. Hay que mantener dos motores con semántica posiblemente divergente, lo que obliga a probar paridad con el CLI.

### C. CLI para escrituras y `git2` (libgit2) para leer

Queda descartada por las medidas (3,4 s antes del primer commit en cualquier orden útil). Además añade una dependencia C, con libgit2 bajo GPLv2 con excepción de enlace, y una migración inminente a libgit2 2.0 con cambios incompatibles (`git2` 0.22.0-rc.1) [L1][L2].

## Coste de añadir una librería

La tabla resume el estado de `gix` según su `crate-status.md` (diciembre de 2026) [G3].

| Aspecto | `gix` |
|---|---|
| rev-walk con tips y exclusiones | sí |
| Lectura de `commit-graph` (tiempos, generación, padres) | sí |
| Fechas corregidas (generation v2) del `commit-graph` | no |
| Bloom filters (historial por ruta) | no |
| `commitgraph` en `gix-traverse` | marcado como pendiente (aunque el `rev_walk` medido sí se acelera con el grafo) |
| Escritura de `commit-graph` | no |
| Partial clone / promisor | no marcado |
| reftable y SHA-256 (paridad Git 3.0) | no marcado |
| checkout/merge/rebase/stash/push | no (irrelevante: van por CLI) |

## Detectar git, versión mínima y git ausente

- **Localizar el binario:** un ajuste `git.path` del usuario. Si no existe, `git` en el `PATH`. En Windows, como reserva, las rutas estándar de Git for Windows (`%ProgramFiles%\Git\cmd\git.exe`). En macOS, `/usr/bin/git` es un *shim* de Xcode: si las Command Line Tools no están instaladas, ejecutarlo abre el diálogo de instalación del sistema. Hay que comprobar antes `xcode-select -p` o buscar primero `git` de Homebrew en `/opt/homebrew/bin` y `/usr/local/bin`. Este comportamiento del shim no se verificó en una Mac en esta investigación.
- **Versión:** parsear `git version X.Y.Z[.sufijo]`. Ejemplos: `2.39.1.windows.1` y `2.39.5 (Apple Git-154)`. Basta con los tres primeros números.
- **Mínimo propuesto: 2.31.** Ramal no usa nada más moderno para leer, y 2.31 es la versión en que el `commit-graph` empezó a usar fechas corregidas para los recorridos topológicos [R4]. El uso de números de generación en el revision walker existe desde 2.20 [R5]. Los tickets de escrituras pueden subir el mínimo si necesitan algo posterior.
- **git ausente o demasiado viejo:** pantalla de bloqueo, no un grafo vacío. Debe mostrar el problema, la versión encontrada, el enlace de instalación por plataforma (git-scm.com, Homebrew o Xcode CLT) y un campo para indicar la ruta. Se vuelve a comprobar al pulsar "Reintentar".
- **Lanzamiento de procesos en Windows:** usar `CREATE_NO_WINDOW` (`CommandExt::creation_flags(0x08000000)`) para que no aparezcan consolas. Fijar también `GIT_TERMINAL_PROMPT=0` para que git no se quede esperando credenciales, y `--no-pager` / `-c color.ui=never` para que la salida sea parseable.

## Riesgos y preguntas abiertas

- **¿Puede Ramal escribir el `commit-graph` del repo del usuario?** Es un fichero de caché que git regenera solo, pero es una escritura en `.git`. Opciones: escribirlo automáticamente en segundo plano, ofrecerlo con un aviso, o no tocarlo y aceptar unos 2 s en repos grandes sin él.
- **Qué hacer con un repo grande sin `commit-graph` mientras tanto:** mostrar la primera página en orden por defecto (≈ 45 ms) y reordenar después, o esperar a `--date-order`. Depende del layout (#5).
- **Memoria del historial completo:** 357k commits ocupan 68 MB de texto. El modelo en memoria (strings internadas, `Vec` plano) se decide en arquitectura.
- **Sin medir en macOS.** El coste de los procesos probablemente es menor, pero hay que confirmarlo cuando haya prototipo.
- **El "< 1 s" incluye `git status`** para la fila de cambios sin confirmar. No se midió (el repo es *bare*). En repos con muchos ficheros puede ser el componente dominante, y puede lanzarse en paralelo y pintarse después.

## Fuentes

- [N0] neo-git-graph, commit `f8ed5df`: https://github.com/asispts/neo-git-graph/tree/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd
- [N1] `src/backend/gitClient.ts`: https://github.com/asispts/neo-git-graph/blob/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd/src/backend/gitClient.ts
- [N2] `src/backend/utils/git.ts`: https://github.com/asispts/neo-git-graph/blob/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd/src/backend/utils/git.ts
- [N3] `src/backend/queries/loadCommits.ts`: https://github.com/asispts/neo-git-graph/blob/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd/src/backend/queries/loadCommits.ts
- [N4] `src/backend/queries/loadBranches.ts`: https://github.com/asispts/neo-git-graph/blob/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd/src/backend/queries/loadBranches.ts
- [N5] `src/webview/lib/actions.ts` (`loadMoreCommits`, `clearCommits`): https://github.com/asispts/neo-git-graph/blob/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd/src/webview/lib/actions.ts
- [N6] `src/backend/queries/commitDetails.ts`: https://github.com/asispts/neo-git-graph/blob/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd/src/backend/queries/commitDetails.ts
- [N7] `src/old-extension/config.ts` (`gitPath`): https://github.com/asispts/neo-git-graph/blob/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd/src/old-extension/config.ts
- [N8] `package.json` (`initialLoadCommits`, `loadMoreCommits`) y `src/extension/config.ts`: https://github.com/asispts/neo-git-graph/blob/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd/package.json
- [N9] `src/old-extension/main.ts` (`getGitVersion` solo se registra): https://github.com/asispts/neo-git-graph/blob/f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd/src/old-extension/main.ts
- [G1] `gix` en crates.io (0.91.0, 22-11-2026, MSRV 1.95; 0.90.0 22-10; 0.89.0 8-10; 0.88.0 25-9; 0.87.1 24-8): https://crates.io/crates/gix
- [G2] `gix/CHANGELOG.md`, entrada 0.91.0 "expose topological walks through `Repository`": https://github.com/GitoxideLabs/gitoxide/blob/main/gix/CHANGELOG.md
- [G3] gitoxide `crate-status.md` (secciones gix, gix-traverse, gix-commitgraph, paridad con Git): https://github.com/GitoxideLabs/gitoxide/blob/main/crate-status.md
- [L1] `git2` en crates.io (0.21.0, 18-5-2026; 0.22.0-rc.1, 5-12-2026) y `libgit2-sys` (0.18.8+1.9.7; 0.19.0-rc.1+2.0.0-rc.1): https://crates.io/crates/git2
- [L2] `git2-rs/CHANGELOG.md`, sección *Unreleased* ("Linking against a system libgit2 now requires 2.0.x", cambios ❗): https://github.com/rust-lang/git2-rs/blob/master/CHANGELOG.md
- [R1] git `Documentation/config/core.adoc` (`core.commitGraph`, por defecto true): https://github.com/git/git/blob/master/Documentation/config/core.adoc
- [R2] git `Documentation/config/gc.adoc` (`gc.writeCommitGraph`, por defecto true): https://github.com/git/git/blob/master/Documentation/config/gc.adoc
- [R3] git `Documentation/config/fetch.adoc` (`fetch.writeCommitGraph`): https://github.com/git/git/blob/master/Documentation/config/fetch.adoc
- [R4] git `Documentation/RelNotes/2.31.0.adoc` ("The commit-graph learned to use corrected commit dates instead of the generation number to help topological revision traversal"): https://github.com/git/git/blob/master/Documentation/RelNotes/2.31.0.adoc
- [R5] git `Documentation/RelNotes/2.20.0.adoc` ("The revision walker machinery learned to take advantage of the commit generation numbers stored in the commit-graph file"): https://github.com/git/git/blob/master/Documentation/RelNotes/2.20.0.adoc
- [R6] git `Documentation/pretty-formats.adoc` (`%x00`, `%P`, etc.): https://github.com/git/git/blob/master/Documentation/pretty-formats.adoc
- Medidas propias: ver el apéndice.

## Apéndice: programa de medida

`Cargo.toml`:

```toml
[package]
name = "rbench"
version = "0.1.0"
edition = "2021"

[dependencies]
gix = { version = "0.91", default-features = false, features = ["max-performance", "revision", "sha1"] }
git2 = { version = "0.21", default-features = false }

[profile.release]
debug = false
```

<details><summary><code>src/main.rs</code></summary>

```rust
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::Instant;

fn ms(t: Instant) -> f64 { t.elapsed().as_secs_f64() * 1000.0 }

fn cli(repo: &str, limit: Option<usize>, order: &str) -> (usize, f64, f64) {
    let t = Instant::now();
    let mut args = vec!["-C", repo, "log", "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%ct%x1f%s", "--branches", "--tags"];
    if !order.is_empty() { args.push(order); }
    let mut child = Command::new("git").args(&args).stdout(Stdio::piped()).spawn().unwrap();
    let rd = BufReader::with_capacity(1 << 16, child.stdout.take().unwrap());
    let mut n = 0; let mut first = 0.0;
    for line in rd.split(b'\n') {
        let line = line.unwrap();
        let f: Vec<&[u8]> = line.split(|b| *b == 0x1f).collect();
        assert!(f.len() == 6);
        n += 1;
        if n == 300 { first = ms(t); if limit == Some(300) { break; } }
    }
    let _ = child.kill(); let _ = child.wait();
    (n, first, ms(t))
}

fn gix_walk(repo: &str, limit: Option<usize>, sorting: &str) -> (usize, f64, f64) {
    use gix::revision::walk::Sorting;
    let t = Instant::now();
    let repo = gix::open(repo).unwrap();
    let open_ms = ms(t);
    let mut tips = Vec::new();
    let refs = repo.references().unwrap();
    for r in refs.local_branches().unwrap().chain(refs.tags().unwrap()) {
        let mut r = r.unwrap();
        if let Ok(id) = r.peel_to_id() { 
            if let Ok(obj) = repo.find_object(id) { if obj.kind == gix::object::Kind::Commit { tips.push(id.detach()); } else if let Ok(c) = obj.peel_to_commit() { tips.push(c.id); } }
        }
    }
    let s = match sorting { "date" => Sorting::DateOrder, "topo" => Sorting::TopoOrder, _ => Sorting::BreadthFirst };
    let walk = repo.rev_walk(tips).sorting(s).all().unwrap();
    let mut n = 0; let mut first = 0.0; let mut bytes = 0usize;
    for info in walk {
        let info = info.unwrap();
        let c = info.object().unwrap();
        let d = c.decode().unwrap();
        let au = c.author().unwrap(); bytes += au.name.len() + au.email.len() + d.message.len() + info.parent_ids.len();
        n += 1;
        if n == 300 { first = ms(t); if limit == Some(300) { break; } }
    }
    let _ = (bytes, open_ms);
    (n, first, ms(t))
}

fn git2_walk(repo: &str, limit: Option<usize>, topo: bool) -> (usize, f64, f64) {
    let t = Instant::now();
    let repo = git2::Repository::open(repo).unwrap();
    let mut w = repo.revwalk().unwrap();
    w.push_glob("refs/heads").unwrap();
    w.push_glob("refs/tags").unwrap();
    let mut s = git2::Sort::TIME; if topo { s |= git2::Sort::TOPOLOGICAL; }
    w.set_sorting(s).unwrap();
    let mut n = 0; let mut first = 0.0; let mut bytes = 0usize;
    for oid in w {
        let c = repo.find_commit(oid.unwrap()).unwrap();
        let a = c.author();
        bytes += a.name_bytes().len() + a.email_bytes().len() + c.summary_bytes().map(|s| s.len()).unwrap_or(0) + c.parent_count();
        n += 1;
        if n == 300 { first = ms(t); if limit == Some(300) { break; } }
    }
    let _ = bytes;
    (n, first, ms(t))
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let repo = &a[1];
    // spawn cost
    let t = Instant::now();
    for _ in 0..50 { Command::new("git").arg("--version").stdout(Stdio::null()).status().unwrap(); }
    println!("spawn git --version: {:.1} ms/proc", ms(t) / 50.0);
    let t = Instant::now();
    for _ in 0..50 { Command::new("git").args(["-C", repo, "rev-parse", "HEAD"]).stdout(Stdio::null()).status().unwrap(); }
    println!("spawn git rev-parse HEAD: {:.1} ms/proc", ms(t) / 50.0);
    let t = Instant::now();
    Command::new("git").args(["-C", repo, "for-each-ref", "--format=%(objectname) %(objecttype) %(refname) %(*objectname)"]).stdout(Stdio::null()).status().unwrap();
    println!("cli for-each-ref: {:.1} ms", ms(t));
    for round in 0..2 {
        println!("--- round {round}");
        for (o, l) in [("--date-order", Some(300)), ("--topo-order", Some(300)), ("", Some(300)), ("--date-order", None), ("", None)] {
            let r = cli(repo, l, o); println!("cli {o:14} limit={l:?}: n={} first300={:.0}ms total={:.0}ms", r.0, r.1, r.2);
        }
        for (s, l) in [("date", Some(300)), ("topo", Some(300)), ("bfs", Some(300)), ("date", None), ("bfs", None)] {
            let r = gix_walk(repo, l, s); println!("gix {s:5} limit={l:?}: n={} first300={:.0}ms total={:.0}ms", r.0, r.1, r.2);
        }
        for (topo, l) in [(false, Some(300)), (true, Some(300)), (false, None), (true, None)] {
            let r = git2_walk(repo, l, topo); println!("git2 time{} limit={l:?}: n={} first300={:.0}ms total={:.0}ms", if topo {"+topo"} else {""}, r.0, r.1, r.2);
        }
    }
}
```

</details>

Uso: `GIT_NO_LAZY_FETCH=1 rbench <ruta-al-repo>`. El repo se preparó con `git clone --bare --filter=tree:0 https://github.com/rust-lang/rust.git` y `git commit-graph write --reachable`. Para el caso sin grafo se movió `objects/info/commit-graph` fuera.
