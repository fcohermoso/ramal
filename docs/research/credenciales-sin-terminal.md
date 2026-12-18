# Credenciales sin terminal (Windows y macOS)

Ticket: #54 (mapa #53). Bloquea a #60. Fecha de corte: 17 de diciembre de 2026.
Windows: probado en Windows 11 Pro (10.0.26300) con git 2.39.1.windows.1 (lanzado como `C:\Program Files\Git\cmd\git.exe`), Git Credential Manager 2.0.886 (el que trae ese Git for Windows), la OpenSSH de Git for Windows (`OpenSSH_9.1p1`) y la de Windows (`OpenSSH_for_Windows_9.5p2`). El código fuente citado es de GCM v3.0.2 [C0], git `master` [G0] y OpenSSH portable / Win32-OpenSSH [S0][W0].
macOS: **solo investigación sobre fuentes, sin verificar en un Mac** (no hay Mac ni CI de macOS). Ver la sección [macOS](#macos).

## Pregunta

¿Cómo se autentica git contra un remoto cuando Ramal lo lanza en Windows sin consola (`CREATE_NO_WINDOW`), sin entrada estándar y con `GIT_TERMINAL_PROMPT=0`? Casos: GCM, HTTPS sin GCM, SSH (OpenSSH de Windows, su ssh-agent, Pageant/plink, la OpenSSH de Git for Windows), `GIT_ASKPASS` y cómo distinguir un fallo de autenticación de otros errores.

## Resumen

- **HTTPS con GCM funciona tal cual.** GCM decide si muestra su ventana mirando si la *window station* del proceso es visible, no si hay consola [C3]. Con el entorno de Ramal la ventana "Git Credential Manager" aparece (comprobado). `GIT_TERMINAL_PROMPT=0` solo le quita el modo texto [C1][C2]. Lo único que falta es que el diálogo salga **encima de Ramal**: GCM acepta `GCM_MODAL_PARENTHWND` con el `HWND` de la ventana padre, pensado justo para aplicaciones que lanzan git [C4].
- **HTTPS sin GCM** (`credential.helper` vacío, `wincred` o `store` sin credencial guardada) **falla al momento, sin colgarse**: `fatal: could not read Username for '<url>': terminal prompts disabled`, código 128 (comprobado). Es el `die()` de `git_prompt()` cuando no hay askpass y los prompts de terminal están desactivados [G1].
- **SSH con la OpenSSH de Git for Windows** (la que se usa por defecto) **nunca se cuelga**: no puede abrir `/dev/tty`, así que falla rápido con `Host key verification failed.` (host desconocido) o `Permission denied (publickey).` (clave con passphrase y sin agente). Funciona sin más con claves sin passphrase o si hay un agente accesible.
- **SSH con la OpenSSH de Windows** (`core.sshCommand` apuntando a `System32\OpenSSH\ssh.exe`) **funciona con el ssh-agent de Windows, pero se cuelga para siempre** si tiene que preguntar algo (host desconocido o passphrase). `CREATE_NO_WINDOW` da al proceso una consola oculta, Win32-OpenSSH lee de ella y nadie puede escribir ahí (comprobado: 15 s sin respuesta hasta matar el árbol). Es el caso peligroso.
- **`SSH_ASKPASS` + `SSH_ASKPASS_REQUIRE=force` sí funciona sin consola** en las dos OpenSSH (comprobado: el askpass recibe tanto la pregunta de *host key* como la de passphrase). Sin `force`, Win32-OpenSSH no usa el askpass aunque haya `DISPLAY` [W1], y la de Git for Windows solo lo usa si además hay `DISPLAY` [S1].
- **`GIT_ASKPASS` funciona sin consola para HTTPS** (git lo prueba antes que la terminal [G1]), pero **git no se lo pasa a ssh**, y si hay GCM, GCM pregunta primero con su ventana. El askpass solo entra si GCM no devuelve nada.
- **Matar el proceso no basta.** `cmd\git.exe` es un lanzador: al matarlo siguen vivos `mingw64\bin\git.exe`, `git-remote-https`, GCM o `sh.exe` + `ssh.exe`, que además mantienen abiertos los pipes de stdout/stderr. Para cancelar hace falta un **Job Object** con `KILL_ON_JOB_CLOSE`.
- **Fallo de autenticación frente a error de red:** el código de salida es siempre 128. Solo se distinguen por stderr, que con `LC_ALL=C` sale en inglés y es estable (tabla en [Clasificar errores](#clasificar-errores)).
- **macOS (sin verificar en un Mac):** por el código fuente, **nada de ssh ni de git se cuelga** por falta de terminal: una app lanzada desde Finder no tiene terminal de control, `open("/dev/tty")` falla y ssh y git fallan rápido, como la ssh de Git for Windows. HTTPS funciona con `osxkeychain` (lo trae configurado tanto el git de Apple como el de Homebrew) y con GCM, que abre su ventana porque la sesión tiene acceso gráfico. Los agentes funcionan: launchd exporta `SSH_AUTH_SOCK` a las apps gráficas. Lo que sí espera sin límite son **diálogos del sistema** (ventana de GCM, permiso o desbloqueo del llavero). `GCM_MODAL_PARENTHWND` no tiene equivalente en macOS. El `PATH` mínimo de las apps de Finder hace que git use siempre `/usr/bin/ssh` y no encuentre programas de Homebrew llamados por nombre.
- **Recomendación:** que Ramal ofrezca **su propio askpass** (modo auxiliar `ramal --askpass`, como `--rebase-todo`) y lo exporte en `GIT_ASKPASS`, `SSH_ASKPASS` y `SSH_ASKPASS_REQUIRE=force`, sin pisar lo que el usuario ya tenga definido. Sirve igual en macOS, donde no evita cuelgues pero sí permite passphrases y hosts nuevos. Además, que pase `GCM_MODAL_PARENTHWND` (solo Windows) y lance git dentro de un Job Object (Windows) o de su propio grupo de procesos (macOS). Ramal sigue sin guardar nada: el askpass devuelve la respuesta por stdout y lo que se guarde lo decide el `credential.helper` del usuario (o `UseKeychain` en la ssh de Apple).

## Cómo lanza git Ramal hoy

`command_for` (`crates/ramal-git/src/git.rs`) pone `LC_ALL=C`, `LANGUAGE=`, `GIT_TERMINAL_PROMPT=0`, stdin a `null` y, en Windows, `CREATE_NO_WINDOW` (`0x08000000`). `run()` espera con `output()`, sin timeout ni cancelación. `locate.rs` busca `Git\cmd\git.exe`, el lanzador de Git for Windows, que a su vez arranca `mingw64\bin\git.exe`.

Matiz importante de `CREATE_NO_WINDOW`: **no** quita la consola. Crea una consola nueva **sin ventana** que heredan los hijos. Por eso un programa nativo de Windows que lee de la consola (como Win32-OpenSSH) se queda esperando una entrada que nunca llegará. Las herramientas MSYS2 (la ssh de Git for Windows) no ven esa consola como tty y fallan.

## 1. HTTPS con Git Credential Manager

### Qué dice el código de GCM

- `BasicAuthentication.GetCredentialsAsync` [C2] (y lo mismo `GitHubAuthentication` [C5]):
  1. `ThrowIfUserInteractionDisabled()`: si `GCM_INTERACTIVE` / `credential.interactive` es `never` o `false`, error `Cannot prompt because user interactivity has been disabled.`
  2. Si `IsGuiPromptsEnabled && SessionManager.IsDesktopSession`, muestra la ventana (o el helper de UI).
  3. Si no, `ThrowIfTerminalPromptsDisabled()` (lee `GIT_TERMINAL_PROMPT`) y pregunta por TTY.
- `IsGuiPromptsEnabled` sale de `GCM_GUI_PROMPT` / `credential.guiPrompt`, por defecto `true`. `IsTerminalPromptsEnabled` sale solo de `GIT_TERMINAL_PROMPT` [C1].
- `WindowsSessionManager.IsDesktopSession` comprueba `WSF_VISIBLE` en la window station del proceso [C3]. Una app de escritorio la tiene, lance o no con consola.
- `GCM_MODAL_PARENTHWND`: "Specify the parent window handle (HWND) for modal dialogs on Windows... intended for use by application developers who are calling Git and/or GCM from their application" [C4]. Sin esta variable, GCM intenta usar la ventana raíz visible de la consola, que con `CREATE_NO_WINDOW` no existe.
- `GCM_INTERACTIVE`: pensado para servidores de build, "where it would be preferable to fail than to hang indefinitely" [C4].

### Qué pasa de verdad

Servidor HTTP local que responde siempre `401 Basic`, git lanzado como lo hace Ramal (arnés en el [apéndice](#apéndice-cómo-se-probó)):

| Caso | Resultado |
|---|---|
| `credential.helper=manager` (por defecto) | Aparece la ventana `git-credential-manager-ui` "Git Credential Manager". git **espera sin límite** a que el usuario responda. |
| `GCM_INTERACTIVE=never` o `-c credential.interactive=false` | 128 en ≈ 1 s: `fatal: Cannot prompt because user interactivity has been disabled.` + `fatal: could not read Username for 'http://127.0.0.1:8765': terminal prompts disabled` |
| `GCM_GUI_PROMPT=false` | 128 en ≈ 1 s: `fatal: Cannot prompt because terminal prompts have been disabled.` + la misma línea de git |
| GCM + `GIT_ASKPASS` | Sale la ventana de GCM. El askpass solo se llama cuando GCM termina sin credencial (se vio al matar GCM). |

Conclusiones:

- No hay que tocar nada para que GCM funcione: con credencial guardada no pregunta y, si no la hay, abre su ventana (incluido el flujo de navegador para GitHub, que no se probó para no usar cuentas reales).
- **No conviene poner `GCM_INTERACTIVE=never`:** rompería el primer inicio de sesión.
- La ventana de GCM no tiene dueño y puede quedar detrás de Ramal. `GCM_MODAL_PARENTHWND` lo arregla. gpui 0.3.0 implementa `HasWindowHandle` para `Window` (`gpui-0.3.0/src/window.rs`), así que el `HWND` se puede sacar con `raw-window-handle`.
- GCM manda `HEAD /` al host antes de preguntar (lo vimos en el log del servidor): es su autodetección de proveedor.

## 2. HTTPS sin GCM

| Caso | Resultado |
|---|---|
| `-c credential.helper=` (vacío, borra la lista [G2]) | 128 en ≈ 0,1 s: `fatal: could not read Username for 'http://127.0.0.1:8765': terminal prompts disabled` |
| `credential.helper=wincred` sin credencial guardada | Igual, ≈ 0,2 s |
| `credential.helper=store` sin fichero | Igual, ≈ 0,2 s |
| helper vacío + `GIT_ASKPASS=<askpass de prueba>` | El askpass recibe `Username for 'http://127.0.0.1:8765': ` y después `Password for 'http://probeuser@127.0.0.1:8765': `. El servidor recibe la cabecera `Authorization`. Con credenciales malas: 128, `fatal: Authentication failed for 'http://127.0.0.1:8765/repo.git/'` |

El orden lo fija `git_prompt()` [G1]: `GIT_ASKPASS` → `core.askPass` → `SSH_ASKPASS` y, si ninguno da respuesta, la terminal solo si `GIT_TERMINAL_PROMPT` no es falso. Si no, `die("could not read %s%s", prompt, "terminal prompts disabled")`. Antes de todo eso van los `credential.helper` [G2]. Nunca se cuelga.

## 3. SSH

Pruebas contra `git@github.com:git/git.git` con una clave de usar y tirar (`-F none -o IdentityAgent=none -o IdentitiesOnly=yes`, para no tocar las claves ni la configuración reales). GitHub rechaza esa clave siempre. Lo que se mide es si ssh pregunta, a quién y si se cuelga.

Un detalle para reproducirlo: ssh solo pide la passphrase cuando el servidor acepta la clave pública, salvo que la pública no se pueda leer sin descifrar. Por eso se usó una clave ECDSA en formato PEM cifrado y sin `.pub`. Con una ed25519 moderna, la pública va en claro dentro del fichero y ssh nunca pregunta ante un servidor que la rechaza.

| Caso | ssh de Git for Windows (9.1p1) | OpenSSH de Windows (9.5p2) |
|---|---|---|
| Host desconocido (`known_hosts` vacío) | 128 en ≈ 1 s, `Host key verification failed.` | **Se cuelga** (> 15 s) |
| Passphrase, sin agente ni askpass | 128 en ≈ 1 s, `Permission denied (publickey).` (no pregunta) | **Se cuelga** |
| `SSH_ASKPASS` sin `SSH_ASKPASS_REQUIRE` | Como sin askpass | **Se cuelga** |
| `SSH_ASKPASS` + `DISPLAY=:0` | **Usa el askpass** | **Se cuelga** |
| `SSH_ASKPASS` + `SSH_ASKPASS_REQUIRE=force` | **Usa el askpass** (host key y passphrase) | **Usa el askpass** (host key y passphrase) |
| Solo `GIT_ASKPASS` | Como sin askpass | **Se cuelga** |
| `-o BatchMode=yes` | — | 128 rápido (`Host key verification failed.` / `Permission denied (publickey).`) |

El askpass recibe la pregunta completa, por ejemplo: `The authenticity of host 'github.com (…)' can't be established.\nED25519 key fingerprint is SHA256:+DiY3wvvV6TuJJhbpZisF/zLDA0zPMSvHdkr4UvCOqU.\n…Are you sure you want to continue connecting (yes/no/[fingerprint])? ` y `Enter passphrase for key '<ruta>': `. Ninguna de las dos OpenSSH puso `SSH_ASKPASS_PROMPT` en estas preguntas.

Por qué pasa:

- En OpenSSH portable, `read_passphrase()` solo permite askpass si hay `DISPLAY`/`WAYLAND_DISPLAY` o `SSH_ASKPASS_REQUIRE=force`. Si no puede abrir `/dev/tty`, intenta el askpass, y si este no está permitido devuelve una cadena vacía [S1]. Por eso la de Git for Windows falla rápido.
- Win32-OpenSSH añade `#ifdef WINDOWS` para no lanzar el askpass por defecto si `SSH_ASKPASS` no está definida [W1]. Además, en Windows el "tty" se abre sobre la consola (oculta) que deja `CREATE_NO_WINDOW`, así que lee de ella y se bloquea.
- `SSH_ASKPASS_REQUIRE` (`never` / `prefer` / `force`) existe desde OpenSSH 8.4 [S2][S3]. Las versiones de 2026 de las dos OpenSSH lo soportan. **No se comprobó** qué OpenSSH traen las builds antiguas de Windows 10; si alguna es anterior a 8.4, ignorará la variable y seguirá colgándose.
- Git elige el ssh con `GIT_SSH_COMMAND` > `core.sshCommand` > `GIT_SSH` > `ssh` [G3]. Ramal **no debe** poner `GIT_SSH_COMMAND` (por ejemplo para forzar `BatchMode`), porque pisaría la elección del usuario. Las variables `SSH_ASKPASS*` no pisan nada.

### Agentes

- **ssh-agent de Windows** (servicio `ssh-agent`, aquí en marcha con una identidad cargada): solo lo ve la OpenSSH de Windows, por el named pipe. La `ssh-add` de Git for Windows responde `Could not open a connection to your authentication agent.` (comprobado). Quien guarda la clave en el agente de Windows necesita `core.sshCommand=C:/Windows/System32/OpenSSH/ssh.exe`, que es justo la configuración que se cuelga si hay que preguntar algo. El agente guarda las claves de forma persistente, por lo que con una clave cargada no pregunta [M1].
- **ssh-agent de Git for Windows** (unix socket vía `SSH_AUTH_SOCK`): una app lanzada desde el menú de inicio no hereda esa variable salvo que el usuario la exporte a nivel de sistema. En la práctica, Ramal no lo verá casi nunca.
- **Pageant / plink:** no estaban instalados, **no se probó**. Por el código de git: con `GIT_SSH_VARIANT` `plink`, git no añade `-batch`; solo lo añade para `tortoiseplink` [G3]. Así que plink.exe, al preguntar por una host key desconocida, probablemente lee de la consola oculta igual que Win32-OpenSSH (sin verificar). TortoisePlink pregunta con ventanas propias. Pageant da la clave sin preguntar si ya está cargada. `SSH_ASKPASS*` no afecta a plink.

## 4. ¿Askpass propio o dejarlo a los helpers?

| | Sin askpass propio | Con `ramal --askpass` |
|---|---|---|
| HTTPS + GCM | Funciona (ventana de GCM) | Igual. GCM va antes y el askpass solo actúa si GCM no responde |
| HTTPS sin GCM | Falla con "terminal prompts disabled". Ramal solo puede explicar cómo instalar o activar GCM | Pide usuario y contraseña/token en Ramal. El helper configurado (`wincred`, `store`…) puede guardarlos tras el `approve`; Ramal no |
| SSH Git for Windows, passphrase o host nuevo | Falla rápido. El usuario tiene que ir a una terminal | Funciona con `SSH_ASKPASS_REQUIRE=force` |
| SSH Windows, passphrase o host nuevo | **Cuelgue indefinido** | Funciona con `force` |
| Coste | Ninguno | Un modo auxiliar más en el binario, una vía para pasar la pregunta a la UI y diálogos de secreto, de host key y de texto |

Diseño mínimo que sale de las pruebas:

- **Contrato del askpass:** git y ssh lo llaman con la pregunta como único argumento y leen la respuesta de su stdout, terminada en salto de línea [G4][S2]. Para cancelar, sale con código ≠ 0 o sin salida: git sigue con el siguiente método y acaba en `terminal prompts disabled` [G1].
- **Tipos de pregunta que hay que reconocer:** `Username for '…': ` (texto visible), `Password for '…': ` y `Enter passphrase for key '…': ` (secreto), `…(yes/no/[fingerprint])? ` (confirmación con la huella a la vista).
- **Cómo llega a la UI:** el modo auxiliar es otro proceso. O enseña su propia ventanita, o habla con la instancia principal por un canal local (por ejemplo, un named pipe cuyo nombre y token van en una variable de entorno que solo pone Ramal). Lo segundo da diálogos dentro de la ventana de Ramal y es coherente con `--rebase-todo` (PRD 02). Esto queda para el diseño del corte.
- **No pisar al usuario:** solo exportar `GIT_ASKPASS`, `SSH_ASKPASS` y `SSH_ASKPASS_REQUIRE` si no vienen ya definidas en el entorno. Ojo: `core.askPass` del usuario queda por debajo de `GIT_ASKPASS` [G1][G4], así que habría que leerlo (`git config --get core.askPass`) y respetarlo.
- **Nada en disco:** el askpass no escribe la respuesta en ningún sitio. Encaja con "Ramal nunca guarda credenciales".

## 5. Cancelar y no dejar procesos huérfanos

Comprobado varias veces: al matar `cmd\git.exe` (lo único que conoce `std::process::Child`), siguen vivos `mingw64\bin\git.exe` → `git-remote-http` → `git-credential-manager` + `git-credential-manager-ui`, o `git.exe` → `sh.exe` → `ssh.exe`. Además:

- Con GCM, el `git.exe` huérfano continúa en cuanto se cierra la ventana de GCM e incluso llamó al askpass después.
- Los huérfanos heredan los pipes, así que `output()` / `read_to_end` en Ramal **no termina** aunque el hijo directo haya muerto. Las pruebas se quedaron bloqueadas hasta matar los `ssh.exe` a mano.
- `taskkill /T /F /PID` lo resuelve en el arnés. En Ramal lo limpio es meter cada git en un **Job Object** con `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` y cerrarlo al cancelar, que además cubre el caso de que Ramal se cierre.
- `DETACHED_PROCESS` en lugar de `CREATE_NO_WINDOW` **no** evita los cuelgues de Win32-OpenSSH (se probó). Además, los hijos de consola de un proceso sin consola reciben una consola nueva, que puede ser visible. No es una alternativa.

Aunque el askpass elimine los cuelgues conocidos, una operación de red (fetch, push, pull) necesita un botón de cancelar que mate el árbol: la ventana de GCM espera sin límite, y queda el caso de plink y de OpenSSH < 8.4.

## Clasificar errores

El código de salida de git es **128** en todos los casos probados: auth, DNS, conexión rechazada, TLS, host key. ssh sale con 255, pero git lo traduce a 128. Hay que mirar stderr. Con `LC_ALL=C`, los mensajes de git están en inglés. Los de curl y ssh no se traducen.

| Categoría | Patrón en stderr (probado salvo que se indique) |
|---|---|
| Faltan credenciales (no se pudo preguntar) | `could not read Username for '…': terminal prompts disabled` (también `Password`) |
| Credenciales rechazadas (HTTPS) | `Authentication failed for '…'` |
| GCM sin interacción | `Cannot prompt because user interactivity has been disabled.` / `Cannot prompt because terminal prompts have been disabled.` |
| SSH, clave rechazada o no disponible | `Permission denied (publickey).` (o `(publickey,password)`, etc.) |
| SSH, host desconocido o cambiado | `Host key verification failed.` (un host cambiado añade el aviso `REMOTE HOST IDENTIFICATION HAS CHANGED`, no probado) |
| DNS | `Could not resolve host: …` (HTTPS) / `ssh: Could not resolve hostname …` |
| Conexión | `Failed to connect to … Couldn't connect to server` (HTTPS) / `ssh: connect to host … Connection refused` |
| TLS | `SSL certificate problem: …` |
| Genérico de transporte SSH (acompaña a los anteriores) | `fatal: Could not read from remote repository.` |

Dos avisos:

- **GitHub responde 401 a un repo inexistente por HTTPS** (para no revelar si existe uno privado). `https://github.com/git/no-existe-zz9.git` sin helper da `could not read Username … terminal prompts disabled`, igual que un repo privado. Por SSH, un repo inexistente con clave válida da `Repository not found` (no probado aquí). La UI no debe afirmar "contraseña incorrecta" en esos casos, sino algo como "no se pudo autenticar o el repositorio no existe".
- `Could not read from remote repository.` sale en todos los fallos SSH. Clasificar por la primera línea específica, no por esa.

## macOS

> **Todo esto está sin verificar en un Mac.** No hay Mac ni CI de macOS: es lectura de código y documentación de primera mano. Cada afirmación lleva su confianza: **alta** (leído en el código que se ejecuta), **media** (documentación oficial o deducción directa del código) o **baja** (comportamiento conocido sin fuente primaria a mano, o deducción con varios pasos). Objetivo: macOS 13+ en Apple Silicon, Ramal lanzado desde Finder o el Dock.

### Entorno de partida

- **Sin terminal de control.** launchd arranca las apps gráficas fuera de cualquier sesión de terminal, así que `open("/dev/tty")` falla (`ENXIO`, "Device not configured") en Ramal y en todos sus hijos. stdin ya es `null` por `command_for`. No hay nada equivalente a la consola oculta de `CREATE_NO_WINDOW`: no existe un "tty fantasma" del que alguien pueda quedarse leyendo. Confianza **media** (comportamiento POSIX estándar; no comprobado con Ramal).
- **`PATH` mínimo.** Las apps de Finder heredan el `PATH` del dominio de launchd del usuario, que por defecto es `/usr/bin:/bin:/usr/sbin:/sbin`. Solo se cambia con `launchctl config user path …` [A5]. No incluye `/opt/homebrew/bin` ni `/usr/local/bin`. `locate.rs` ya busca git en esas rutas a mano, pero **los hijos de git siguen usando el `PATH` de Ramal**: git busca `ssh` en el `PATH` [G3], así que con el git de Homebrew se usa `/usr/bin/ssh` (el de Apple) aunque el usuario tenga la OpenSSH de Homebrew en su terminal. Lo mismo para cualquier helper o filtro configurado por nombre que viva en Homebrew (`git-lfs`, `gh`…). Confianza: el `PATH` por defecto **media-baja** (no está en el man de launchctl, es lo conocido), la búsqueda de `ssh` en el `PATH` **alta**.
- **`SSH_AUTH_SOCK` sí llega.** El agente de Apple es un LaunchAgent (`com.openssh.ssh-agent`) con `SecureSocketWithKey = SSH_AUTH_SOCK` [A2]. Según `launchd.plist(5)`, esa clave crea un socket seguro y pone su ruta en la variable, "inherited by all jobs spawned in the job's context" [A4]: las apps de Finder la heredan y el agente arranca bajo demanda. Confianza **media-alta**.
- **`DISPLAY` normalmente no está.** Excepción: si el usuario tiene XQuartz, este exporta `DISPLAY` a toda la sesión. Eso cambia el comportamiento de ssh (ver más abajo). Confianza **baja** (de memoria, sin fuente primaria a mano).
- **Qué git se usa.** `/usr/bin/git` es el *shim* de las Command Line Tools: si no están instaladas abre el diálogo de instalación del sistema (`locate.rs` ya lo evita comprobando `xcode-select -p`). El git de Apple (git 2.50.1 en `Git-155` [A6]) y el de Homebrew [H1] traen los dos un gitconfig de sistema con `credential.helper = osxkeychain`. El de Apple además pone `init.defaultBranch = main`. Confianza **alta** (leído en los ficheros que instalan).

### 1. HTTPS con `osxkeychain`

- `git-credential-osxkeychain` busca con `SecItemCopyMatching` en el llavero. Si no encuentra nada no es un error: no devuelve nada y git sigue [G5]. Confianza **alta**.
- **Con credencial guardada:** funciona sin preguntar. Si el elemento del llavero lo creó otro binario (otro git, una actualización de Homebrew que cambia la ruta del helper), macOS puede mostrar el diálogo de acceso al llavero ("… quiere usar información confidencial…", con Permitir / Permitir siempre / Denegar), o el de desbloqueo si el llavero está bloqueado. Lo pinta el sistema, no necesita terminal y **git espera sin límite** a que el usuario conteste. Confianza **baja-media** (es como funcionan las ACL del llavero clásico; no se encontró documentación de Apple que lo describa para este caso).
- Si el usuario deniega, el helper muere con `failed to get: <OSStatus>` (por ejemplo `-128`, cancelado por el usuario) [G5], git lo trata como "sin credencial" y acaba en el caso siguiente. Confianza **media** (el mensaje sale del código; el valor concreto del código de error, **baja**).
- **Cerrojo:** el helper hace `open(argv[0], O_RDONLY | O_EXLOCK)` sobre su propio binario antes de hacer nada [G5]. Dos operaciones de Ramal a la vez (por ejemplo un fetch de fondo y un push) se serializan, y si la primera está esperando el diálogo del llavero, **la segunda también se queda esperando**. Confianza **media** (el cerrojo es bloqueante porque no lleva `O_NONBLOCK`; no comprobado).

### 2. HTTPS con GCM

- Se instala con `brew install --cask git-credential-manager` o con el `.pkg` [C6]. El instalador ejecuta `git-credential-manager configure` [C7], que escribe en `~/.gitconfig` un `credential.helper =` vacío seguido de la **ruta absoluta** de GCM [C8]. El vacío borra los helpers anteriores (el `osxkeychain` del gitconfig de sistema) [G2], así que **con GCM configurado, `osxkeychain` no se usa**. Al ser ruta absoluta, el `PATH` mínimo no le afecta. Confianza **alta**.
- GCM guarda en el llavero (`GCM_CREDENTIAL_STORE` por defecto `keychain` en macOS [C4]).
- **¿Abre su ventana sin terminal?** Sí. `MacOSSessionManager.IsDesktopSession` pregunta a Security.framework (`SessionGetInfo`) si la sesión tiene `SessionHasGraphicAccess` [C9]. Una app de Finder corre en la sesión gráfica del usuario, así que sale `true` y GCM muestra su ventana (Avalonia, dentro del propio proceso de GCM [C10]) antes de mirar `GIT_TERMINAL_PROMPT` [C2]. Igual que en Windows: `GIT_TERMINAL_PROMPT=0` solo le quita el modo texto. Confianza **media-alta** (código leído; que la sesión de una app de Finder tenga ese bit es lo esperable, no comprobado).
- **Sin equivalente de `GCM_MODAL_PARENTHWND`.** La variable solo está documentada para Windows (no tiene apartado macOS/Linux) [C4] y el código lo dice explícitamente: "We only support parenting on the Windows platform at the moment" [C10]. En macOS GCM intenta ponerse delante con `Activate()`/`Focus()` y un truco de `Topmost = true; Topmost = false` porque `makeKeyAndOrderFront` "isn't working for some reason" [C10]. Es decir: la ventana de GCM es de **otro proceso**, sin dueño, y puede quedar detrás de Ramal. Confianza **alta** sobre el código; **baja** sobre lo que se ve en pantalla.
- La ventana espera sin límite, como en Windows. `GCM_INTERACTIVE=never` la quita pero rompe el primer inicio de sesión (igual que en Windows).

### 3. HTTPS sin nada guardado

Igual que en Windows, porque es código común de git [G1]: helper vacío o sin credencial → `GIT_ASKPASS` / `core.askPass` / `SSH_ASKPASS` → si no hay ninguno, `fatal: could not read Username for '…': terminal prompts disabled`, código 128, al momento. Confianza **alta**.

### 4. SSH

La ssh que usa git es `/usr/bin/ssh` (por el `PATH`, ver arriba) salvo `core.sshCommand` / `GIT_SSH_COMMAND` con ruta absoluta. La de Apple es OpenSSH portable con parches. `readpass.c` es el mismo que el de upstream [A1][S1]: la única diferencia es un `#include`. Versiones en los tags de Apple: 8.6 (`OpenSSH-268`), 9.0 (`OpenSSH-282`), 9.3, 9.4, …, 10.2 (`OpenSSH-354.120.2`) [A0]. **Todas ≥ 8.4**, así que `SSH_ASKPASS_REQUIRE` existe en todas [S3]. Qué tag corresponde a cada versión de macOS no está publicado en el repositorio; que macOS 13 traiga 9.0 es de memoria (confianza **media**).

Cómo pregunta ssh sin terminal, leyendo `read_passphrase()` [S1]:

1. `allow_askpass` solo si hay `DISPLAY` o `WAYLAND_DISPLAY`, o si `SSH_ASKPASS_REQUIRE=force`.
2. Para la passphrase y para confirmar una *host key* intenta abrir `/dev/tty`. Sin terminal de control falla y marca `use_askpass`.
3. Si el askpass no está permitido, llama a `readpassphrase()` con `RPP_REQUIRE_TTY`, que falla, y devuelve cadena vacía: **no espera nada**.

| Caso (confianza) | Resultado esperado |
|---|---|
| Clave sin passphrase o ya cargada en el agente de launchd (**media-alta**) | Funciona. `SSH_AUTH_SOCK` llega a Ramal |
| Passphrase guardada en el llavero con `UseKeychain yes` (**alta** en código) | Funciona sin preguntar: en el primer intento ssh pide la passphrase al llavero (`keychain_read_passphrase`) antes de llamar a `read_passphrase` [A1b]. `ssh-add --apple-use-keychain` / `--apple-load-keychain` guardan y cargan desde el llavero [A3] |
| Passphrase, sin agente, sin llavero, sin askpass (**alta**) | Falla rápido: cadena vacía → "no passphrase given, try next key" → `Permission denied (publickey).` Como la ssh de Git for Windows |
| Host desconocido sin askpass (**alta**) | Falla rápido: la confirmación devuelve vacío = "no" → `Host key verification failed.` |
| Con `SSH_ASKPASS` + `SSH_ASKPASS_REQUIRE=force` (**alta**) | Usa el askpass para passphrase y host key, igual que en Windows |
| `SSH_ASKPASS` sin `force` y sin `DISPLAY` (**alta**) | Como sin askpass |
| Con XQuartz (`DISPLAY` puesto) y sin `SSH_ASKPASS` (**baja**) | ssh intenta lanzar el askpass por defecto (`/usr/X11R6/bin/ssh-askpass` en `pathnames.h` [A1c], salvo que Apple lo cambie al compilar). Si no existe, falla el `exec` y devuelve vacío → falla rápido. Si el usuario instaló un `ssh-askpass` ahí, verá su ventana |
| Agentes de terceros (1Password, Secretive) vía `IdentityAgent` en `~/.ssh/config` (**baja**) | Funcionan: muestran su propia ventana de aprobación. ssh lee `~/.ssh/config` igual sin terminal |

Detalle de `UseKeychain`: cuando la passphrase la da el usuario (por terminal **o por askpass**) y es correcta, ssh la guarda en el llavero si `UseKeychain yes` [A1b][A3]. Con el askpass de Ramal, la segunda vez ya no se pregunta, y el que guarda es ssh por configuración del usuario, no Ramal. Confianza **alta** en código.

Ojo con `UseKeychain` en la OpenSSH de Homebrew: no la entiende y da error de configuración salvo `IgnoreUnknown UseKeychain`. Como Ramal usa `/usr/bin/ssh`, esto solo importa si el usuario apunta `core.sshCommand` a la de Homebrew. Confianza **media** (la opción está dentro de `#ifdef __APPLE_KEYCHAIN__` en el código de Apple [A1b]).

### 5. ¿Algo se puede colgar?

Ninguna ruta de ssh o git espera a una terminal que no existe (confianza **alta** en código). Lo que puede esperar **sin límite**:

- La ventana de GCM (por diseño), que además puede quedar detrás de Ramal.
- Los diálogos del sistema del llavero (acceso o desbloqueo) que abren `osxkeychain`, GCM o la ssh de Apple con `UseKeychain`. Y, por el cerrojo de `osxkeychain`, otras operaciones de Ramal que esperan detrás.
- Ventanas de agentes de terceros o de un `ssh-askpass` del usuario.
- El propio askpass de Ramal, si no tiene botón de cancelar.

Todas son esperas a una ventana visible, no cuelgues mudos como el de la OpenSSH de Windows. Aun así hace falta poder cancelar.

**Cancelar en macOS:** no hay Job Objects. Lo equivalente es lanzar git en su propio grupo de procesos (`std::os::unix::process::CommandExt::process_group(0)`, estable desde Rust 1.64) y cancelar con `killpg(pgid, SIGKILL)`. git, `git-remote-https`, los helpers y ssh heredan el grupo salvo que hagan `setsid` (ssh solo lo hace para el `ControlMaster` en segundo plano). El problema de los pipes es el mismo que en Windows: si queda un hijo vivo con el stderr heredado, `output()` no vuelve. Lo que **no** hay es el `KILL_ON_JOB_CLOSE`: si Ramal muere de golpe, los hijos no se matan solos (git morirá con `SIGPIPE` al escribir, pero una ventana de GCM abierta seguirá ahí). Confianza **media** (API de Rust y semántica POSIX; no comprobado con GCM).

### 6. ¿Cómo se traslada `ramal --askpass`?

- **Igual de válido**, con menos urgencia: en macOS no evita ningún cuelgue, pero es lo único que permite escribir una passphrase o aceptar un host nuevo sin salir de Ramal, y HTTPS sin GCM ni credencial guardada. Las mismas variables: `GIT_ASKPASS`, `SSH_ASKPASS`, `SSH_ASKPASS_REQUIRE=force` (todas las ssh de Apple lo soportan [A0]). Confianza **alta**.
- **Ruta del binario:** dentro del bundle (`Ramal.app/Contents/MacOS/ramal`), sacada de `std::env::current_exe()`. Las rutas con espacios no son problema: git y ssh lanzan el askpass sin shell (git con `run_command` sin `use_shell` [G1]; ssh con `execlp` [S1]). Confianza **alta**.
- **No abrir otra app:** si `ramal --askpass` creara su propia ventana, macOS lo vería como una segunda instancia (otro icono en el Dock, sin foco garantizado). Encaja mejor el canal con la instancia principal: un socket Unix con permisos `0600` en `$TMPDIR` (que en macOS es por usuario) y un token en una variable de entorno. Confianza **media** (diseño, no comprobado).
- **Sandbox:** si algún día Ramal se distribuye con App Sandbox, lanzar git y helpers del sistema deja de ser trivial. Hoy no aplica.

### 7. Patrones de stderr

Los mensajes de git, de curl y de ssh son los mismos que en Windows (mismo código, `LC_ALL=C`): la tabla de [Clasificar errores](#clasificar-errores) vale tal cual. Confianza **alta** para git y ssh. Añadidos propios de macOS:

| Categoría | Patrón (confianza) |
|---|---|
| Acceso al llavero denegado o cancelado | `failed to get: <número>` de `git-credential-osxkeychain` [G5], seguido normalmente de `could not read Username … terminal prompts disabled` (**media**) |
| Command Line Tools sin instalar (git de Apple) | Mensajes de `xcrun` / `xcode-select` en lugar de los de git (**baja**; `locate.rs` ya lo evita) |
| `UseKeychain` en una ssh que no lo entiende | `Bad configuration option: usekeychain` (**baja**) |

### Qué probar a mano cuando haya un Mac

Con Ramal lanzado desde Finder (no desde una terminal, que da tty y `PATH` completos):

1. `env` de un hijo: confirmar `PATH`, `SSH_AUTH_SOCK`, que no hay `DISPLAY` (y que sí lo hay con XQuartz) y que `open("/dev/tty")` falla.
2. HTTPS con el git de Apple y con el de Homebrew contra el servidor 401 del apéndice: sin credencial (esperado: `terminal prompts disabled` al momento) y con `GIT_ASKPASS`.
3. `osxkeychain` con un elemento creado por otro binario: ¿sale el diálogo de acceso? ¿qué escribe en stderr al denegar? Y dos operaciones a la vez mientras el diálogo está abierto (cerrojo `O_EXLOCK`).
4. GCM (cask): que abre su ventana, si queda delante o detrás de Ramal, y si el flujo de navegador de GitHub vuelve bien.
5. SSH con `/usr/bin/ssh`: host desconocido y passphrase sin agente (esperado: falla rápido, sin cuelgue), y lo mismo con `SSH_ASKPASS` + `SSH_ASKPASS_REQUIRE=force`. Comprobar si ssh pone `SSH_ASKPASS_PROMPT`.
6. Clave en el agente de launchd y con `UseKeychain yes`: funciona sin preguntar. Y que una passphrase dada por el askpass se guarda en el llavero.
7. Con XQuartz instalado: qué hace ssh sin `SSH_ASKPASS`.
8. Cancelar: `process_group(0)` + `killpg` durante una ventana de GCM y durante un askpass; comprobar que no quedan procesos ni pipes abiertos, y qué pasa con la ventana de GCM si se cierra Ramal de golpe.
9. Qué versión de OpenSSH trae realmente macOS 13 (`ssh -V`).

## Recomendación

1. **Mantener** `GIT_TERMINAL_PROMPT=0`, stdin `null` y `CREATE_NO_WINDOW`. Garantizan que git nunca intente usar una terminal. En macOS no hace falta nada más: sin terminal de control, git y ssh fallan rápido.
2. **Añadir `GCM_MODAL_PARENTHWND`** con el `HWND` de la ventana principal en las operaciones de red (solo Windows). Es barato y resuelve el caso más común (HTTPS + GCM). En macOS no hay equivalente: como mucho, avisar en la UI de que puede haber una ventana de GCM o del llavero esperando.
3. **Implementar `ramal --askpass`** y exportar `GIT_ASKPASS`, `SSH_ASKPASS` y `SSH_ASKPASS_REQUIRE=force` si el usuario no los ha definido. Es lo único que evita el cuelgue de la OpenSSH de Windows y lo que permite usar claves con passphrase y aceptar hosts nuevos sin salir de Ramal, en Windows y en macOS.
4. **Lanzar las operaciones de red dentro de un Job Object** (Windows) **o de un grupo de procesos propio** (macOS: `process_group(0)` + `killpg`), con botón de cancelar que lo cierre. Hace falta con o sin askpass: en macOS las ventanas de GCM y del llavero también esperan sin límite.
5. **Clasificar el error por stderr** con la tabla anterior y enseñar una acción concreta: configurar GCM, cargar la clave en el agente, aceptar la huella…
6. No poner `GCM_INTERACTIVE=never` ni `GIT_SSH_COMMAND`/`BatchMode`: rompen flujos que hoy funcionan o pisan la configuración del usuario.
7. **macOS: decidir el `PATH` de los hijos.** Con el `PATH` de Finder, git usa `/usr/bin/ssh` y no encuentra `git-lfs`, `gh` u otros programas de Homebrew llamados por nombre. Opciones: añadir el directorio del git elegido y `/opt/homebrew/bin` / `/usr/local/bin` al `PATH` de los hijos, o leer el `PATH` de la shell de login del usuario. No es un tema de credenciales, pero cambia qué ssh se ejecuta.

Si se quiere recortar alcance para la v0.2, el orden por valor/coste es 2 → 4 → 5 → 3. Sin el askpass, la OpenSSH de Windows sigue colgándose, pero con 4 el usuario al menos puede cancelar. macOS no cambia este orden (los releases de macOS están parados). Lo específico de macOS es el grupo de procesos en 4 y el punto 7, y todo debe verificarse en un Mac antes de darlo por bueno.

## Preguntas abiertas para el mapa

- **Canal entre `ramal --askpass` y la instancia principal:** ¿ventana propia del proceso auxiliar o diálogo dentro de Ramal mediante named pipe? Afecta también a `--rebase-todo`.
- **Builds antiguas de Windows 10:** ¿qué versión de OpenSSH traen? Si alguna es anterior a 8.4, `SSH_ASKPASS_REQUIRE` no tiene efecto. Habría que decidir si se detecta (`ssh -V`) o basta con el botón de cancelar.
- **plink/Pageant y TortoisePlink:** no se han probado. Si hay usuarios con `GIT_SSH=plink.exe`, falta verificar si se cuelga con una host key nueva.
- **macOS sin verificar:** todo el apartado [macOS](#macos) sale de leer código y documentación. Antes de publicar para macOS hay que pasar la lista de pruebas a mano de ese apartado.
- **`PATH` de los hijos en macOS:** ¿ampliarlo con rutas fijas de Homebrew o leer el de la shell de login? Afecta también a hooks y filtros (git-lfs).
- **Timeout:** ¿Ramal pone un límite de tiempo a fetch/push o se fía solo de la cancelación manual? La ventana de GCM espera sin límite por diseño.

## Fuentes

- [C0] Git Credential Manager v3.0.2 (`0d95999`): https://github.com/git-ecosystem/git-credential-manager/tree/0d95999b8fb39bd1045770fe1d69f6a2b07101d7
- [C1] `src/Core/Settings.cs` (`IsTerminalPromptsEnabled`, `IsGuiPromptsEnabled`, `IsInteractionAllowed`): https://github.com/git-ecosystem/git-credential-manager/blob/0d95999b8fb39bd1045770fe1d69f6a2b07101d7/src/Core/Settings.cs
- [C2] `src/Core/Authentication/BasicAuthentication.cs` y `AuthenticationBase.cs`: https://github.com/git-ecosystem/git-credential-manager/blob/0d95999b8fb39bd1045770fe1d69f6a2b07101d7/src/Core/Authentication/BasicAuthentication.cs , https://github.com/git-ecosystem/git-credential-manager/blob/0d95999b8fb39bd1045770fe1d69f6a2b07101d7/src/Core/Authentication/AuthenticationBase.cs
- [C3] `src/Core/Interop/Windows/WindowsSessionManager.cs` (`IsDesktopSession`): https://github.com/git-ecosystem/git-credential-manager/blob/0d95999b8fb39bd1045770fe1d69f6a2b07101d7/src/Core/Interop/Windows/WindowsSessionManager.cs
- [C4] `docs/environment.md` (`GCM_INTERACTIVE`, `GCM_GUI_PROMPT`, `GCM_MODAL_PARENTHWND`): https://github.com/git-ecosystem/git-credential-manager/blob/0d95999b8fb39bd1045770fe1d69f6a2b07101d7/docs/environment.md
- [C5] `src/GitHub/GitHubAuthentication.cs`: https://github.com/git-ecosystem/git-credential-manager/blob/0d95999b8fb39bd1045770fe1d69f6a2b07101d7/src/GitHub/GitHubAuthentication.cs
- [G0] git `master` (`2b8f67c`): https://github.com/git/git/tree/2b8f67cf026274450a444a363100d33b45040298
- [G1] `prompt.c` (`git_prompt`): https://github.com/git/git/blob/2b8f67cf026274450a444a363100d33b45040298/prompt.c
- [G2] `Documentation/gitcredentials.adoc` (helper vacío reinicia la lista; orden de búsqueda): https://github.com/git/git/blob/2b8f67cf026274450a444a363100d33b45040298/Documentation/gitcredentials.adoc
- [G3] `connect.c` (`get_ssh_command`, `determine_ssh_variant`, `-batch` solo para TortoisePlink): https://github.com/git/git/blob/2b8f67cf026274450a444a363100d33b45040298/connect.c
- [G4] `Documentation/git.adoc` (`GIT_ASKPASS`, `GIT_TERMINAL_PROMPT`): https://github.com/git/git/blob/2b8f67cf026274450a444a363100d33b45040298/Documentation/git.adoc
- [S0] OpenSSH portable (`3070801`): https://github.com/openssh/openssh-portable/tree/30708019cdd1c4c3ad26c2c5022b9ad246126873
- [S1] `readpass.c` (`read_passphrase`): https://github.com/openssh/openssh-portable/blob/30708019cdd1c4c3ad26c2c5022b9ad246126873/readpass.c
- [S2] `ssh.1` (`SSH_ASKPASS`, `SSH_ASKPASS_REQUIRE`): https://github.com/openssh/openssh-portable/blob/30708019cdd1c4c3ad26c2c5022b9ad246126873/ssh.1
- [S3] Notas de OpenSSH 8.4 (introduce `SSH_ASKPASS_REQUIRE`): https://www.openssh.com/txt/release-8.4
- [W0] Win32-OpenSSH (`PowerShell/openssh-portable`, `588d479`): https://github.com/PowerShell/openssh-portable/tree/588d479731d60973ff1a5a4e6b2b18b55667c188
- [W1] `readpass.c` de Win32-OpenSSH (bloque `#ifdef WINDOWS`): https://github.com/PowerShell/openssh-portable/blob/588d479731d60973ff1a5a4e6b2b18b55667c188/readpass.c
- [M1] Microsoft Learn, "Key-based authentication in OpenSSH for Windows" (ssh-agent de Windows): https://learn.microsoft.com/windows-server/administration/openssh/openssh_keymanagement

Fuentes de macOS:

- [C6] GCM `docs/install.md` (macOS: cask de Homebrew y `.pkg`): https://github.com/git-ecosystem/git-credential-manager/blob/0d95999b8fb39bd1045770fe1d69f6a2b07101d7/docs/install.md
- [C7] GCM `build/macos/installer/scripts/postinstall` (enlace en `/usr/local/bin` y `git-credential-manager configure`): https://github.com/git-ecosystem/git-credential-manager/blob/0d95999b8fb39bd1045770fe1d69f6a2b07101d7/build/macos/installer/scripts/postinstall
- [C8] GCM `src/Core/Application.cs` (`ConfigureAsync`: helper vacío + ruta absoluta): https://github.com/git-ecosystem/git-credential-manager/blob/0d95999b8fb39bd1045770fe1d69f6a2b07101d7/src/Core/Application.cs
- [C9] GCM `src/Core/Interop/MacOS/MacOSSessionManager.cs` (`SessionHasGraphicAccess`) y `src/Core/Interop/Posix/PosixSessionManager.cs` (`DISPLAY`/`WAYLAND_DISPLAY`): https://github.com/git-ecosystem/git-credential-manager/blob/0d95999b8fb39bd1045770fe1d69f6a2b07101d7/src/Core/Interop/MacOS/MacOSSessionManager.cs
- [C10] GCM `src/Core/UI/AvaloniaUi.cs` (parentesco solo en Windows; truco `Topmost` en macOS): https://github.com/git-ecosystem/git-credential-manager/blob/0d95999b8fb39bd1045770fe1d69f6a2b07101d7/src/Core/UI/AvaloniaUi.cs
- [G5] git `contrib/credential/osxkeychain/git-credential-osxkeychain.c` (`SecItemCopyMatching`, `O_EXLOCK`, `failed to %s: %d`): https://github.com/git/git/blob/2b8f67cf026274450a444a363100d33b45040298/contrib/credential/osxkeychain/git-credential-osxkeychain.c
- [A0] OpenSSH de Apple, tags y versiones (`OpenSSH.plist`, `openssh/version.h`): https://github.com/apple-oss-distributions/OpenSSH/tags
- [A1] `openssh/readpass.c` de Apple (`OpenSSH-354.120.2`, OpenSSH 10.2p1): https://github.com/apple-oss-distributions/OpenSSH/blob/2cc66abd7f8f1eb27d6a3074e476514194efe07e/openssh/readpass.c ; [A1b] `openssh/sshconnect2.c` (`keychain_read_passphrase`, `store_in_keychain`): https://github.com/apple-oss-distributions/OpenSSH/blob/2cc66abd7f8f1eb27d6a3074e476514194efe07e/openssh/sshconnect2.c ; [A1c] `openssh/pathnames.h` (`_PATH_SSH_ASKPASS_DEFAULT`): https://github.com/apple-oss-distributions/OpenSSH/blob/2cc66abd7f8f1eb27d6a3074e476514194efe07e/openssh/pathnames.h
- [A2] `com.openssh.ssh-agent.plist` (`SecureSocketWithKey = SSH_AUTH_SOCK`): https://github.com/apple-oss-distributions/OpenSSH/blob/2cc66abd7f8f1eb27d6a3074e476514194efe07e/com.openssh.ssh-agent.plist
- [A3] `openssh/ssh_config.5` (`UseKeychain`) y `openssh/ssh-add.1` (`--apple-use-keychain`, `--apple-load-keychain`) de Apple: https://github.com/apple-oss-distributions/OpenSSH/blob/2cc66abd7f8f1eb27d6a3074e476514194efe07e/openssh/ssh_config.5 , https://github.com/apple-oss-distributions/OpenSSH/blob/2cc66abd7f8f1eb27d6a3074e476514194efe07e/openssh/ssh-add.1
- [A4] `launchd.plist(5)`, clave `SecureSocketWithKey` (copia de las páginas de manual de Xcode): https://keith.github.io/xcode-man-pages/launchd.plist.5.html
- [A5] `launchctl(1)`, `config … path` (copia de las páginas de manual de Xcode): https://keith.github.io/xcode-man-pages/launchctl.1.html
- [A6] Git de Apple, `Git-155` (`gitconfig` con `credential.helper = osxkeychain`, `Git.plist` con git 2.50.1): https://github.com/apple-oss-distributions/Git/tree/6b2f9bfe72d6d4b5c9bcc1c2d0236c026d321cba
- [H1] Fórmula `git` de Homebrew (instala `osxkeychain` y escribe `etc/gitconfig` con `helper = osxkeychain`): https://github.com/Homebrew/homebrew-core/blob/2442a509ddc04e6987a72331cc1588cbbb70902e/Formula/g/git.rb

## Apéndice: cómo se probó

Arnés en Rust que lanza el comando igual que `command_for` y, si se pasa el tiempo, mata el árbol entero:

```rust
let mut cmd = Command::new(&a[1]);
cmd.args(&a[2..]).env("LC_ALL", "C").env("LANGUAGE", "").env("GIT_TERMINAL_PROMPT", "0")
    .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
// ... espera con try_wait(); al vencer el plazo: taskkill /T /F /PID <pid>
```

- Askpass falso (otro binario Rust): apunta la pregunta en un log y contesta `probeuser`, `no` (host key) o una passphrase de usar y tirar.
- Servidor HTTPS falso: `node` en `127.0.0.1:8765` que contesta `401` con `WWW-Authenticate: Basic` y registra si llega cabecera `Authorization`.
- Para detectar la ventana de GCM: `Get-Process git-credential*` y `MainWindowTitle` a los 6 s.
- SSH: `GIT_SSH_COMMAND="<ssh> -F none -o IdentityAgent=none -o IdentitiesOnly=yes -o PasswordAuthentication=no -o KbdInteractiveAuthentication=no -i <clave de prueba> -o UserKnownHostsFile=<vacío | claves de github.com de /meta>"` y `git ls-remote git@github.com:git/git.git`. Win32-OpenSSH exige quitar la herencia de permisos a la clave (`icacls /inheritance:r`).

No se usaron credenciales reales ni las claves del usuario. Los procesos huérfanos de las pruebas se cerraron al terminar.
