# Actualización automática en Windows

> Investigación para el ticket #154 del mapa #155 (Ramal v0.6, firma y actualizaciones). Fuentes consultadas el 22 de diciembre de 2026.
> Código leído en su versión etiquetada: cargo-packager 0.11.8 y cargo-packager-updater 0.2.3 (las que se publicaron), más la rama `main` de cargo-packager del 18-12-2026; Velopack en `main` del 21-12-2026 (último estable 1.2.161); gpui 0.3.0 desde `~/.cargo/registry`. No he compilado ni ejecutado ningún actualizador: lo que no sale del código o de la documentación va marcado como **no verificado**.

## Pregunta

¿Cómo se añade **actualización automática** a Ramal en Windows (app gpui 0.3, instalador NSIS por usuario de cargo-packager 0.11.8 en `%LOCALAPPDATA%\Ramal`, releases en GitHub)? Se comparan tres caminos (cargo-packager-updater, Velopack y uno propio) y se cubren la integración con gpui, la release y el CI, y la privacidad y la red.

## Respuesta corta

- **Las tres opciones sirven, pero cuestan cosas distintas.** cargo-packager-updater encaja con el NSIS que ya hay y usa su mismo manifiesto y su misma firma minisign, pero al instalar mata el proceso con `std::process::exit(0)`, está en plena transición incompatible y trae `reqwest` con `tokio`. Velopack es el actualizador más completo (deltas, reemplazo atómico, espera a que la app salga), pero **sustituye al NSIS** y no firma las actualizaciones con una clave propia: verifica solo el SHA-256 del feed, que llega por HTTPS. La opción propia reutiliza el NSIS, el `.sig` que ya genera `cargo packager -k` y el formato de manifiesto de cargo-packager/Tauri, con unas 300 líneas de código y dos crates pequeños.
- **Recomendación: la opción propia, con formato compatible con cargo-packager-updater.** Un `latest.json` estático en `https://github.com/fcohermoso/ramal/releases/latest/download/latest.json`, firmado con minisign en el workflow. Ramal lo comprueba en segundo plano con `ureq` y `minisign-verify` (este sin dependencias), avisa sin bloquear y, al aceptar, cierra con el camino de "Salir" que ya existe y lanza `setup.exe /S /NS /R`. Así el mecanismo no queda atado al calendario de un crate y se pueden llevar **dos claves públicas** (una de reserva, fuera de línea). Si más adelante conviene, se cambia a cargo-packager-updater sin tocar la release. La alternativa razonable es cargo-packager-updater 0.2.3 **solo para comprobar, bajar y verificar**, con el lanzamiento del instalador a cargo de Ramal.
- **El NSIS de cargo-packager ya hace casi todo lo de "modo actualización".** En `/S` o `/P` mata `ramal.exe` por nombre si sigue abierto, instala encima sin preguntar y con `/R` relanza Ramal al terminar. Ojo: en esos modos **crea el acceso directo del escritorio** salvo que se pase `/NS`, y el actualizador de cargo-packager no lo pasa ([installer.nsi, líneas 441-470 y 538-566](https://github.com/crabnebula-dev/cargo-packager/blob/%40crabnebula/packager-v0.11.8/crates/packager/src/package/nsis/installer.nsi#L441-L566)).
- **En gpui ya está casi todo:** `background_executor` para la petición, `close_window(quit = true)` en `workspace.rs` (pregunta si hay un push o un pull en marcha y cancela las acciones de red) y `App::restart`, que espera a que muera el PID y relanza ([gpui 0.3.0](https://docs.rs/gpui/0.3.0/gpui/struct.App.html#method.restart)). Los manejadores de `on_app_quit` tienen 200 ms ([`SHUTDOWN_TIMEOUT`](https://docs.rs/gpui/0.3.0/gpui/constant.SHUTDOWN_TIMEOUT.html)).
- **La clave del actualizador es un secreto nuevo.** Si se pierde, las instalaciones existentes no reciben más actualizaciones automáticas y hay que reinstalar a mano, como ya pasa de la 0.5.0 a la 0.6.0 ([Tauri](https://v2.tauri.app/plugin/updater/): "if you lose this key you will NOT be able to publish new updates to the users that have the app already installed"). Con dos claves embebidas se pierde una sin consecuencias.
- **Release:** el workflow genera el instalador, su `.sig` y el `latest.json`, y crea la release **en borrador**. Mientras es borrador, `releases/latest/download/…` no la sirve, porque "latest" es "the most recent non-prerelease, non-draft release" ([GitHub REST](https://docs.github.com/en/rest/releases/releases#get-the-latest-release)). Publicarla a mano es lo que activa la actualización.
- **Red:** la opción propia hace un GET a github.com sin identificador, cookies ni telemetría. Ninguna opción lee por defecto el proxy del sistema de Windows: `ureq` lo hace con la feature `win-system-proxy`, y la `main` de cargo-packager-updater con `system-proxy` de reqwest. Sin conexión, la comprobación falla en silencio y se reintenta en el siguiente arranque.

## 1. cargo-packager-updater

### Estado y mantenimiento

- **Versión publicada: 0.2.3, del 21-07-2025** ([crates.io](https://crates.io/crates/cargo-packager-updater)). Es "Updater for apps that was packaged by cargo-packager", del mismo repo que cargo-packager ([README](https://github.com/crabnebula-dev/cargo-packager/blob/main/crates/updater/README.md)). El repo tiene actividad (último push el 18-12-2026, 525 estrellas, 40 issues abiertas) y licencia Apache-2.0 o MIT.
- **`main` tiene cambios sin publicar, y uno rompe la compatibilidad.** Entre octubre y diciembre de 2026 entraron, a raíz de la issue [#433](https://github.com/crabnebula-dev/cargo-packager/issues/433) (revisar el actualizador contra un borrador de ENISA sobre mecanismos de actualización seguros):
  - HTTPS obligatorio en las compilaciones release, también para loopback, y sin redirecciones de https a http (#434).
  - **Metadatos firmados obligatorios** (#435): el `trusted comment` de minisign debe llevar `version:` y `timestamp:`, y la versión del manifiesto debe coincidir con la firmada. Las firmas sin `version:` se rechazan ([lib.rs en main, "Update authenticity and anti-rollback"](https://github.com/crabnebula-dev/cargo-packager/blob/main/crates/updater/src/lib.rs)).
  - reqwest 0.13 con `system-proxy` por defecto (#407, [Cargo.toml](https://github.com/crabnebula-dev/cargo-packager/blob/main/crates/updater/Cargo.toml)).
- **Consecuencia práctica:** cargo-packager 0.11.8 firma con `timestamp:…\tfile:…`, **sin `version:`** ([sign.rs en 0.11.8](https://github.com/crabnebula-dev/cargo-packager/blob/%40crabnebula/packager-v0.11.8/crates/packager/src/sign.rs#L165-L171)). El campo `version:` solo existe en `main` ([sign.rs en main](https://github.com/crabnebula-dev/cargo-packager/blob/main/crates/packager/src/sign.rs)). Hoy 0.2.3 + 0.11.8 funcionan juntos. Cuando se publique el siguiente actualizador, habrá que subir **a la vez** el cargo-packager del workflow, o las actualizaciones firmadas con 0.11.8 se rechazarán. Es una dependencia de calendario con un proyecto ajeno.

### Manifiesto

Es el mismo formato que el de Tauri ([README](https://github.com/crabnebula-dev/cargo-packager/blob/main/crates/updater/README.md#endpoint-response)): `version` (semver, con o sin `v`), `url`, `signature` (el **contenido** del `.sig`), `format` (`nsis`) y, opcionales, `notes` y `pub_date` (RFC 3339). Vale tanto la forma de una plataforma como la de `platforms["windows-x86_64"]`. Un `204` significa "no hay actualización". La URL puede llevar `{{current_version}}`, `{{target}}` y `{{arch}}`, pero con un JSON estático no hacen falta (y así no se envía la versión).

### Firma y verificación

- Se genera un par de claves minisign con `cargo packager signer generate` (con contraseña) y se firma al empaquetar con `cargo packager -k <clave>` o con la variable `CARGO_PACKAGER_SIGN_PRIVATE_KEY` (más `CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD`). Cada salida queda con su `.sig` al lado. La firma va **después** de empaquetar y firmar el código, así que firma los bytes finales del instalador ([cli/mod.rs en 0.11.8](https://github.com/crabnebula-dev/cargo-packager/blob/%40crabnebula/packager-v0.11.8/crates/packager/src/cli/mod.rs), [cli/signer/sign.rs](https://github.com/crabnebula-dev/cargo-packager/blob/%40crabnebula/packager-v0.11.8/crates/packager/src/cli/signer/sign.rs)).
- El cliente verifica con `minisign-verify` contra **una sola** clave pública (`Config::pubkey: String`) los bytes bajados en memoria, antes de escribirlos a disco ([lib.rs en 0.2.3](https://github.com/crabnebula-dev/cargo-packager/blob/%40crabnebula/updater-v0.2.3/crates/updater/src/lib.rs)). `Update::download()` devuelve los bytes ya verificados, así que se puede usar el crate solo para comprobar y bajar.
- **cargo-packager no genera el `latest.json`.** En Tauri lo genera `tauri-action` ("Tauri Action generates a static JSON file for you to use on CDNs such as GitHub Releases", [Tauri](https://v2.tauri.app/plugin/updater/)). Con cargo-packager hay que escribirlo en el workflow (unas líneas de PowerShell).
- Rotar la clave es "otra actualización": se publica una versión con la clave pública nueva firmada con la antigua. Esto no resuelve una clave robada ([lib.rs en main, "Rotating the signing key"](https://github.com/crabnebula-dev/cargo-packager/blob/main/crates/updater/src/lib.rs)).

### Cómo lanza el NSIS, qué pasa con la app abierta y el reinicio

- En Windows, `install()` guarda el `.exe` en un temporal, lanza `powershell.exe -NoProfile -WindowStyle Hidden Start-Process "<setup>" -ArgumentList /P, /R` (o `/S, /R` en modo `Quiet`) y **llama a `std::process::exit(0)`** ([lib.rs en 0.2.3, líneas 816-859](https://github.com/crabnebula-dev/cargo-packager/blob/%40crabnebula/updater-v0.2.3/crates/updater/src/lib.rs#L816-L859)). Sin `Drop`, sin `on_app_quit` y sin cancelar las acciones de Ramal. Tauri lo dice igual: "On Windows the application is automatically exited when the install step is executed due to a limitation of Windows installers" ([Tauri](https://v2.tauri.app/plugin/updater/)).
- El instalador hace el resto ([installer.nsi en 0.11.8](https://github.com/crabnebula-dev/cargo-packager/blob/%40crabnebula/packager-v0.11.8/crates/packager/src/package/nsis/installer.nsi)):
  - `/P` es el modo pasivo: solo una barra de progreso y salta todas las páginas (líneas 378-383 y `SkipIfPassive`).
  - `CheckIfAppIsRunning` busca `ramal.exe` **por nombre**. En silencioso o pasivo lo mata sin preguntar; si no puede, aborta (líneas 441-470).
  - En `/S` y `/P` crea **el acceso directo del escritorio y el del menú Inicio salvo que se pase `/NS`** (líneas 538-549). Quien borró el del escritorio lo recupera en cada actualización.
  - `/R` relanza `$INSTDIR\ramal.exe` al terminar, solo en silencioso o pasivo (líneas 556-566).
  - La página "ya está instalado, ¿desinstalar antes?" no sale en silencioso o pasivo: instala encima.
- **Modo `Passive`** (el recomendado): "a small window with a progress bar". **`Quiet`**: sin ninguna señal visible; solo sirve en instalaciones por usuario, como la de Ramal ([README](https://github.com/crabnebula-dev/cargo-packager/blob/main/crates/updater/README.md#update-install-mode-on-windows)).

### Valoración para Ramal

A favor: el mismo formato y la misma firma que la opción propia, mantenido por quien hace el NSIS. En contra: el `exit(0)` (Ramal tendría que hacer su cierre ordenado **antes** de llamar a `install()`, o lanzar el instalador por su cuenta), la transición de los metadatos firmados, una sola clave pública, `/NS` a mano en `installer_args`, y `reqwest` (en 0.2.3, 0.12 en modo *blocking*, que trae `tokio` y `hyper`) cuando Ramal hoy no compila ningún cliente HTTP (`gpui_http_client` es solo un *trait*; en Windows `cargo tree` no muestra `reqwest`).

## 2. Velopack

### Qué es y licencia

Instalador y actualizador multiplataforma escrito en Rust, con SDK para Rust (`velopack`), MIT, muy activo (último push el 21-12-2026, 2,5k estrellas). El estable es **1.2.161** (29-09-2026) y hay una 1.3.39 preliminar ([releases](https://github.com/velopack/velopack/releases), [crates.io](https://crates.io/crates/velopack)). Empaquetar exige la herramienta `vpk`, que es una herramienta de .NET: "you must have the .NET Core SDK 8 installed to use and update vpk" ([Rust](https://docs.velopack.io/getting-started/rust)). Con la misma versión que el crate ([FAQ](https://docs.velopack.io/troubleshooting/faq)). El crate usa `windows` 0.62, como gpui, y `ureq` 3 ([Cargo.toml de velopack 1.2.161](https://crates.io/crates/velopack/1.2.161/dependencies)).

### ¿Sustituye al NSIS? Por usuario, desinstalación y `%APPDATA%\Ramal`

- **Sí lo sustituye:** `vpk pack` genera su propio `Setup.exe` (o un MSI) y el formato de actualización (`.nupkg` completos y deltas). El NSIS de cargo-packager sobraría.
- **Por usuario y sin admin:** "The Setup.exe installer is per-user and installs to `%LocalAppData%\{packId}`, so it does not require elevation" ([Windows](https://docs.velopack.io/packaging/operating-systems/windows)). La estructura cambia: `%LocalAppData%\{packId}\current\ramal.exe`, un `Update.exe` y un `ramal.exe` *stub* en la raíz al que apuntan los accesos directos.
- **Es un instalador de un clic:** splash o barra de progreso, sin páginas, sin elegir idioma ni carpeta, y lanza la app al acabar salvo con `--silent` (mismo enlace). Las páginas en español y la imagen lateral del NSIS actual no tienen equivalente directo (**no verificado** si `vpk` traduce sus diálogos; el repo tiene una carpeta `locales`).
- **Desinstalación:** borra la carpeta `{packId}` entera, los accesos directos y la entrada del registro ([Uninstalling](https://docs.velopack.io/integrating/uninstalling)). Lo que está fuera sobrevive: "settings in `%AppData%\{packId}` (roaming) on Windows". **`%APPDATA%\Ramal` se conserva**, pero se pierde la casilla del NSIS actual que ofrece borrar las preferencias (`appdata-paths`). Para replicarla solo hay un *hook* `--veloapp-uninstall` que "must show no UI" ([Hooks](https://docs.velopack.io/integrating/hooks)).
- **Migrar desde el NSIS es un problema propio.** Quien tenga la 0.5.0 tiene un NSIS en `%LOCALAPPDATA%\Ramal` con su entrada en el registro. Un `packId` "Ramal" pisaría esa carpeta, y otro dejaría dos instalaciones. Haría falta desinstalar el NSIS en el *hook* de instalación o pedirlo en las notas (**no verificado**; la documentación solo cubre migraciones desde Squirrel y ClickOnce).

### Actualización, deltas y GitHub Releases

- `UpdateManager::check_for_updates` → `download_updates` → `wait_exit_then_apply_updates`, que lanza `Update.exe apply --waitPid <pid>` y **espera a que la app salga por su cuenta** (hasta 60 s), o `apply_updates_and_restart`, que sale de inmediato ([manager.rs](https://github.com/velopack/velopack/blob/main/src/lib-rust/src/manager.rs)). La primera encaja con un cierre ordenado.
- `Update.exe` sustituye la carpeta `current` entera. Si algún proceso la bloquea, intenta matarlo, ofrece un diálogo, y si no puede **relanza la versión vieja** ([Windows](https://docs.velopack.io/packaging/operating-systems/windows)).
- **Deltas:** binarios con Zstandard por fichero, encadenables (1.0.0 → 1.0.3 baja tres), y una heurística elige entre deltas y paquete completo ([Deltas](https://docs.velopack.io/packaging/deltas)). El instalador de Ramal 0.5.0 pesa 11 MB, así que el ahorro es modesto.
- **GitHub Releases:** hay `GithubSource`, que llama a `api.github.com/repos/…/releases?per_page=10` (límite sin token: 60 peticiones por hora por IP), y `HttpSource` para un sitio estático ([Update sources](https://docs.velopack.io/integrating/update-sources), [github.rs](https://github.com/velopack/velopack/blob/main/src/lib-rust/src/sources/github.rs)). En CI: `vpk download github` (para los deltas), `vpk pack` y `vpk upload github`. Según el ejemplo, `--publish` publica la release; **no verificado** que sin él quede en borrador ([GitHub Actions](https://docs.velopack.io/distributing/github-actions)).

### Firma

- **No hay firma propia de las actualizaciones.** El cliente compara el SHA-256 (o el SHA-1 si falta) del paquete con el que dice el feed `releases.{channel}.json` ([manager.rs, `verify_package_checksum`](https://github.com/velopack/velopack/blob/main/src/lib-rust/src/manager.rs)), y el feed llega por HTTPS sin firmar. La confianza es la cuenta de GitHub más TLS. Por un lado no hay clave que perder; por otro, quien publique en la release (un token del CI robado, por ejemplo) publica una actualización válida.
- **La firma Authenticode sí está integrada:** `vpk pack --signParams` (signtool) o `--azureTrustedSignFile` (Artifact Signing), que firma los binarios, `Setup.exe` y el MSI ([Signing](https://docs.velopack.io/packaging/signing)). **No verificado** que `Update.exe` compruebe el Authenticode del paquete antes de aplicarlo: no aparece en `apply_windows_impl.rs`.

### Valoración para Ramal

Es el mejor actualizador de los tres (aplica de forma atómica, espera al PID, hace deltas, sirve para macOS más adelante y su FAQ dice que no recoge telemetría). Pero cambia el instalador que el CI ya prueba (por usuario, idiomas, aviso de terceros, conservar o borrar preferencias), obliga a migrar las instalaciones NSIS existentes, mete .NET en el workflow y deja la integridad en manos de la cuenta de GitHub. Para una app de 11 MB que publica de vez en cuando, el coste supera a lo que gana.

## 3. Solución propia

### Esquema

1. **Manifiesto:** `latest.json` en cada release, con el formato de una plataforma de cargo-packager/Tauri (sección 1), para poder pasarse al crate sin cambiar la release:
   ```json
   { "version": "0.6.0", "pub_date": "2027-01-15T10:00:00Z",
     "url": "https://github.com/fcohermoso/ramal/releases/download/v0.6.0/ramal_0.6.0_x64-setup.exe",
     "signature": "<contenido de ramal_0.6.0_x64-setup.exe.sig>", "format": "nsis",
     "notes": "https://github.com/fcohermoso/ramal/releases/tag/v0.6.0" }
   ```
2. **Dónde se lee:** `https://github.com/fcohermoso/ramal/releases/latest/download/latest.json`. GitHub lo documenta para "your latest release asset that was manually uploaded" ([Linking to releases](https://docs.github.com/en/repositories/releasing-projects-on-github/linking-to-releases)), y "latest" excluye los borradores y las preliminares ([REST](https://docs.github.com/en/rest/releases/releases#get-the-latest-release)). Es mejor que la API de releases: no tiene el límite de 60 por hora ni exige `User-Agent` ("All API requests must include a valid User-Agent header", [REST](https://docs.github.com/en/rest/using-the-rest-api/getting-started-with-the-rest-api)). Si algún día hay canal de versiones previas, entonces sí hará falta la API o un segundo manifiesto.
3. **Comprobar:** GET con un tiempo límite (unos 10 s), parsear y comparar con `semver` contra `env!("CARGO_PKG_VERSION")`.
4. **Bajar y verificar:** GET de `url` a `%LOCALAPPDATA%\Ramal\updates\` o al temporal, verificar con `minisign-verify` contra **una o dos** claves públicas embebidas, y comprobar que el nombre y la versión de la URL son los del manifiesto (o añadir `version:` al *trusted comment* firmando con `minisign -t`, como hace la `main` de cargo-packager).
5. **Instalar al cerrar:** el cierre ordenado de Ramal (sección 4) y después lanzar el instalador desacoplado con **`/S /NS /R`** (o `/P /NS /R` para ver la barra de progreso). Así el NSIS mata cualquier `ramal.exe` que quede, instala encima y relanza.
6. **Authenticode como segunda capa** (depende de #153): si el instalador va firmado, se puede exigir además una firma válida de ese editor. Sin `unsafe` (el workspace tiene `unsafe_code = "forbid"`) las vías son lanzar `Get-AuthenticodeSignature` de PowerShell o un crate que envuelva `WinVerifyTrust` (**no verificado** cuál; lo resolverá la investigación de firma). No sustituye a minisign: el certificado del editor cambia al renovarse (SignPath, Certum), así que habría que comprobar el sujeto, no la huella.

### Qué hace falta en el NSIS de cargo-packager

Nada nuevo: `/S`, `/P`, `/R`, `/NS` y matar la app ya están en la plantilla de 0.11.8 (sección 1). Solo hay que **pasar `/NS`** y comprobar en CI que una instalación silenciosa encima conserva la carpeta, la entrada de "Aplicaciones instaladas" y las preferencias (sección 5). Un detalle: `KillProcess "ramal.exe"` mata **todas** las instancias por nombre, también un `ramal --askpass` lanzado por un git de Ramal. Como ese git ya se cancela al cerrar, no es un problema nuevo.

### Crates y tamaño

- `minisign-verify` 0.3.2 (MIT, **sin dependencias**, [crates.io](https://crates.io/crates/minisign-verify)). Es el mismo que usa cargo-packager-updater.
- `ureq` 3.6 (bloqueante, sin `tokio`, rustls), con la feature **`win-system-proxy`**, que lee `HKCU\…\Internet Settings` ([proxy.rs](https://github.com/algesten/ureq/blob/main/src/proxy.rs), [Cargo.toml](https://github.com/algesten/ureq/blob/main/Cargo.toml)). Por defecto solo lee `HTTP(S)_PROXY`/`ALL_PROXY` del entorno ([config.rs](https://github.com/algesten/ureq/blob/main/src/config.rs)). Alternativa: `reqwest` en *blocking* con `system-proxy` (por defecto en 0.12 y 0.13, [reqwest 0.12.28](https://github.com/seanmonstar/reqwest/blob/v0.12.28/Cargo.toml)), que trae `tokio`.
- `semver` y `serde_json` (ya los hay en el árbol). **No medido** cuánto engorda `ramal.exe`.

## 4. Integración con gpui

Lo que ya hay en Ramal y en gpui 0.3.0:

- **Comprobar en segundo plano:** `cx.background_executor().spawn(...)` con la petición bloqueante y el resultado de vuelta con `cx.spawn` / `this.update`, como `set_settings` y `save_bounds` en [`workspace.rs`](../../crates/ramal-ui/src/workspace.rs). Una petición bloqueante ocupa un hilo del *pool* mientras dura: con el tiempo límite basta.
- **Cuándo:** al arrancar (unos segundos después, para no competir con la apertura de pestañas) y/o desde "Buscar actualizaciones…" en el menú Ayuda y la paleta (`Command`). Una opción en Preferencias, con su clave en `settings.toml` ([`ramal-core::settings`](../../crates/ramal-core/src/settings.rs)) y su fila en [`preferences.rs`](../../crates/ramal-ui/src/preferences.rs). La última comprobación y la versión ignorada pueden ir en `state.json`.
- **Avisar:** un aviso no modal (banner o barra de estado) con "Ramal 0.7.0 disponible", "Novedades" (abre la release con `cx.open_url`), "Actualizar y reiniciar" y "Más tarde". Bajar en segundo plano al aceptar, o antes, es decisión del mapa.
- **Cerrar ordenadamente:** `close_window(quit = true, …)` ya pregunta "¿cancelar y cerrar?" si hay un push o un pull en marcha (`needs_close_confirmation`), cancela todas las acciones de red y llama a `cx.quit()` ([`workspace.rs`, líneas 754-781](../../crates/ramal-ui/src/workspace.rs#L754-L781)). La actualización puede **reutilizar ese camino** y lanzar el instalador solo si el cierre sigue adelante. Las pestañas ya se guardan en `state.json` y se restauran al arrancar, así que el `/R` reabre la sesión. Hay que lanzar el instalador desde un `on_app_quit` (200 ms de margen, [`SHUTDOWN_TIMEOUT`](https://docs.rs/gpui/0.3.0/gpui/constant.SHUTDOWN_TIMEOUT.html)) o justo antes de `cx.quit()`: lanzar un proceso es inmediato.
- **Reinicio:** con el NSIS no hace falta `App::restart`, porque `/R` relanza al terminar de instalar. `App::restart` en Windows lanza un PowerShell que espera a que muera el PID y arranca el ejecutable ([gpui_platform_windows 0.3.0, `platform.rs`](https://docs.rs/crate/gpui_platform_windows/0.3.0/source/src/platform.rs)). Puede servir para "Reiniciar" sin instalar o con Velopack.
- **Instancia única:** si el Ramal nuevo arrancara con el viejo todavía vivo, `instance::acquire` lo haría secundario, mandaría las rutas al viejo y se cerraría ([`main.rs`](../../crates/ramal/src/main.rs)). Con el NSIS no pasa (mata al viejo antes de instalar y relanza después), pero hay que tenerlo presente con cualquier "lanzar y salir".

## 5. Release y CI

### Generar y firmar en `instaladores.yml`

1. `cargo packager --release -p ramal` con `CARGO_PACKAGER_SIGN_PRIVATE_KEY` y `CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD` desde los *secrets* produce `ramal_X_x64-setup.exe` y `ramal_X_x64-setup.exe.sig`.
2. **Orden con la firma de código:** minisign firma bytes, así que va **después** de Authenticode. Si cargo-packager firma el código (`signCommand`), el orden ya es el correcto (empaqueta y firma el código, y después firma las salidas con minisign, [cli/mod.rs](https://github.com/crabnebula-dev/cargo-packager/blob/%40crabnebula/packager-v0.11.8/crates/packager/src/cli/mod.rs)). Si la firma de código se hace fuera (por ejemplo, un servicio que devuelve el `.exe` firmado), hay que firmar con minisign después: `cargo packager signer sign -k … <setup.exe>`.
3. Un paso de PowerShell escribe `latest.json` (versión de `Cargo.toml`, `pub_date`, URL de la etiqueta y contenido del `.sig`) y calcula el SHA-256 para las notas, como hoy.
4. `gh release create vX --draft --title … --notes-file … setup.exe setup.exe.sig latest.json` con `permissions: contents: write` solo en ese job. Al publicar el borrador a mano, `latest/download/latest.json` empieza a servir la nueva. El borrador solo lo ven quienes tienen permiso de push ("Only users with push access will receive listings for draft releases", [REST](https://docs.github.com/en/rest/releases/releases#list-releases)).

### Custodia de la clave

- Generarla una vez en local con contraseña (`cargo packager signer generate`), guardar la privada y la contraseña como *secrets* del repo (mejor en un *environment* `release` con aprobación manual) y una copia fuera de línea (gestor de contraseñas y papel). La pública va en el código.
- **Si se pierde:** las instalaciones existentes no aceptan ninguna actualización nueva. Hay que publicar una versión con clave nueva e instalarla a mano (mismo aviso que 0.5.0 → 0.6.0). **Mitigación** (solo en la opción propia): embeber dos claves públicas, la del CI y una de reserva que nunca sale del almacenamiento fuera de línea, y aceptar la firma de cualquiera de las dos. Con la de reserva se firma la versión que rota la del CI.
- **Si la roban:** sola no basta. Además hace falta publicar en la release de GitHub, porque la URL es fija. Si se sospecha, se rota con la de reserva (si la clave del CI cae, la de reserva sigue siendo de confianza).
- Velopack no tiene esta clave. Su equivalente es el token de GitHub que publica.

### Probar en CI "instalar la N y actualizar a la N+1"

- **Instalar encima (en cada ejecución):** bajar el instalador de la última release publicada (`gh release download --pattern '*-setup.exe'`), instalarlo con `/S`, escribir `settings.toml`, arrancar `ramal.exe` y ejecutar el nuevo con `/S /NS /R` **con la app abierta**. Comprobar que la vieja se cerró, la versión del `ramal.exe` (`FileVersion`, que ya pone `winresource`), una sola entrada en Aplicaciones instaladas, que no aparece acceso directo en el escritorio, que se conservan las preferencias y que Ramal se relanza. Es una ampliación natural del paso "Instalar, arrancar y desinstalar".
- **Lógica del actualizador (tests de Rust):** manifiesto y firma de prueba con una clave solo para tests, servidos desde un servidor local, que cubran: más nueva, igual, más vieja, firma inválida, firma de otra clave, segunda clave válida, JSON roto, 404 y sin red. Para eso el módulo tiene que aceptar una URL base y permitir `http://127.0.0.1` **solo en tests** (como hace la `main` de cargo-packager-updater con las compilaciones debug).
- **De punta a punta desde la app:** la release N real apunta a la URL de producción, así que solo se puede probar contra un endpoint de pruebas (una variable de entorno o una feature que no exista en release) o a mano con el borrador. Probablemente queda en la lista manual: instalar la 0.6.0 y, al publicar la 0.6.1, comprobar que avisa y actualiza.

## 6. Privacidad y red

| | Opción propia | cargo-packager-updater 0.2.3 | Velopack |
|---|---|---|---|
| A quién | `github.com` y su CDN de descargas (redirección) | El endpoint configurado (el mismo `github.com`) | `api.github.com` con `GithubSource`, o tu URL con `HttpSource` |
| Qué envía | IP y `User-Agent` (el que se elija; `ureq` pone `ureq/3.x` por defecto) | IP. Al bajar, `User-Agent: cargo-packager-updater` ([lib.rs](https://github.com/crabnebula-dev/cargo-packager/blob/%40crabnebula/updater-v0.2.3/crates/updater/src/lib.rs)); la versión solo si la URL lleva `{{current_version}}` | Con `HttpSource`, **`?localVersion=…&id=…&stagingId=<GUID persistente por instalación>`** ([http.rs](https://github.com/velopack/velopack/blob/main/src/lib-rust/src/sources/http.rs), [locator.rs](https://github.com/velopack/velopack/blob/main/src/lib-rust/src/locator.rs)). Con `GithubSource`, sin ID pero con límite de 60/h. Sin telemetría ([FAQ](https://docs.velopack.io/troubleshooting/faq)) |
| Proxy del sistema (registro de Windows) | Con la feature `win-system-proxy` de `ureq` | **No** (reqwest 0.12 sin `system-proxy`, [Cargo.toml en 0.2.3](https://github.com/crabnebula-dev/cargo-packager/blob/%40crabnebula/updater-v0.2.3/crates/updater/Cargo.toml)); solo variables de entorno. En `main` sí | Solo variables de entorno (`ureq` sin `win-system-proxy`, [download.rs](https://github.com/velopack/velopack/blob/main/src/lib-rust/src/download.rs)) |
| Certificados | rustls con las raíces que se elijan (las del sistema con `rustls-native-certs` o `platform-verifier`) | `rustls-tls-native-roots` | Raíces de Mozilla más las del sistema, "behind TLS-inspecting proxies" (download.rs) |

- **Sin conexión:** en las tres, la comprobación devuelve un error. Lo razonable es tragárselo en la comprobación automática, sin aviso ni reintentos en bucle, y mostrarlo solo en "Buscar actualizaciones…".
- **Diferencia con git:** git usa `http.proxy` y sus propias variables. Un proxy configurado solo en git no lo verá el actualizador (**no verificado** si merece la pena leer `http.proxy` global).
- **La decisión de fondo** (comprobar al arrancar con opción para desactivarlo, o solo a petición) es del mapa: es la primera conexión de Ramal que no pasa por git.

## Comparativa

| | Propia | cargo-packager-updater | Velopack |
|---|---|---|---|
| Instalador | NSIS actual | NSIS actual | El suyo (sustituye al NSIS) |
| Por usuario, sin admin | Sí | Sí | Sí (`%LocalAppData%\{packId}`) |
| Conserva `%APPDATA%\Ramal` | Sí, con opción de borrar al desinstalar | Sí, ídem | Sí, sin opción de borrar |
| Migrar a quien tiene la 0.5.0 | No hace falta | No hace falta | Sí (carpeta y registro del NSIS) |
| Integridad | minisign, 1 o 2 claves, + Authenticode opcional | minisign, 1 clave | SHA-256 del feed por HTTPS (+ Authenticode al empaquetar) |
| Cierre de la app | Ordenado, lo decide Ramal | `exit(0)` dentro de `install()` | Ordenado con `wait_exit_then_apply_updates` |
| Deltas | No | No | Sí |
| Herramientas de CI | cargo-packager | cargo-packager (en paso con el crate) | `vpk` (.NET 8 SDK) |
| Código en Ramal | Unas 300 líneas + tests | Menos, pero hay que rodear `install()` | Menos en la app, más en empaquetado |
| Riesgo de calendario | Ninguno | Cambio incompatible pendiente de publicar | Bajo (activo, MIT) |

## Recomendación

1. **Opción propia** con el formato de cargo-packager-updater: `latest.json` estático en `releases/latest/download`, `.sig` de `cargo packager -k`, `ureq` (con `win-system-proxy`) y `minisign-verify`, dos claves públicas, `/S /NS /R` al cerrar por el camino de `close_window(quit = true)`.
2. Si se prefiere no escribir el cliente HTTP: **cargo-packager-updater 0.2.3 fijado**, usado solo para `check()` y `download()`, con el lanzamiento del instalador y el cierre a cargo de Ramal. Al actualizar el crate, actualizar a la vez el cargo-packager del workflow.
3. **Velopack** solo si en el futuro pesan los deltas o un actualizador común con macOS, y asumiendo la migración desde el NSIS.

## Preguntas abiertas para el mapa

1. **Mecanismo:** propio (recomendado), cargo-packager-updater 0.2.3 solo para comprobar y bajar, o Velopack.
2. **Cuándo se comprueba:** al arrancar con opción para desactivarlo (¿activada por defecto?), o solo con "Buscar actualizaciones…". ¿Cada cuánto, si Ramal queda abierto días?
3. **Cómo se instala:** avisar y elegir; bajar en segundo plano e instalar al salir; o "Actualizar y reiniciar" ya. ¿`/S` (invisible) o `/P` (barra de progreso)? ¿"Ignorar esta versión"?
4. **Qué pasa con las acciones en marcha:** ¿reutilizar tal cual la pregunta de `close_window` ("¿cancelar y cerrar?") o no ofrecer instalar mientras haya acciones?
5. **Integridad:** ¿solo minisign, o minisign y Authenticode (según #153)? ¿Una o dos claves públicas? ¿Ligar la versión a la firma (`version:` en el *trusted comment*)?
6. **Custodia:** ¿quién genera la clave, dónde está la copia fuera de línea, *environment* de GitHub con aprobación manual para la release?
7. **Canal:** solo estable (permite `latest/download`) o también versiones previas (requiere la API o un segundo manifiesto).
8. **Release:** ¿el workflow crea el borrador con instalador, `.sig`, `latest.json` y notas, y tú lo publicas? ¿Se mantiene el SHA-256 en las notas?
9. **CI:** ¿basta con "instalar la última publicada y encima la nueva con la app abierta" más los tests de Rust, dejando el de punta a punta desde la app en la lista manual? ¿Se admite un endpoint de pruebas en algún tipo de compilación?
10. **Red:** ¿`User-Agent` genérico o con versión? ¿Leer el proxy del sistema? ¿Y el `http.proxy` de git?
11. **Aviso en la UI:** ¿banner, barra de estado o diálogo? ¿Dónde se ven las novedades (abrir la release en el navegador o mostrar `notes`)?
