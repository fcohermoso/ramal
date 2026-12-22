# Actualizador propio con minisign, y una copia de la Store sin actualizador

La Fase 5 ([PRD 05](../prd/05-firma-y-actualizaciones.md)) quiere que Ramal se instale sin avisos de SmartScreen y que se actualice solo. Firmar con Authenticode cuesta dinero cada año, y Artifact Signing no admite particulares de la UE ([investigación](../research/firma-de-codigo-en-windows.md)). La Microsoft Store firma gratis los MSIX y los actualiza ella ([investigación](../research/microsoft-store-msix.md), [prototipo](../research/prototipo-msix.md)), pero no ayuda al NSIS de GitHub. Para el NSIS, los actualizadores existentes o sustituyen el instalador (Velopack) o tienen un cambio incompatible pendiente de publicar y cierran el proceso con `exit(0)` (cargo-packager-updater) ([investigación](../research/actualizacion-automatica.md)).

Por eso:
- **Dos canales con un solo `ramal.exe`:** la Microsoft Store, con un MSIX que firma Microsoft, y el NSIS de GitHub, sin firmar. Ramal sabe en qué canal corre **en tiempo de ejecución**, preguntando si el proceso tiene identidad de paquete, no con una feature de compilación.
- **La copia empaquetada no tiene actualizador:** ni comprobación, ni comando, ni casilla. La actualiza la Store.
- **La copia empaquetada tiene su carpeta de datos y su instancia única:** la carpeta local del paquete, con una importación única desde `%APPDATA%\Ramal`, y una tubería con otro nombre. No se deja a la virtualización de `AppData`.
- **El actualizador del NSIS es propio**, con el formato de manifiesto de cargo-packager/Tauri (`latest.json` en `releases/latest/download`) y firmas minisign de `cargo packager signer`. Se firman el instalador y el manifiesto. Ramal verifica con `minisign-verify` contra **dos claves públicas** (la del CI y una de reserva que nunca sale del equipo del mantenedor) y exige que el nombre de fichero firmado lleve la versión anunciada.
- **Instalar es cerrar Ramal por el camino de siempre y lanzar el NSIS** con `/P /NS /R`: pregunta si hay acciones de red en marcha, guarda el estado, y el instalador hace el resto (matar, instalar encima, relanzar).
- **`unsafe_code = "forbid"` se mantiene:** la identidad de paquete y su carpeta se leen con las API WinRT del crate `windows`, que son seguras.

## Considered Options

- **Firmar el NSIS (Certum Open Source, SignPath):** 49 €/año y un token en la nube, o un editor "SignPath Foundation" con aprobación por release. SmartScreen sigue avisando hasta que la firma gana reputación. Se puede añadir más adelante sin cambiar nada de esto: minisign seguiría siendo la verificación del actualizador.
- **Solo la Store, sin NSIS:** deja fuera a quien no puede usar la Store (políticas de empresa, Windows sin Store) y rompe la instalación de quien ya tiene la 0.5.0.
- **Subir el `.exe` a la Store en vez de un MSIX:** la Store no firma los EXE/MSI; exige que vengan firmados de una CA de confianza.
- **cargo-packager-updater 0.2.3:** el mismo formato, pero `install()` termina con `exit(0)` sin cierre ordenado, solo admite una clave, trae `reqwest` y `tokio`, y su próxima versión rechazará las firmas de cargo-packager 0.11.8. Como el formato es el mismo, pasarse a él más adelante no cambia la release.
- **Velopack:** deltas y cierre ordenado, pero sustituye al NSIS: obliga a migrar la carpeta y la entrada de Aplicaciones instaladas de quien tiene la 0.5.0, y no lee el proxy del sistema.
- **Una feature de compilación `store`:** dos binarios en el job y el riesgo de subir a la Store el equivocado.
- **Dejar las preferencias de la copia de la Store a la virtualización de `AppData`:** con integridad alta no se virtualiza nada, y con integridad media el `.tmp` + `rename` lo vuelve difícil de predecir. Quitarla del todo exige `unvirtualizedResources`, que Microsoft reserva a juegos.
- **Compartir la instancia única entre las dos copias:** abrir una mandaría el repo a la otra, que puede ser de otra versión y guardar en otra carpeta.
- **Firmar solo el instalador, no el manifiesto:** un manifiesto manipulado podría anunciar versiones inexistentes en bucle o apuntar a una URL ajena; aunque la firma del instalador lo pararía, la del manifiesto lo corta antes y ata la versión.
- **`GetCurrentPackageFullName` por FFI:** exige un módulo con `unsafe` y una excepción a `forbid`; la API WinRT da lo mismo sin `unsafe`.

## Consequences

- La primera conexión de Ramal que no pasa por git: `ureq` con el proxy del sistema, `User-Agent: Ramal/<versión>`, solo `https://`, y un `PRIVACY.md` que lo cuenta. Se puede desactivar.
- La release necesita dos secretos (la clave del CI y su contraseña) y el mantenedor custodia la de reserva. Perder las dos obliga a una reinstalación a mano.
- La copia de la Store va por detrás de la de GitHub lo que tarde la certificación (hasta tres días hábiles), y cada release necesita un envío a mano en Partner Center.
- Quien tenga las dos copias tiene dos juegos de preferencias desde la importación, y dos instancias independientes.
- Smart App Control sigue bloqueando el NSIS sin firmar; la respuesta para esos usuarios es la Store.
- `ureq`, `rustls` (con `ring`), `minisign-verify`, `semver` y `base64` pasan a ser dependencias directas de `ramal-core`, y `windows` 0.62 gana las features `ApplicationModel` y `Storage_Search`.
