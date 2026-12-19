# Firmas, mailmap y gitmoji: coste y fuentes

Ticket: #85 (mapa #80). Fecha de corte: 18 de diciembre de 2026.
Entorno de medida: Windows 11 Pro (10.0.26300), 16 hilos, git 2.39.1.windows.1 (Git for Windows), su gpg 2.2.29 y su OpenSSH 9.1p1.
Repos: clon de CPython (175.008 commits, `commit-graph` escrito, cabeza `bc1de6f` del 14-12-2026) y un repo de prueba en un directorio temporal: 100 commits sin firmar, 50 firmados con OpenPGP (ed25519) y 50 con SSH (ed25519).
Código analizado: `mhutchie/vscode-git-graph` en `d7f43f4` (rama `develop`) [GG0], `carloscuesta/gitmoji` en `5b1f5f5` (25-11-2026; paquete `gitmojis` 3.15.0) [GM1], `crates/ramal-git` en `7ac9da7`.

Los tiempos son medianas de 3 a 9 ejecuciones del proceso completo (salida a `/dev/null`), medidas desde Git Bash.

## Pregunta

¿Cuánto cuesta y de dónde sale lo que pide la parte de *Mensajes* del [PRD 02](../prd/02-historial-avanzado.md)?

- Estado de firma GPG/X.509/SSH: coste de `%G?` por commit, si cabe en el log o solo en el detalle, y qué pasa sin gpg en Windows.
- `.mailmap`: coste de `%aN/%aE/%cN/%cE` frente a `%an/%ae` en el log de 175k commits.
- Shortcodes gitmoji "estándar": lista canónica, licencia y cómo empaquetarla.

## Conclusiones

**Hechos**

- **Verificar una firma cuesta un proceso externo por commit firmado:** ≈ 47 ms con gpg y ≈ 64 ms con SSH (git lanza `ssh-keygen` dos veces: `-Y find-principals` y `-Y verify`). Los commits sin firmar no cuestan nada: `%G?` sobre 100 commits sin firma tarda lo mismo que sin `%G?` (71 ms frente a 78 ms).
- **En el log es inviable.** En CPython los 300 primeros commits están todos firmados (merges de GitHub), y la primera página pasa de **0,2 s a 12,4 s** con `%G?`. El 34 % del historial está firmado (59.792 de 174.867 commits), lo que daría unos **40 minutos** para el log completo.
- **En el detalle es asumible:** `git show -s` sube de 54 ms a ≈ 97 ms (GPG) o ≈ 119 ms (SSH).
- **El Git Graph original solo pide la firma en el detalle**, nunca en el log. Lo hace con `%G?`, `%GS` y `%GK`, detrás de `repository.commits.showSignatureStatus`, que viene **desactivado** por defecto [GG1][GG2].
- **Git for Windows trae su propio gpg (2.2.29), gpgsm y ssh-keygen**, y los encuentra aunque no estén en el `PATH` del usuario. Lo he comprobado con `PATH` reducido a `Git\cmd` + `System32`. "Sin gpg" solo pasa si `gpg.program` apunta a un binario que no existe. Entonces `%G?` devuelve **`N`**, igual que un commit sin firmar, y el único aviso es `error: cannot spawn …` en stderr.
- **Las firmas SSH tienen dos trampas:**
  - Sin `gpg.ssh.allowedSignersFile`, `%G?` devuelve **`N`** (no `E`), con un error en stderr.
  - Si falta `ssh-keygen`, devuelve **`B`** (firma mala) aunque la firma sea buena.
- **Mailmap no cuesta nada medible.** Con 175k commits, el log completo tarda ≈ 1,56–1,66 s con `%an`, con `%aN` o con `%aN/%aE/%cN/%cE`, y también con un `.mailmap` sintético de 2.315 entradas que reescribe 85.706 autores. Las diferencias son ruido (±5 %).
- **`%aN` aplica el mailmap siempre, aunque `log.mailmap=false`. `%an` no lo aplica nunca.** El interruptor es el placeholder, no la configuración.
- **gitmoji: la lista canónica es `packages/gitmojis/src/gitmojis.json`** de `carloscuesta/gitmoji`. Tiene **licencia MIT**, compatible con el MIT de Ramal, 75 entradas y 15 KB. Cada entrada tiene `emoji`, `entity`, `code` (`:sparkles:`), `description`, `name` y `semver` [GM1][GM2].
- **La lista de Git Graph no sirve como fuente.** Son 80 shortcodes escritos a mano: 62 de gitmoji y 18 ajenos o antiguos. Además, su licencia **prohíbe distribuir obras derivadas** [GG3][GG4].

**Recomendaciones para Ramal**

1. **Firma solo en el detalle, nunca en el log.** Se pide con un proceso aparte, en paralelo con `show` y `diff-tree`, para no retrasar el resto del detalle 45–65 ms. Formato recomendado: `git show -s --format=%G?%x00%GS%x00%GK%x00%GF%x00%GT <hash>`. En el log no se muestra nada.
2. **Ajuste "Mostrar estado de firma" activado por defecto**, en lugar del `false` de Git Graph. Solo cuesta tiempo en los commits firmados y solo al abrir su detalle.
3. **Leer stderr antes de creer el código de `%G?`:**
   - `N` con un error → "firmado, no se pudo verificar", con el motivo: falta `allowedSignersFile` o no se puede lanzar el programa.
   - `B` con `cannot spawn` → lo mismo, nunca "firma mala".
   - Para saber si un commit está firmado sin verificarlo, basta con mirar la cabecera `gpgsig` del objeto (`git cat-file commit <hash>`), que no lanza gpg.
4. **Pasar `--no-show-signature` también en `detail.rs`.** Hoy solo lo lleva `log.rs`. Con `log.showSignature=true` en la configuración del usuario, `git show -s --format=…` antepone las líneas de gpg a la salida y `parse_commit_summary` falla. Lo he reproducido; es un fallo latente de la v0.2, independiente de esta fase.
5. **Mailmap siempre activo, sin ajuste** o con uno activado por defecto. Basta con cambiar `%an/%ae` por `%aN/%aE` en `LOG_FORMAT` y `%an/%ae/%cn/%ce` por las mayúsculas en `SUMMARY_FORMAT`, sin coste medible. Si se quiere el ajuste de Git Graph (`useMailmap`), solo elige placeholders; no hay que tocar `log.mailmap`.
6. **gitmoji: copiar `gitmojis.json` en el repo, fijado a un commit.** Se carga con `include_str!` y `serde_json`, en un `HashMap<&str, &str>` de shortcode a emoji, sin dependencia de red ni de npm. La licencia MIT se conserva junto al fichero (`LICENSE-gitmoji`) y en el aviso de terceros del instalador. El regex de shortcodes debe admitir `-` (`:t-rex:`, añadido en 2026).
7. **Si "estándar" significa todos los shortcodes de GitHub** y no solo los 75 de gitmoji, la fuente es `github/gemoji` (`db/emoji.json`, MIT, ≈ 400 KB). Decídelo al detallar el PRD; gitmoji basta para lo que hace Git Graph.

## Firmas

### Qué dice git

`%G?` devuelve `G` (buena), `B` (mala), `U` (buena, validez desconocida), `X` (firma caducada), `Y` (clave caducada), `R` (clave revocada), `E` (no se puede comprobar, p. ej. falta la clave) y `N` (sin firma). `%GS` da el firmante, `%GK` la clave, `%GF` la huella, `%GP` la huella de la clave primaria, `%GT` el nivel de confianza y `%GG` el mensaje en bruto. El texto es el mismo en 2.39.1 (documentación local de Git for Windows) y en 2.54–2.56 [D1].

`gpg.format` puede ser `openpgp` (por defecto), `x509` o `ssh`. Los programas por defecto son `gpg`, `gpgsm` y `ssh-keygen`, y se cambian con `gpg.<formato>.program` [D2]. En SSH no hay niveles de confianza: si la clave está en `gpg.ssh.allowedSignersFile`, git pone la confianza en `fully` [D2].

### Qué lanza git (GIT_TRACE)

- OpenPGP: `gpg --keyid-format=long --status-fd=1 --verify <tmp> -`, un proceso por commit.
- SSH: `ssh-keygen -Y find-principals -f <allowed> -s <tmp> …` y después `ssh-keygen -Y verify -n git -f <allowed> -I <principal> -s <tmp> -`, dos procesos por commit.

Con el coste de lanzar un proceso en Windows (≈ 20 ms, [backend-git](backend-git.md)), eso explica los ≈ 47 ms y ≈ 64 ms medidos.

### Mediciones

| Caso | Tiempo |
|---|---|
| Repo de prueba, log de 200 commits sin `%G?` | 78 ms |
| Ídem con `%G?` (50 GPG + 50 SSH + 100 sin firma) | 5.280 ms |
| 100 commits sin firmar, con `%G?` | 71 ms |
| 50 commits GPG, con `%G?` | 2.392 ms (≈ 47 ms/commit) |
| 50 commits SSH, con `%G?` | 3.187 ms (≈ 64 ms/commit) |
| `git show -s` de un commit GPG, sin `%G?` | 54 ms |
| Ídem con `%G?%GS%GK%GF%GT` | 97 ms |
| Ídem en un commit SSH | 119 ms |
| CPython, primera página (300) sin `%G?` | 202 ms |
| CPython, primera página (300) con `%G?` | 12.357 ms (todo `E`: clave de GitHub no importada, ≈ 41 ms/commit) |
| 50 commits GPG con `gpg.program` inexistente | 91 ms, todo `N` |

### Sin gpg o sin configurar

| Situación | `%G?` | stderr |
|---|---|---|
| gpg de Git for Windows, `PATH` mínimo (`Git\cmd`, `System32`) | `G` | — |
| `gpg.program` apunta a un binario que no existe | `N` | `error: cannot spawn …` |
| SSH sin `gpg.ssh.allowedSignersFile` | `N` | `gpg.ssh.allowedSignersFile needs to be configured and exist…` |
| SSH, `gpg.ssh.program` inexistente | `B` | `cannot spawn …` |
| SSH con el `ssh-keygen` de Windows (`System32\OpenSSH`) | `G` | — |

El ejecutable `Git\cmd\git.exe` añade sus propios `mingw64\bin` y `usr\bin` al entorno de los hijos, así que gpg y ssh-keygen se encuentran sin que el usuario haga nada. Hay un matiz práctico: el gpg de Git for Windows usa como almacén de claves `~/.gnupg` (`gpgconf --list-dirs homedir` → `/c/Users/<usuario>/.gnupg`). Gpg4win usa otro directorio, así que quien firma con Gpg4win suele tener `gpg.program` apuntando a su gpg. Ramal no necesita saber nada de esto si se limita a llamar a git.

X.509 (`gpgsm`) no se ha medido porque no había un certificado a mano. Sigue el mismo camino, un proceso `gpgsm` por commit firmado, y Git for Windows incluye `gpgsm.exe`.

### Cómo lo hace Git Graph

- El formato del detalle añade `%G?`, `%GS` y `%GK` solo si `showSignatureStatus` está activo y git ≥ 2.4.0; si no, deja tres campos vacíos [GG1]. El formato del log no lleva nunca la firma [GG1].
- Todas las llamadas a `log` y `show` llevan `-c log.showSignature=false` [GG1].
- Solo pinta el icono si el estado es `G`, `U`, `X`, `Y`, `R`, `E` o `B`; con `N` no muestra nada. El tooltip enseña firmante y "GPG Key Id" [GG1][GG5].
- Las etiquetas firmadas se verifican aparte con `git verify-tag --raw` y se parsea el status de gpg (`GOODSIG`, `BADSIG`, `ERRSIG`…) [GG1].
- El ajuste viene a `false`: "Requires Git (>= 2.4.0) & GPG (or equivalent) to be installed" [GG2].

### Estado de Ramal

`log.rs` ya pasa `--no-show-signature`. `detail.rs` no lo pasa, y con `-c log.showSignature=true` la salida de `git show -s --format=…` empieza por `gpg: Signature made …`, lo que rompe el parseo del resumen (reproducido en el repo de prueba).

## Mailmap

### Qué dice git

`%aN`, `%aE`, `%cN` y `%cE` respetan `.mailmap`; `%an`, `%ae`, `%cn` y `%ce` no [D1]. `log.mailmap` (por defecto `true`) hace que `log` y `show` asuman `--use-mailmap` [D3]. Comprobado: con un mailmap que reescribe al autor, `%an` da el nombre original y `%aN` el canónico, tanto con `log.mailmap=true` como con `false`. `mailmap.file` y `mailmap.blob` añaden ficheros al `.mailmap` de la raíz [D2][D4].

### Mediciones (CPython, 175k commits, `--date-order --branches --tags`)

| Formato | Mailmap | Log completo |
|---|---|---|
| `%an%ae` (el `LOG_FORMAT` actual) | `.mailmap` del repo (2 entradas) | 1.564 ms |
| `%aN%aE` | ídem | 1.663 ms |
| `%an%ae` con `--no-mailmap` | — | 1.643 ms |
| `%an%ae` | sintético, 2.315 entradas (`mailmap.file`) | 1.597 ms |
| `%aN%aE` | sintético, 85.706 autores reescritos | 1.589 ms |
| `%aN%aE%cN%cE` | sintético | 1.660 ms |
| `%an%ae`, repetición de control | repo | 1.583 ms |
| Primera página (300), `%an` / `%aN` | repo | 202 / 192 ms |

Las diferencias quedan dentro de la variación entre repeticiones. El `.mailmap` de CPython es muy pequeño, así que el fichero sintético hace de caso grande.

### Cómo lo hace Git Graph

Con `useMailmap` (por defecto `false`) cambia `%an/%ae` por `%aN/%aE` en el log, el detalle y los stashes, y `%cn/%ce` por `%cN/%cE` en el detalle [GG1][GG2]. Cambiar el ajuste regenera los formatos y recarga la vista [GG1].

## gitmoji

### La lista canónica

- Repositorio `carloscuesta/gitmoji`, licencia **MIT** ("Copyright (c) 2016-2022 Carlos Cuesta") [GM2]. 16.828 estrellas y actividad en noviembre de 2026.
- Fichero `packages/gitmojis/src/gitmojis.json`, validado contra `schema.json` (JSON Schema 2020-12). Campos obligatorios: `emoji`, `entity`, `code`, `description`, `name` y `semver` (`major`, `minor`, `patch` o `null`) [GM1].
- Se publica en npm como `gitmojis`; la última versión etiquetada es la 3.15.0 (12-3-2025), con 74 entradas. `master` tiene 75 porque añade `:t-rex:` ("Code that adds backwards compatibility"), corregido el 22-10-2026 [GM3].
- `code` usa `_` (`:white_check_mark:`), salvo `:t-rex:`, que lleva guion. `name` usa guiones (`white-check-mark`). Para el mensaje importa `code`.
- 19 de los 75 emoji llevan el selector de variación U+FE0F, así que se compara y se sustituye la cadena entera, no un solo `char`.

### Git Graph

Git Graph lleva un mapa fijo de 80 shortcodes en `web/textFormatter.ts` (`EMOJI_MAPPINGS`) y el regex `/:([A-Za-z0-9-_]+):/gu`. A eso suma `customEmojiShortcodeMappings`, que añade pares shortcode → emoji desde la configuración [GG3][GG2]. De los 80, 62 están en gitmoji y 18 no: `:apple:`, `:books:`, `:card_index:`, `:checkered_flag:`, `:exclamation:`, `:green_apple:`, `:heavy_check_mark:`, `:new:`, `:ok_hand:`, `:pencil:`, `:penguin:`, `:racehorse:`, `:robot:`, `:shirt:`, `:triangular_ruler:`, `:video_game:`, `:whale:` y `:wheel_of_dharma:`. A la inversa, faltan 13 de gitmoji: `:closed_lock_with_key:`, `:monocle_face:`, `:coffin:`, `:test_tube:`, `:necktie:`, `:stethoscope:`, `:bricks:`, `:technologist:`, `:money_with_wings:`, `:thread:`, `:safety_vest:`, `:airplane:` y `:t-rex:`. La licencia de Git Graph es una MIT modificada: "Permission is NOT GRANTED to publish, distribute, sublicense, and/or sell derivative works of the Software" [GG4]. No se debe copiar su tabla.

### Empaquetado propuesto

- `crates/ramal-core/assets/gitmojis.json`, copia literal del fichero de upstream en un commit fijado, con `LICENSE-gitmoji` (el MIT de upstream) al lado. El commit de origen se anota en el aviso de terceros, porque un JSON no admite comentarios.
- Carga con `include_str!` y `serde_json` (ya es dependencia habitual) en un `OnceLock<HashMap<&'static str, &'static str>>`. Alternativa: un `build.rs` que genere un `match` o un `phf`. No hace falta para 75 entradas.
- Regex de shortcodes compatible con Git Graph (`[A-Za-z0-9_-]+`) y un ajuste de mapeos propios, si se quiere `customEmojiShortcodeMappings`.
- Para actualizar: un test que compruebe que el JSON copiado cumple el esquema y que no hay `code` duplicados, y una actualización manual cuando salga una versión nueva.

## Fuentes

- [D1] git, *pretty-formats*: `%G?`, `%GS`, `%GK`, `%GF`, `%GP`, `%GT`, `%GG`, `%aN`, `%aE`, `%cN`, `%cE`. https://git-scm.com/docs/pretty-formats (2.54.0, sin cambios hasta 2.56.1) y `git-log.html` local de 2.39.1.
- [D2] git, *git-config*: `gpg.program`, `gpg.format`, `gpg.<format>.program`, `gpg.minTrustLevel`, `gpg.ssh.allowedSignersFile`, `mailmap.file`, `mailmap.blob`. https://git-scm.com/docs/git-config y la copia local de 2.39.1.
- [D3] git, *git-log*, `log.mailmap` ("True by default"). https://git-scm.com/docs/git-log
- [D4] git, *gitmailmap*. https://git-scm.com/docs/gitmailmap
- [GG0] mhutchie/vscode-git-graph, commit `d7f43f429a9e024e896bac9fc65fdc530935c812` (rama `develop`, último push 8-7-2023).
- [GG1] `src/dataSource.ts`: `generateGitCommandFormats`, `getCommitDetailsBase`, `getTagSignature` y `GitVersionRequirement.GpgInfo = '2.4.0'` (en `src/utils.ts`). https://github.com/mhutchie/vscode-git-graph/blob/develop/src/dataSource.ts
- [GG2] `package.json`: `repository.commits.showSignatureStatus`, `repository.useMailmap` y `customEmojiShortcodeMappings`. https://github.com/mhutchie/vscode-git-graph/blob/develop/package.json
- [GG3] `web/textFormatter.ts`: `EMOJI_REGEXP` y `EMOJI_MAPPINGS`. https://github.com/mhutchie/vscode-git-graph/blob/develop/web/textFormatter.ts
- [GG4] `LICENSE` de Git Graph. https://github.com/mhutchie/vscode-git-graph/blob/develop/LICENSE
- [GG5] `web/main.ts`: `generateSignatureHtml`. https://github.com/mhutchie/vscode-git-graph/blob/develop/web/main.ts
- [GM1] carloscuesta/gitmoji, `packages/gitmojis/src/gitmojis.json` y `schema.json`, commit `5b1f5f5c1042437127cacd1f6777aa2c10306972`. https://github.com/carloscuesta/gitmoji/tree/master/packages/gitmojis/src
- [GM2] carloscuesta/gitmoji, `LICENSE` (MIT). https://github.com/carloscuesta/gitmoji/blob/master/LICENSE
- [GM3] Release v3.15.0 y el commit "Fix incorrect HTML entity for t-rex gitmoji (#2051)", 22-10-2026. https://github.com/carloscuesta/gitmoji/releases
- [GE1] github/gemoji, `db/emoji.json` (MIT, ≈ 413 KB). https://github.com/github/gemoji
- Mediciones propias, descritas arriba; el método de medida y el coste de lanzar un proceso están en [backend-git.md](backend-git.md).
