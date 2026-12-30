# PRD 05 — Fase 5 (v0.6): Microsoft Store y actualizaciones

Mapa de planificación: [Mapa: Ramal v0.6, firma y actualizaciones](https://github.com/fcohermoso/ramal/issues/155). Parte del [PRD del MVP](00-mvp.md) y de los PRD [01](01-sincronizar-y-stash.md) a [04](04-configuracion-e-integraciones.md), cuyas decisiones siguen vigentes, en particular el empaquetado de [#10](https://github.com/fcohermoso/ramal/issues/10) (NSIS por usuario con cargo-packager 0.11.8, sin admin) y [Ajustes y persistencia](https://github.com/fcohermoso/ramal/issues/14). Términos en cursiva o en negrita salen del [glosario](../../GLOSSARY.md).

## Problema

Ramal se distribuye como un instalador NSIS sin firmar. Al bajarlo, SmartScreen avisa de que es "una aplicación no reconocida", y Smart App Control, si está activo, lo bloquea. Firmarlo con Authenticode cuesta dinero cada año, y para un particular de la UE la opción que recomienda Microsoft (Artifact Signing) no existe ([investigación](../research/firma-de-codigo-en-windows.md)).

Además, Ramal no se actualiza: quien lo usa tiene que enterarse por su cuenta de que hay una versión nueva, bajarla e instalarla.

## Solución

La **v0.6.0** trae dos *canales* de distribución y un actualizador ([ADR 0009](../adr/0009-actualizador-propio-con-minisign-y-copia-de-la-store-sin-actualizador.md)):
- **Microsoft Store:** Ramal empaquetado como MSIX. Lo firma Microsoft al publicarlo, así que se instala sin avisos y sin coste, y la Store lo actualiza sola. Es la vía recomendada para la mayoría.
- **GitHub:** el instalador NSIS de siempre, **sin firmar**, para quien no quiera o no pueda usar la Store.
- **Actualizador propio, solo en la *copia NSIS*:**
  - al arrancar, y con "Buscar actualizaciones" a mano, lee un manifiesto firmado con minisign de la última release;
  - si hay una versión más nueva, lo avisa con una notificación;
  - "Instalar y reiniciar" baja el instalador, comprueba su firma, cierra Ramal de forma ordenada y lo instala encima.
- **La *copia de la Store*** tiene su propia carpeta de datos (importa una vez las preferencias de la copia NSIS), su propia *instancia única* y ningún rastro del actualizador.
- **Release:** con la etiqueta `v*`, el workflow construye el NSIS y el MSIX, los prueba, firma el instalador y el manifiesto, y deja la release de GitHub en borrador. Se publica a mano. El MSIX se sube a mano a Partner Center.

No hay firma Authenticode en esta fase: ningún certificado de pago. Sale **solo para Windows** (macOS y Linux en pausa). Quien tenga la 0.5.0 instala la 0.6.0 a mano una vez; desde ahí, la copia NSIS se actualiza sola.

Investigaciones:
- [firma-de-codigo-en-windows](../research/firma-de-codigo-en-windows.md): SignPath, Certum, Artifact Signing, Store ([#153](https://github.com/fcohermoso/ramal/issues/153));
- [actualizacion-automatica](../research/actualizacion-automatica.md): cargo-packager-updater, Velopack y solución propia ([#154](https://github.com/fcohermoso/ramal/issues/154));
- [microsoft-store-msix](../research/microsoft-store-msix.md): MSIX en CI, Partner Center y convivencia con el NSIS ([#156](https://github.com/fcohermoso/ramal/issues/156));
- [prototipo-msix](../research/prototipo-msix.md): Ramal empaquetado en el runner, git, GCM, askpass y rebase guiado desde `WindowsApps` ([#157](https://github.com/fcohermoso/ramal/issues/157)).

## Historias de usuario

### Avisar de una versión nueva

1. Como usuario de la copia NSIS, quiero que Ramal compruebe al arrancar si hay una versión más nueva, sin retrasar la apertura de las pestañas. Si la hay, sale una notificación que no se va sola: "Ramal 0.7.0 está disponible (tienes la 0.6.0)", con los botones "Instalar y reiniciar", "Novedades" y "Más tarde".
2. Como usuario, quiero que "Novedades" abra en el navegador la página de la release de esa versión, sin cerrar la notificación.
3. Como usuario, quiero que "Más tarde" (o la ✕) cierre la notificación. No vuelve a salir en esta sesión; en el próximo arranque, sí, si sigue habiendo versión nueva.
4. Como usuario, quiero "Buscar actualizaciones" en el menú Ayuda y en la paleta. Si hay versión nueva, sale la misma notificación. Si no, una notificación que se va sola: "Tienes la última versión (0.6.0)". Si falla (sin red, firma que no vale…), una notificación de error con el motivo en una línea.
5. Como usuario, quiero que la comprobación al arrancar no diga nada si falla: sin red, con un proxy que no deja pasar o con GitHub caído, Ramal arranca igual y sin avisos.
6. Como usuario, quiero que Ramal no avise de una versión preliminar ni de una que todavía está en borrador: solo de las publicadas como estables.

### Instalar y reiniciar

7. Como usuario, quiero que "Instalar y reiniciar" baje el instalador con una notificación de progreso ("Descargando Ramal 0.7.0…") y, al terminar, compruebe su firma. Si la firma no vale, no instala nada y lo dice: "La descarga no está firmada por Ramal. No se ha instalado."
8. Como usuario, quiero que, con un push, un pull o un fetch en marcha, "Instalar y reiniciar" pregunte lo mismo que al cerrar la ventana ("¿Cancelar y cerrar?"). Si digo que no, no se instala y la notificación sigue ahí.
9. Como usuario, quiero que al instalar Ramal se cierre, salga la barra de progreso del instalador, no aparezca un acceso directo nuevo en el escritorio si lo había borrado, y Ramal se vuelva a abrir solo con las mismas pestañas.
10. Como usuario, quiero que mis preferencias, el estado de los repos y las pestañas sigan igual después de actualizar.

### Preferencias y red

11. Como usuario, quiero una casilla "Buscar actualizaciones al arrancar" en Preferencias, marcada por defecto. Desmarcada, Ramal no se conecta a nada al arrancar; "Buscar actualizaciones" a mano sigue funcionando.
12. Como usuario detrás de un proxy, quiero que el actualizador use el proxy del sistema (el de Configuración › Red e Internet › Proxy), como el navegador.
13. Como usuario preocupado por la privacidad, quiero saber exactamente qué envía Ramal y a quién: un `PRIVACY.md` en el repo lo explica, y la casilla de Preferencias lo enlaza ("Qué se envía").

### Copia de la Store

14. Como usuario de la Store, quiero instalar Ramal desde la Microsoft Store sin avisos de SmartScreen y que la Store lo mantenga al día.
15. Como usuario de la Store, quiero que Ramal no me ofrezca actualizarse por su cuenta: en mi copia no existen la casilla de Preferencias ni "Buscar actualizaciones", y nunca comprueba nada al arrancar.
16. Como usuario que pasa de la copia NSIS a la de la Store, quiero que la primera vez que abra la de la Store aparezcan mis preferencias, mis repos recientes y mis pestañas. Desde ahí, cada copia guarda lo suyo.
17. Como usuario con las dos copias instaladas, quiero que cada una sea independiente: abrir una no manda el repo a la otra, aunque la otra esté abierta.
18. Como usuario de la Store, quiero abrir un repo desde un terminal con `ramal C:\ruta\al\repo`, como con la copia NSIS.
19. Como usuario de la Store, quiero que todo lo que depende de git funcione igual que en la copia NSIS: fetch y push con mis credenciales de siempre (GCM), el askpass de Ramal y el rebase guiado.
20. Como usuario de la Store, quiero que al desinstalarla desaparezcan sus datos, y que las preferencias de la copia NSIS sigan intactas.

### Release

21. Como mantenedor, quiero que la etiqueta `v*` deje una release en borrador con el instalador, su `.sig`, `latest.json` y unas notas con el SHA-256, y que el workflow haya probado antes la instalación encima de la última publicada con la app abierta. Reviso el borrador y lo publico a mano.
22. Como mantenedor, quiero que el mismo workflow genere el MSIX, lo instale, lo arranque y lo desinstale, y me lo deje como artefacto para subirlo a Partner Center.
23. Como mantenedor, quiero que la clave de firma del CI pueda rotarse con una clave de reserva que nunca sale de mi equipo, sin que nadie tenga que reinstalar a mano.

## Decisiones de implementación

### Detección del canal

- **`ramal-core::channel`**, con `Channel::{Nsis, Packaged}` y `Channel::current()`, calculado una vez al arrancar.
  - En Windows, `Packaged` si el proceso tiene identidad de paquete. Se pregunta con la API WinRT `Windows::ApplicationModel::Package::Current()` del crate `windows` 0.62 (ya en el árbol por gpui), que es segura: **`unsafe_code = "forbid"` se mantiene sin excepciones**, como en el PRD 01. Sin identidad devuelve error, y eso es `Nsis`.
  - Fuera de Windows, siempre `Nsis` (macOS y Linux no tienen canal empaquetado todavía).
  - Cualquier copia con identidad es `Packaged`, también la de prueba del CI o una instalada a mano con `Add-AppxPackage`: todas las actualiza su canal, no el `setup.exe`.
- **Decidido en el corte 1:** se usa `Package::Current()`. Compila y se llama sin `unsafe` en Ramal; no hizo falta mirar `AppxManifest.xml`.
  - Sin paquete devuelve `0x80073D54` (`APPMODEL_ERROR_NO_PACKAGE`), en unos 5 ms la primera vez. Cualquier error cuenta como `Nsis`.
  - Llamarla antes de que gpui inicie COM no estorba: `OleInitialize` en el mismo hilo sigue funcionando después.
  - `ApplicationData::LocalFolder()` no basta con la feature `Storage`: pide `Storage_Search`, que incluye `Storage`. Ninguna de las dos estaba entre las que activa gpui, así que `ramal-core` pide `ApplicationModel` y `Storage_Search`, solo para Windows. No entra ningún crate nuevo en el árbol.
  - Que un paquete instalado dé `Packaged` y su `LocalState` lo comprueba el job `msix` (corte 2).
- El askpass y el editor de rebase que lanza git desde `WindowsApps` pueden verse con o sin identidad: no importa, porque esos modos no leen el canal.

### Carpeta de datos de la copia empaquetada

- **`ramal-core::paths::config_dir()`** sustituye a las dos llamadas a `dirs::config_dir()?.join("Ramal")` de `SettingsFile::default_location` y `StateFile::default_location`:
  - `Nsis`: `%APPDATA%\Ramal`, como hoy.
  - `Packaged`: la carpeta local del paquete, `ApplicationData::Current().LocalFolder()` (`%LOCALAPPDATA%\Packages\<PFN>\LocalState`). No se virtualiza y Windows la borra al desinstalar.
- **Importación única:** al arrancar empaquetada, si en su carpeta no hay `settings.toml` ni `state.json` ni la marca `imported`, copia `settings.toml` y `state.json` de `%APPDATA%\Ramal` si existen, y escribe la marca. Si la carpeta ya tiene alguno de los dos ficheros, no copia nada, pero deja la marca igual. Con la marca no vuelve a importar nunca, aunque el usuario borre luego sus preferencias.
  - La lectura de `%APPDATA%\Ramal` desde la copia empaquetada lee el fichero real (las lecturas no se virtualizan cuando no hay copia privada). La lógica no supone que exista ninguna copia privada en `LocalCache`.
  - Un fallo al importar no impide arrancar: se arranca con lo de serie y se escribe la marca igual, para no reintentarlo en cada arranque.
  - La importación (`paths::import`) recibe las dos carpetas como parámetros, para probarla con carpetas temporales sin paquete. `config_dir()` no los necesita: solo elige una de las dos según el canal.
  - Importa solo la instancia que abre la ventana, después de `instance::acquire` y antes de `ramal_ui::run`, que es quien lee primero `state.json` y `settings.toml`. Así dos arranques a la vez no importan a la vez, y los modos askpass y editor de rebase nunca llegan ahí.
  - Si Windows no da la carpeta del paquete, Ramal arranca sin recordar nada, como ya hace sin carpeta de configuración.
- `state.json.bad` y los `.tmp` siguen en la misma carpeta que su fichero.

### Instancia única

- `instance::default_name()` pasa a depender del canal: `ramal-<usuario>` en la copia NSIS (sin cambios, así la 0.6.0 sigue hablando con una 0.5.0 que esté abierta durante la actualización manual) y `ramal-store-<usuario>` en la empaquetada.
- El askpass no cambia: ya usa su propia tubería, la que le pasa la instancia que lo lanzó en `RAMAL_ASKPASS_SOCKET`.

### Manifiesto de actualización y firma

- **Formato:** el de una plataforma de cargo-packager/Tauri, para poder pasarse algún día al crate sin cambiar la release:
  ```json
  { "version": "0.7.0", "pub_date": "2027-03-01T10:00:00Z",
    "url": "https://github.com/fcohermoso/ramal/releases/download/v0.7.0/ramal_0.7.0_x64-setup.exe",
    "signature": "<contenido de ramal_0.7.0_x64-setup.exe.sig>", "format": "nsis",
    "notes": "https://github.com/fcohermoso/ramal/releases/tag/v0.7.0" }
  ```
  - `notes` es la URL de la release; es lo que abre "Novedades".
  - `signature` es el contenido **tal cual** del `.sig` que escribe `cargo packager signer sign`: el fichero de minisign entero (sus cuatro líneas) **codificado en base64**, en una sola línea. `latest.json.sig` tiene ese mismo formato, y los `.pub` también. Un `.sig` de `minisign` a secas (texto, sin base64) no vale.
  - `format` tiene que ser `nsis`, y `url` y `notes`, `https://`. Si no, el manifiesto no es válido. Los campos que Ramal no conoce se ignoran, y `pub_date` no se lee.
  - Se lee de `https://github.com/fcohermoso/ramal/releases/latest/download/latest.json`. "latest" excluye borradores y preliminares, que es lo que pide la historia 6, y no tiene el límite de la API.
- **El manifiesto también va firmado:** `latest.json.sig` a su lado. Ramal baja los dos y verifica el manifiesto **antes** de parsearlo. Así un manifiesto manipulado no puede ni anunciar una versión ni mandar a otra URL. Si `latest.json` está pero su `.sig` no (404), es una firma no válida, no un error HTTP.
- **Firma:** minisign, generada en el CI con `cargo packager signer sign` (la misma herramienta y el mismo formato que `cargo packager -k`). El *trusted comment* que pone cargo-packager 0.11.8 es `timestamp:<n>\tfile:<nombre>`.
- **Verificación** con `minisign-verify` 0.3 contra **dos claves públicas** embebidas en `ramal-core::update` (la del CI y la de reserva); vale la firma de cualquiera de las dos. `update::verify` recibe los bytes, la firma, las claves y el nombre que tiene que llevar `file:`; sirve igual para el manifiesto y para el instalador (corte 4).
- **La versión queda atada a la firma:** el `file:` firmado del instalador tiene que ser exactamente `ramal_<version>_x64-setup.exe` con la `version` del manifiesto, y el de `latest.json.sig`, `latest.json`. Así no se puede servir un instalador viejo bien firmado con un manifiesto nuevo.
- **Comparación:** `semver`, contra `env!("CARGO_PKG_VERSION")`. Solo se avisa si la del manifiesto es mayor. Una versión con *pre-release* (`0.7.0-rc.1`) se ignora aunque llegara.
- **Rotar la clave del CI:** se publica una versión cuyo código lleva la clave nueva, firmada con la de reserva. Pasos en [Notas](#rotar-la-clave-del-ci).

### Red

- **Cliente:** `ureq` 3 bloqueante, con rustls y las raíces del sistema, y la feature `win-system-proxy` (lee el proxy de `HKCU\…\Internet Settings`; las variables `HTTPS_PROXY`/`ALL_PROXY` también valen). El `http.proxy` de git no se lee.
  - **Decidido en el corte 3:** rustls usa `ring`, no `aws-lc-rs` (el de serie de ureq 3.6), que añade una biblioteca grande en C. Las raíces del sistema vienen de `rustls-platform-verifier` (feature `platform-verifier`).
  - **Límites del proxy de ureq 3.6** (según su código): lee un `ProxyServer` simple (`servidor:puerto`), el que escribe Configuración. No entiende las listas por protocolo (`http=…;https=…`), ni los scripts de configuración (PAC) o la detección automática, ni la lista de excepciones de Windows: en los dos primeros casos se conecta directo. Las variables de entorno van antes que el registro, y `NO_PROXY` se respeta.
- **Cabeceras:** `User-Agent: Ramal/<versión>`. Nada más: ni identificador, ni sistema, ni idioma. La URL es fija y no lleva la versión.
- **Límites:** 10 s por petición para el manifiesto, y otros 10 s para su firma, contando las redirecciones; la descarga del instalador, sin límite total pero cortada si pasa 30 s sin recibir nada. Solo `https://`, y una redirección solo a `https://` (GitHub redirige las descargas a su CDN). Un manifiesto de más de 64 KiB o un instalador de más de 200 MiB se rechazan.
- **Al arrancar:** se espera 5 s tras abrir la ventana y se lanza en `background_executor`, como `save_bounds`. Una sola vez por arranque; no se repite aunque Ramal quede abierto días. La casilla se mira al cabo de los 5 s. Si antes de que termine se pide "Buscar actualizaciones", esa respuesta sustituye a la del arranque.
- **Errores:** en la comprobación al arrancar se tragan (sin aviso ni reintento). En "Buscar actualizaciones" se muestran, en una línea traducida: sin conexión, tiempo agotado, respuesta HTTP `<código>`, manifiesto no válido, firma no válida.
- **Solo en Windows:** en macOS y Linux no hay instalador que anunciar, así que ahí no se comprueba nada ni existen el comando y la casilla, igual que en la copia empaquetada.

### Instalar y reiniciar

- **Descarga:** a `%LOCALAPPDATA%\Ramal\updates\ramal_<v>_x64-setup.exe` (dentro de la carpeta de instalación del NSIS, que es del usuario). Se verifica la firma sobre los bytes descargados **antes** de escribir el nombre final (`.part` y renombrado). Al arrancar se borra lo que quede en `updates\`.
  - **Decidido en el corte 4:** la verificación lee el `.part` ya escrito, que es lo que se va a ejecutar. Si no vale, se borra. Un instalador que ya está en `updates\` con su nombre y su firma buena no se baja otra vez: es lo que pasa al decir que no en la pregunta y volver a "Instalar y reiniciar".
  - Un fichero `lock` en `updates\`, bloqueado desde que empieza la descarga hasta que Ramal se cierra (o el usuario dice que no), impide que otro Ramal limpie o baje a la vez. El sistema lo suelta si el proceso muere.
  - La limpieza espera 5 s, como la comprobación, para que el instalador que acaba de relanzar Ramal ya haya terminado. Lo que no se pueda borrar se queda para el próximo arranque, sin avisos. Si no queda nada, borra también la carpeta: el desinstalador del NSIS solo borra la de Ramal si está vacía.
- **Cierre:** se reutiliza el camino de `close_window(quit = true)`: si `needs_close_confirmation` pregunta "¿Cancelar y cerrar?"; si se cancela, no se instala. Si sigue, cancela las acciones de red, guarda `state.json` y, justo antes de `cx.quit()`, lanza el instalador desacoplado.
  - **Decidido en el corte 4:** al cerrar la ventana, un fetch se cancela sin preguntar (PRD 01, historia 7). Al instalar sí se pregunta, como pide la historia 8, con el mismo diálogo y los mismos botones, pero con un texto que nombra el fetch. El fetch periódico no cuenta.
  - Si el instalador no arranca, Ramal no se cierra y lo dice. Las acciones de red ya se han cancelado.
- **Instalador:** `setup.exe /P /NS /R`, que la plantilla NSIS de cargo-packager 0.11.8 ya entiende sin cambios:
  - `/P`: modo pasivo, solo la barra de progreso;
  - `/NS`: sin crear accesos directos nuevos;
  - `/R`: relanza `ramal.exe` al terminar.
  - El instalador mata por nombre cualquier `ramal.exe` que quede (un askpass huérfano incluido) e instala encima, conservando la entrada de Aplicaciones instaladas y `%APPDATA%\Ramal`.
- **Sin "Saltar esta versión":** "Más tarde" basta, porque solo se comprueba al arrancar.
- La notificación de progreso se puede cerrar; la descarga sigue y, al terminar, pasa a la pregunta de cierre (si hace falta) y a instalar. "Instalar y reiniciar" dos veces seguidas no baja dos veces.

### Interfaz

- **Notificación de versión nueva:** `Notification` del Kit con `autohide(false)`, título "Ramal 0.7.0 está disponible", mensaje "Tienes la 0.6.0." y `content` propio con los tres botones (la notificación del Kit solo trae un botón de acción). Un `id` fijo, para que "Buscar actualizaciones" no apile dos.
- **Comandos** (tabla común del [ADR 0005](../adr/0005-comandos-como-acciones-de-gpui-con-una-tabla-comun.md)):
  - `CheckForUpdates` ("Buscar actualizaciones"), global, en el menú Ayuda encima de "Acerca de Ramal" y en la paleta (alias: "update", "actualizar", "version"). En la copia empaquetada no se registra: no sale ni en el menú ni en la paleta.
  - `InstallUpdate`, interno, lo lanza el botón de la notificación; no sale en la paleta. La notificación de la versión sigue ahí mientras baja y si se dice que no.
- **Preferencias**, debajo del idioma (la ventana no tiene secciones, así que no hay "General"): la casilla "Buscar actualizaciones al arrancar" con el enlace "Qué se envía" (abre `PRIVACY.md` en GitHub). En la copia empaquetada no existe la fila.
- **Acerca de Ramal:** añade el canal debajo de la versión: "Instalado desde GitHub" o "Instalado desde Microsoft Store". El canal llega al `Workspace` en `WorkspaceConfig::channel`, para que los tests lo inyecten.

### Persistencia

- `settings.toml`: `check_for_updates = true|false` en la raíz, por defecto `true`. Un `settings.toml` de la 0.5 sin la clave la toma como `true`. En la copia empaquetada se lee y se escribe igual pero no se usa (el fichero es el mismo formato en los dos canales).
- `state.json`: nada nuevo.

### Release y CI

- **`instaladores.yml`, job `windows`**, tras el paso actual "Instalar, arrancar y desinstalar":
  1. **Firmar:** si existen los secretos `CARGO_PACKAGER_SIGN_PRIVATE_KEY` y `CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD`, `cargo packager signer sign` firma el instalador y, tras escribirlo, `latest.json`. Sin secretos (un `workflow_dispatch` en un fork) se salta la firma y la release.
  2. **`latest.json`:** un paso de PowerShell con la versión de `Cargo.toml`, `pub_date`, la URL de la etiqueta y el contenido del `.sig`.
  3. **Actualizar encima:** bajar el instalador de la última release publicada (`gh release download`), instalarlo con `/S`, escribir un `settings.toml`, arrancar `ramal.exe` y ejecutar el nuevo con `/S /NS /R` **con la app abierta**. Comprobar que la vieja se cierra, que `ramal.exe` tiene la versión nueva (`FileVersion`), que hay una sola entrada en Aplicaciones instaladas, que no aparece acceso directo en el escritorio, que `settings.toml` sigue igual y que Ramal se relanza. Mientras la última publicada sea la 0.5.0 se prueba desde ella; da igual que no tenga actualizador.
  4. **Comprobar lo firmado:** que existen los dos `.sig`, que `latest.json` tiene la versión de la etiqueta y que su `url` apunta al instalador de esa etiqueta. Ramal no gana ningún modo oculto para verificar desde la línea de órdenes: la verificación se prueba con los tests de Rust.
  - **Decidido en el corte 5:**
    - El orden es: comprobar la versión (lo primero, antes de compilar), empaquetar, "Instalar, arrancar y desinstalar", "Actualizar encima", firmar y comprobar lo firmado. Así solo se firma lo que ya ha pasado las pruebas.
    - La etiqueta tiene que ser `v` más la versión de `Cargo.toml`; si no, el workflow falla antes de compilar.
    - Los secretos solo están en el `env` del paso que firma, que hace las dos firmas y escribe `latest.json` entre medias. Con uno solo de los dos secretos, falla.
    - `crates/ramal-core/tests/release.rs` comprueba lo firmado con `update::check`, `install::download` y `PUBLIC_KEYS`, sirviendo los ficheros reales desde `127.0.0.1`. Está ignorado por defecto; el workflow lo lanza con `--include-ignored` y la carpeta en `RAMAL_RELEASE_DIR`, y sin ella o sin los ficheros falla. Una firma hecha con una clave que Ramal no lleva para el workflow.
    - En "Actualizar encima" se borra el acceso directo del escritorio que deja la versión publicada, y se comprueba que el instalador nuevo no lo vuelve a crear.
    - Lo firmado solo se sube como artefacto (`ramal-release`) con una etiqueta: lo de una rama no sale de la máquina.
- **Job `msix`**, tras el job `windows` y con su mismo `target/release/ramal.exe`:
  - **decidido en el corte 2:** es un job aparte (`needs: windows`) que recibe el exe como artefacto `ramal-exe`, de un día. No se compila dos veces, los pasos del NSIS no cambian y las pruebas empiezan en una máquina sin restos de la copia NSIS, que es lo que necesita la de la importación. A cambio, si fallan las comprobaciones del NSIS no hay MSIX;
  - plantilla `crates/ramal/msix/AppxManifest.xml` (la de la [investigación](../research/microsoft-store-msix.md#22-manifiesto) con `MinVersion="10.0.19045.0"`), con la versión `x.y.z.0` (la que lleva `ramal.exe`) y la identidad sustituidas en el job. La plantilla es un XML válido con la identidad de prueba ya escrita;
  - logos PNG versionados en `crates/ramal/icons/msix/`, generados con `icons/build.mjs` desde `icon.svg`;
  - identidad desde las variables del repo `MSIX_IDENTITY_NAME`, `MSIX_PUBLISHER` y `MSIX_PUBLISHER_DISPLAY_NAME` (no son secretos). Sin variables, una identidad de prueba (`fcohermoso.RamalPrueba`, `CN=RamalPrueba`), para que el job funcione antes de reservar el nombre. Con solo una o dos de las tres, el job falla: saldría un paquete que la Store rechaza;
  - `MakeAppx pack /h SHA256`, copia firmada con un certificado efímero de `New-SelfSignedCertificate` en `LocalMachine\TrustedPeople`, `Add-AppxPackage`, y las comprobaciones del prototipo: instala; lleva `THIRD-PARTY-NOTICES.txt`; abre la ventana por el alias y por `shell:AppsFolder`; el alias pasa una ruta (título "repo — Ramal"); `GIT_SEQUENCE_EDITOR` y `GIT_EDITOR` con el `ramal.exe` de `WindowsApps`; un `settings.toml` y un `state.json` en `%APPDATA%\Ramal` aparecen importados en `LocalState` con la marca `imported`, la pestaña del `state.json` se abre y los originales no cambian; no se importa dos veces; escucha en la tubería `ramal-store-<usuario>`; se desinstala del todo, con su carpeta de datos. En el runner Ramal corre con integridad alta y `AppData` no se virtualiza: lo que vea un usuario normal se comprueba a mano;
  - sube como artefacto `ramal-msix` el `.msix` **sin firmar** (el que va a Partner Center).
- **Job `release`**, solo con etiqueta `v*` y tras los dos anteriores, con `permissions: contents: write` solo en él: `gh release create vX --draft --title "Ramal X" --notes-file …` con `ramal_X_x64-setup.exe`, su `.sig`, `latest.json` y `latest.json.sig`. Las notas salen del cuerpo de la PR de la versión, como hasta ahora, más el SHA-256 del instalador.
  - **Decidido en el corte 5:**
    - Con etiqueta y sin secretos, el job `release` falla y dice por qué, para que no parezca que hay release; los otros dos quedan en verde. En una rama se salta.
    - El job solo crea. Si la etiqueta ya tiene una release, publicada o en borrador, falla sin tocarla. Para rehacer un borrador se borra a mano y se relanza el job: así no se pierden las notas retocadas.
    - Las notas las saca `.github/scripts/notas-release.ps1` del apartado "## Notas de la versión", el último del cuerpo de la PR. Mira la PR del commit etiquetado y, si no lo tiene, la que subió la versión en `Cargo.toml`. Rellena la línea "SHA-256 del instalador:" o la añade. Si ninguna PR lo tiene, el borrador sale solo con el SHA-256 y un aviso.
    - Con la identidad de prueba en el MSIX, el borrador empieza con un aviso para el mantenedor, que se quita antes de publicar. No falla: la release de GitHub no lleva el MSIX.
    - El workflow solo tiene permiso de lectura; `contents: write`, solo este job, que además lee las PR.
- **Al publicar el borrador**, `releases/latest/download/latest.json` empieza a servir la nueva versión y las copias NSIS se enteran en su próximo arranque. La copia de la Store, cuando Microsoft certifica el envío (hasta tres días hábiles): no se sincronizan.

### Privacidad

- **`PRIVACY.md`** en la raíz del repo, en inglés y español, enlazado desde la Store, desde Preferencias y desde el README. Dice:
  - Ramal no recoge datos de uso ni tiene telemetría.
  - Lo único que Ramal hace en red por su cuenta es leer `latest.json` y su firma de GitHub (y bajar el instalador si se acepta), en la copia de GitHub y si la casilla está marcada o se pide a mano. Envía la IP (la ve GitHub) y `User-Agent: Ramal/<versión>`. Enlaza la política de privacidad de GitHub.
  - Todo lo demás que sale a la red lo hace git, a los remotos que configura el usuario, y los enlaces que abre el navegador.
  - La copia de la Store no se conecta a nada por su cuenta; la actualiza la Store.

## Decisiones de tests

Las del MVP y de los PRD 01 a 04, más:

- **Actualizador** (`ramal-core/tests/update.rs`), con una clave minisign **solo para tests** (las dos públicas de producción no se tocan; el módulo acepta las claves y la URL base como parámetros) y un servidor HTTP local en un hilo (`127.0.0.1`, permitido solo con un `Endpoint` construido en tests; el de producción es una constante `https://`):
  - versión más nueva, igual, más vieja y *pre-release*;
  - firma del manifiesto: válida con la clave A, válida con la clave B, de una tercera clave, ausente y manipulada (un byte cambiado en `latest.json`);
  - firma del instalador: válida, de otra clave, y un `file:` firmado que no coincide con la versión del manifiesto;
  - JSON roto, campos que faltan, una `url` `http://`, manifiesto de más de 64 KiB;
  - 404, 500, tiempo agotado (el servidor no contesta) y sin red (un puerto cerrado);
  - descarga cortada a medias: no queda el nombre final, solo `.part`, y la siguiente vez se borra;
  - descarga que se para, instalador demasiado grande (con y sin `Content-Length`), limpieza con una descarga en curso y con un fichero abierto (`ramal-core/tests/install.rs`).
- **Canal** (`ramal-core`): sin paquete, `Channel::current()` es `Nsis` (el CI de Rust no corre empaquetado). Lo empaquetado se prueba en el job `msix`.
- **Carpeta e importación** (`ramal-core/tests/paths.rs`), con carpetas temporales: importa los dos ficheros, uno solo, ninguno; no reimporta con la marca; no pisa una carpeta que ya tiene `settings.toml`; un `state.json` que no se puede leer se copia igual (lo moverá a `.bad` el arranque, como hoy).
- **Instancia** (`ramal-core/tests/instance.rs`): los dos nombres de canal son distintos y una instancia en uno no recibe las rutas mandadas al otro.
- **Persistencia** (`ramal-core/tests/settings.rs`): ida y vuelta de `check_for_updates`; un `settings.toml` de la 0.5 da `true`.
- **UI** (`ramal-ui/tests/update.rs`, con el `TestAppContext` de gpui y un comprobador falso inyectado en el `Workspace`):
  - con versión nueva al arrancar sale la notificación con los tres botones; "Novedades" abre la URL de la release (`TestAppContext::opened_url`) y la notificación sigue; "Más tarde" la cierra;
  - un error al arrancar no saca nada; el mismo error con `CheckForUpdates` saca la notificación de error;
  - "Tienes la última versión" con la misma versión;
  - con la casilla desmarcada no se llama al comprobador al arrancar;
  - "Instalar y reiniciar" con un fetch en marcha pregunta; si se dice que no, no se lanza el instalador (un lanzador falso registra la llamada);
  - dos veces seguidas baja una; cerrar el progreso no la cancela; `state.json` está guardado al lanzar; si el lanzador falla, Ramal sigue abierto y lo dice;
  - en canal `Packaged` (inyectado) no hay `CheckForUpdates` en la paleta ni fila en Preferencias, y no se comprueba al arrancar.
- **Registro de acciones:** los comandos nuevos tienen etiqueta en los dos idiomas y no hay atajos repetidos en un mismo contexto.
- **Instaladores** (`instaladores.yml`): los pasos "Actualizar encima" y el job `msix` de arriba.
- **Lo visual y la actualización de verdad:** en la [lista de prueba manual](../prueba-manual.md), sección "Fase 5 (v0.6), solo Windows". Incluye instalar la 0.6.0 y, con la 0.6.1 publicada (o un borrador de prueba con su `latest.json` servido a mano), ver el aviso y actualizar desde la app; y los pasos M1 a M4 del [prototipo](../research/prototipo-msix.md#pasos-manuales-pendientes) con el MSIX de la release.

**Hecho de un corte:** como en el PRD 04:
- tests exigidos en verde;
- CI de la PR en verde;
- criterios de aceptación cumplidos;
- si toca UI o empaquetado, su parte de la lista de prueba manual pasada en Windows.

## Fuera de alcance

- Firma Authenticode del NSIS, de `ramal.exe` o del desinstalador (SignPath, Certum, Artifact Signing o cualquier certificado).
- Comprobación de Authenticode al actualizar (no hay firma que comprobar).
- Publicar el MSIX en la release de GitHub, o automatizar el envío a Partner Center con `msstore`.
- Canal de versiones preliminares, "Saltar esta versión", comprobaciones periódicas con Ramal abierto, deltas.
- Actualizar en segundo plano sin preguntar, o al salir.
- Migrar automáticamente de la copia NSIS a la de la Store (o al revés), o avisar desde una de que existe la otra.
- Sincronizar las preferencias entre las dos copias después de la importación.
- winget, Scoop, Chocolatey y cualquier otra tienda o gestor de paquetes.
- Telemetría o cualquier dato de uso.
- Firma, notarización, instaladores y actualización en macOS y Linux.

## Notas

### Pasos que solo puede hacer el mantenedor

Antes del corte que los necesita:

1. **Claves minisign** (antes del corte 3):
   - Generar la del CI con contraseña: `cargo packager signer generate --path ramal-ci.key`. Guardar la privada y la contraseña como secretos del repo `CARGO_PACKAGER_SIGN_PRIVATE_KEY` y `CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD`, y una copia fuera de línea.
   - Generar la de reserva igual, en otro momento, **solo fuera de línea** (gestor de contraseñas y una copia en papel o en un USB). Nunca se sube a GitHub.
   - Pasar las dos claves **públicas** (los `.pub`) para embeberlas en `ramal-core::update`.
2. **Partner Center** (antes del corte 5): reservar el nombre ("Ramal" estaba cogido: en la Store es "Ramal Git Viewer", y va en los dos `DisplayName` del manifiesto; la reserva dura tres meses: como mucho tres meses antes del primer envío) y copiar de *Product management › Product identity* `Package/Identity/Name`, `Package/Identity/Publisher` y `Package/Properties/PublisherDisplayName` a las variables del repo `MSIX_IDENTITY_NAME`, `MSIX_PUBLISHER` y `MSIX_PUBLISHER_DISPLAY_NAME`.
3. **Primer envío a la Store** (después de publicar la v0.6.0 en GitHub):
   - descargar el artefacto `ramal-msix` de la ejecución de la etiqueta;
   - ficha en inglés y español, que empieza diciendo que Ramal necesita Git instalado; categoría "Developer tools"; al menos una captura de 1366×768 o más; cuestionario de edades IARC; URL de la política de privacidad (`PRIVACY.md` en GitHub);
   - justificar `runFullTrust` en *Submission options* ("Ramal is a desktop git client: it runs the user's git.exe and Git Credential Manager, which needs a full-trust process");
   - subir el `.msix` y enviar. La certificación tarda hasta tres días hábiles, y la aprobación de `runFullTrust` puede tardar cinco o más.
4. **En cada release:** revisar y publicar el borrador de GitHub; después, subir el `.msix` del artefacto en un envío nuevo de Partner Center.

### Rotar la clave del CI

1. Generar una clave de CI nueva.
2. Cambiar en `ramal-core::update` la pública del CI por la nueva (la de reserva se queda).
3. Firmar esa release **con la clave de reserva** (un `workflow_dispatch` con el secreto de la reserva cargado solo para esa ejecución, o firmando en local con `cargo packager signer sign` y subiendo el `.sig`). El `workflow_dispatch` se lanza sobre la etiqueta, que es lo que crea el borrador. Ojo: el workflow comprueba las firmas con las claves de la versión nueva, así que no detecta que se haya firmado ya con la clave nueva, que las copias instaladas no aceptan.
4. Sustituir los secretos por la clave nueva. Desde la versión siguiente, el CI firma con ella.

Si se pierde la de reserva, se genera otra igual que en 2 y se sustituye en el código en una release normal. Si se pierden las dos, las instalaciones existentes ya no aceptan ninguna actualización: hay que publicar una versión con claves nuevas y pedir que se instale a mano, como de la 0.5.0 a la 0.6.0.

### Plan de cortes de la v0.6

Cortes verticales, cada uno una issue con la etiqueta `slice` en el milestone **Fase 5: firma y actualizaciones**. GPUI Kit sigue fijado en 1.0.0. Entran como dependencias directas `ureq` 3 (con `win-system-proxy` y `platform-verifier`), `rustls` 0.23 (solo para elegir `ring`), `minisign-verify` 0.3, `semver` y `base64`, y las features `ApplicationModel` y `Storage_Search` de `windows` 0.62 en `ramal-core`. El corte 1 va primero; luego, el 2 y el 3 pueden ir en paralelo; el 4 va tras el 3; el 5 tras el 2 y el 4.

| # | Corte | Historias | Depende de |
|---|---|---|---|
| [1](https://github.com/fcohermoso/ramal/issues/159) | **Canal y copia empaquetada en el núcleo:**<br>• `ramal-core::channel` con `Package::Current()`<br>• `paths::config_dir` por canal e importación única<br>• nombre de la instancia por canal<br>• "Instalado desde…" en Acerca de | 16, 17, 20 | — |
| [2](https://github.com/fcohermoso/ramal/issues/160) | **MSIX en el workflow:**<br>• manifiesto, logos y job `msix` en `instaladores.yml` con las comprobaciones del prototipo y la importación<br>• identidad por variables del repo, con una de prueba | 14, 18, 19, 22 | 1 |
| [3](https://github.com/fcohermoso/ramal/issues/161) | **Comprobar y avisar:**<br>• `ramal-core::update`: manifiesto firmado, dos claves, `semver`, `ureq` con proxy del sistema<br>• comprobación al arrancar y `CheckForUpdates`<br>• notificación con "Novedades" y "Más tarde"<br>• casilla en Preferencias, `check_for_updates`<br>• nada de esto en la copia empaquetada<br>• `PRIVACY.md` | 1–6, 11–13, 15 | 1 |
| [4](https://github.com/fcohermoso/ramal/issues/162) | **Instalar y reiniciar:**<br>• descarga con progreso, verificación y `updates\`<br>• cierre por `close_window` y `setup.exe /P /NS /R` | 7–10 | 3 |
| [5](https://github.com/fcohermoso/ramal/issues/163) | **Release:**<br>• firma minisign del instalador y de `latest.json` en el CI<br>• "Actualizar encima" con la app abierta<br>• job `release` con el borrador<br>• versión 0.6.0 | 21, 23 | 2, 4 |
| [6](https://github.com/fcohermoso/ramal/issues/164) | **Validación y v0.6.0:** pasada de la lista de prueba manual en Windows (incluidos M1 a M4 con el MSIX), publicación en GitHub y primer envío a la Store. | — | 1–5 |
