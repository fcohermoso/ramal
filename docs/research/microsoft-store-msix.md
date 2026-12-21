# Microsoft Store con MSIX para una app gpui

Ticket: #156 (mapa #155). Fecha de corte: 22 de diciembre de 2026.
Parte de [firma-de-codigo-en-windows.md](firma-de-codigo-en-windows.md) (§3.4) y de [actualizacion-automatica.md](actualizacion-automatica.md), y las amplía. Ya está decidido en #155: en la v0.6 Ramal se publica en la Microsoft Store como MSIX (lo firma Microsoft), y el NSIS de GitHub sigue sin firmar y lleva un actualizador propio que no debe actuar en la copia de la Store.

Lo marcado **(sin verificar)** no se ha podido confirmar en una fuente primaria. Lo marcado **(inferencia)** es una deducción a partir de las fuentes, no algo que digan. Lo marcado **(probado)** se comprobó el 22/12/2026 en una máquina con Windows 11 y el SDK 10.0.26100, en un directorio temporal fuera del repo, con un `ramal.exe` de prueba (un `main` de diez líneas, no la app). No se pudo **instalar** ningún paquete en esa máquina: hace falta modo desarrollador o permisos de administrador, y no había ninguno de los dos.

## Pregunta

¿Cómo se publica Ramal en la Microsoft Store como MSIX, además del instalador NSIS sin firmar de GitHub, para la v0.6? En concreto:

- Generar el MSIX desde el `ramal.exe` de `cargo build --release` en GitHub Actions: manifiesto, `runFullTrust`, idiomas, logos, versión, `MakeAppx`, firma y cómo probarlo en el runner.
- Cómo se comporta Ramal empaquetado: `%APPDATA%\Ramal`, convivencia con la copia NSIS, argumentos y arrastrar carpetas, lanzar `git`, abrir URLs y `THIRD-PARTY-NOTICES.txt`.
- Desactivar el actualizador propio en la copia de la Store.
- Partner Center: alta, nombre, requisitos del envío, certificación y automatización.
- Actualizaciones por la Store y cómo encajan con la release en borrador de GitHub.

## Respuesta corta

- **El MSIX se genera sin herramientas Rust, con lo que ya trae el runner.** `windows-latest` es Windows Server 2025 con el SDK 10.0.26100 [R1]. Basta con una carpeta con `ramal.exe`, `THIRD-PARTY-NOTICES.txt`, tres PNG y un `AppxManifest.xml`, y `MakeAppx pack /h SHA256 /d <carpeta> /p ramal.msix` [M1][M2].
  - El manifiesto de una app de escritorio de confianza total lleva `uap10:RuntimeBehavior="packagedClassicApp"`, `uap10:TrustLevel="mediumIL"` y `rescap:runFullTrust` [M1].
  - `MakeAppx` 10.0.26100 acepta un manifiesto así con dos idiomas (`en-us`, `es-es`) y un alias de ejecución `ramal.exe` **(probado)**.
  - La herramienta de Microsoft que lo automatiza, `winapp` CLI, está en "public preview" (v0.9.0, del 21/12/2026) [W5]. No compensa frente a `MakeAppx`.
- **Para subirlo no hay que firmarlo:** "The Microsoft Store will automatically re-sign your MSIX/AppX packages with a Microsoft certificate" [P3]. La cuarta cifra de la versión "is reserved for Store use and must be left as 0" [P3], así que `0.6.0` pasa a `0.6.0.0`.
- **Para probarlo en el runner sí hay que firmarlo**, con un certificado de prueba creado en el propio job. Ese certificado tiene que estar en `LocalMachine\TrustedPeople` [M3], y el runner es administrador. Crear el certificado con `New-SelfSignedCertificate` y firmar con `signtool /fd SHA256` funciona **(probado)**. Que `Add-AppxPackage` funcione en Windows Server 2025 está **(sin verificar)**: Learn solo dice "Windows Server 2019 LTSC, and later" [M4].
- **AppData:** desde Windows 10 1903, en una app empaquetada los ficheros **nuevos** bajo `AppData` van a una copia privada del paquete. Los que **ya existen** se modifican en su sitio. Al desinstalar se borra todo lo redirigido [V1].
  - Ramal guarda `settings.toml` y `state.json` escribiendo un `.tmp` nuevo y renombrándolo encima. Por eso es probable que la copia de la Store acabe con sus propias preferencias tras el primer guardado, aunque las de la copia NSIS ya existieran **(inferencia, hay que probarlo)**.
  - Desactivar la virtualización exige la capacidad restringida `unvirtualizedResources`, que Microsoft describe como pensada para "certain types of desktop PC games" [V3]. No es buena candidata para la Store.
- **Detectar que está empaquetada es una llamada:** `GetCurrentPackageFullName` devuelve `APPMODEL_ERROR_NO_PACKAGE` (15700) si el proceso no tiene identidad de paquete [D1][D2].
  - En Rust está en `windows-sys` con las features `Win32_Storage_Packaging_Appx` y `Win32_Foundation`. La versión 0.61.2 ya está en `Cargo.lock` **(probado)**.
  - Es mejor que una feature de compilación: con un solo `ramal.exe` para los dos canales, la release es más sencilla y no se puede equivocar de binario.
- **Procesos hijos (`git`):** según la documentación de `UpdateProcThreadAttribute`, por defecto los hijos de una app empaquetada corren "outside of the desktop app runtime environment" [D4]. Eso es lo que conviene a `git` y a GCM, pero hay informes de la comunidad en sentido contrario **(sin verificar)**. También está sin verificar si `git` puede ejecutar el `ramal.exe` de `C:\Program Files\WindowsApps\…` como askpass y editor de rebase. **Son los dos riesgos técnicos que hay que probar antes de comprometerse.**
- **Partner Center:**
  - El alta de particular es gratis: DNI y selfi, con una cuenta Microsoft personal. Es para quien publica "not in relation to their business, trade, or profession" [A1].
  - El nombre "Ramal" se reserva sin enviar nada y la reserva dura tres meses [P1].
  - El envío pide:
    - una **política de privacidad**: "Desktop Bridge and Win32 products" "must always have privacy policies" [P8];
    - el cuestionario de edades IARC [P5];
    - al menos una captura de 1366×768 o más [P6];
    - la categoría "Developer tools" [P7];
    - declarar al principio de la descripción que depende de Git [P8];
    - justificar `runFullTrust` en "Submission options" [P4].
  - La certificación "can take up to three business days" [P9].
- **Automatizar el envío:** `msstore publish` (v0.4.5) sube el `.msix` y crea el envío [S1][S2]. Hay tres límites:
  - El primer envío tiene que ser a mano: "You can't use the CLI to complete the first publication" [S1].
  - Necesita una aplicación de Microsoft Entra ID con rol Manager en Partner Center y "don't use your MSA!" [S1][S3].
  - Ninguna página dice si una cuenta de **particular** (que entra con MSA) puede asociar un inquilino de Entra **(sin verificar)**.
- **Actualizaciones:** la Store las instala sola ("Updates are delivered automatically through Windows") [P10], y permite despliegue gradual y *package flights* [P3][P11]. El actualizador propio no tiene nada que hacer en esa copia.
- **Recomendación:**
  - Un solo `ramal.exe` para los dos canales. El job de `instaladores.yml` genera además `ramal_<versión>.0_x64.msix` sin firmar, firma una copia con un certificado efímero, la instala, la arranca y la desinstala.
  - El `.msix` sin firmar se adjunta como artefacto del workflow, no a la release, porque un usuario no puede instalarlo. Se sube a mano a Partner Center al publicar la release de GitHub.
  - En tiempo de ejecución, `GetCurrentPackageFullName` apaga el actualizador y la casilla de Preferencias.
  - Las preferencias de la copia de la Store van aparte de forma explícita, con una importación única desde `%APPDATA%\Ramal` (opción C de §3.1), en vez de dejarlas a la virtualización.
  - Antes del PRD conviene un **prototipo en CI** que confirme `Add-AppxPackage` en Server 2025, el renombrado en AppData, los procesos hijos y el askpass desde `WindowsApps`.
  - La automatización con `msstore`, solo si el alta de particular permite asociar Entra ID. Si no, el envío queda como paso manual.

## 1. Punto de partida

- `crates/ramal/Cargo.toml`:
  - `[package.metadata.packager]` con `identifier = "io.github.fcohermoso.ramal"`, `publisher = "fcohermoso"`, `resources = ["../../THIRD-PARTY-NOTICES.txt"]` e iconos `icons/icon.ico` / `icon.icns`.
  - El NSIS es `currentUser`, en inglés y español, y conserva `$APPDATA\$PRODUCTNAME` al desinstalar salvo que el usuario lo pida.
- `crates/ramal/icons/build.mjs` genera el `.ico` y el `.icns` desde `icon.svg` con `resvg`. Se puede ampliar para generar los PNG del MSIX y versionarlos como los demás iconos (inferencia).
- `crates/ramal/build.rs` mete el icono y la versión en `ramal.exe` con `winresource`. Eso no cambia nada en el MSIX.
- `ramal-core::settings` y `ramal-core::state` guardan en `dirs::config_dir()/Ramal`, es decir `%APPDATA%\Ramal\settings.toml` y `state.json`. Escriben primero `*.tmp` y luego `rename` encima del fichero (`state.rs:396–399`, `settings.rs:764–766`).
- `ramal-core::instance` usa una tubería con nombre `ramal-<USERNAME>` para la instancia única y para el askpass. El askpass y el editor de rebase se lanzan desde `git` con la ruta de `std::env::current_exe()` (`main.rs:41`, `repo_view/rebase.rs`, `repo_view/operation.rs`).
- `ramal-git::locate` busca `git.exe` en el ajuste del usuario, el `PATH`, `Program Files` y `%LOCALAPPDATA%`.
- `instaladores.yml` corre en `windows-latest` con las etiquetas `v*` o a mano. Ejecuta `cargo packager --release -p ramal`, sube `*-setup.exe` e instala, arranca y desinstala el NSIS con comprobaciones en PowerShell.

## 2. Generar el MSIX en GitHub Actions

### 2.1 Herramientas

- `windows-latest` es Windows Server 2025 (build 26100) con "Installed Windows SDKs: 10.0.26100.0" y el grupo `Microsoft.VisualStudio.ComponentGroup.MSIX.Packaging` [R1].
- `makeappx.exe`, `makepri.exe` y `signtool.exe` están en `C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\` en una instalación del SDK 10.0.26100 **(probado en local)**. En el runner es la misma versión del SDK, pero la ruta no sale en el README de la imagen **(sin verificar)**. Conviene buscarla con `Get-ChildItem` en vez de fijarla.
- Alternativas que no hacen falta:
  - cargo-packager 0.11.8 no genera MSIX (ver firma-de-codigo-en-windows.md, §3.4).
  - `winapp` CLI (Windows App Development CLI) hace `manifest generate`, `cert generate` y `pack`, y tiene una acción `setup-WinAppCli`. Pero "is currently in public preview. Features and commands may change" [W5]. Su guía para empaquetar un exe existente acaba igual: manifiesto editado a mano, assets a mano y firma [W5].
  - La MSIX Packaging Tool es interactiva y no sirve en CI.

### 2.2 Manifiesto

Plantilla de Learn para una app de escritorio empaquetada a mano [M1], adaptada a Ramal. `MakeAppx` 10.0.26100 la valida y empaqueta sin errores **(probado)**:

```xml
<?xml version="1.0" encoding="utf-8"?>
<Package
  xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
  xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
  xmlns:uap3="http://schemas.microsoft.com/appx/manifest/uap/windows10/3"
  xmlns:uap10="http://schemas.microsoft.com/appx/manifest/uap/windows10/10"
  xmlns:desktop="http://schemas.microsoft.com/appx/manifest/desktop/windows10"
  xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
  IgnorableNamespaces="uap3 uap10 desktop rescap">
  <!-- Name, Publisher y PublisherDisplayName: copiados de Partner Center -->
  <Identity Name="{IDENTITY_NAME}" Version="{VERSION}.0"
            Publisher="CN={PUBLISHER_GUID}" ProcessorArchitecture="x64" />
  <Properties>
    <DisplayName>Ramal</DisplayName>
    <PublisherDisplayName>{PUBLISHER_DISPLAY_NAME}</PublisherDisplayName>
    <Logo>Assets\StoreLogo.png</Logo>
  </Properties>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.19041.0" MaxVersionTested="10.0.26100.0" />
  </Dependencies>
  <Resources>
    <Resource Language="en-us" />
    <Resource Language="es-es" />
  </Resources>
  <Capabilities>
    <rescap:Capability Name="runFullTrust" />
  </Capabilities>
  <Applications>
    <Application Id="Ramal" Executable="ramal.exe"
                 uap10:RuntimeBehavior="packagedClassicApp" uap10:TrustLevel="mediumIL">
      <uap:VisualElements DisplayName="Ramal" Description="A desktop viewer of the history of git repositories"
                          BackgroundColor="transparent"
                          Square150x150Logo="Assets\Square150x150Logo.png"
                          Square44x44Logo="Assets\Square44x44Logo.png" />
      <Extensions>
        <uap3:Extension Category="windows.appExecutionAlias">
          <uap3:AppExecutionAlias>
            <desktop:ExecutionAlias Alias="ramal.exe" />
          </uap3:AppExecutionAlias>
        </uap3:Extension>
      </Extensions>
    </Application>
  </Applications>
</Package>
```

- **Identidad:** Partner Center muestra en *Product management > Product identity* `Package/Identity/Name`, `Package/Identity/Publisher` y `Package/Properties/PublisherDisplayName`, que "must be included in your package manifest" [P2]. Distinguen mayúsculas de minúsculas [P3]. Hasta reservar el nombre no se conocen; el workflow las puede leer de variables del repo (no son secretos).
- **`uap10:RuntimeBehavior` / `TrustLevel`** sustituyen a `EntryPoint="Windows.FullTrustApplication"` desde Windows 10 2004 (build 19041). Por eso `MinVersion="10.0.19041.0"` [M1]. Si hiciera falta soportar Windows 10 anterior a 2004, se usaría `EntryPoint`.
- **`runFullTrust`:** "a Medium IL app needs to declare the runFullTrust restricted capability" [V3]. Se justifica en el envío (§5.4).
- **Idiomas:** `<Resources>` declara qué idiomas soporta el paquete. La ficha de la Store se rellena aparte por idioma: "You must complete the Store listing page for at least one language" [P6]. El nombre que ve el usuario al instalar sale del manifiesto, no de la ficha [P6]. Con `DisplayName` fijo ("Ramal") no hace falta `resources.pri` para traducirlo (inferencia).
- **Alias de ejecución:** `desktop:ExecutionAlias` permite `ramal C:\repo` desde un terminal [M5]. Crea un fichero de 0 bytes en `%LOCALAPPDATA%\Microsoft\WindowsApps\ramal.exe`, y lanzarlo "activates the packaged application in the same way as activation via AUMID" [D5]. Es opcional, pero también es la vía documentada para que un proceso externo arranque Ramal con identidad (ver §3.4).
- **`THIRD-PARTY-NOTICES.txt`** va en la carpeta junto a `ramal.exe`, como en el NSIS. Dentro del paquete se puede leer, pero no escribir [V1].

### 2.3 Logos

- Learn pide `Square150x150Logo`, `Square44x44Logo` y `Properties/Logo` [M1]. No da tamaños en esa página. Los habituales son 150×150, 44×44 y 50×50 a escala 100 **(sin verificar en una fuente primaria)**.
- Las variantes `.scale-200` o `.targetsize-44_altform-unplated` se resuelven con un `resources.pri` generado con `makepri` [M1]. Para la v0.6 basta con un PNG por logo sin calificadores (inferencia). Se pueden añadir variantes más adelante si el icono se ve borroso en pantallas con escalado.
- Se generan desde `icon.svg` ampliando `icons/build.mjs` y se versionan en `crates/ramal/icons/msix/`. Así el runner no necesita `resvg` (inferencia).

### 2.4 Versión

- El manifiesto lleva cuatro cifras. Para la Store, "the last (fourth) section of the version number is reserved for Store use and must be left as 0" [P3]. Por tanto `0.6.0` → `0.6.0.0`, sacado de `version.workspace` o de la etiqueta `v*`.
- La Store no obliga a subir de versión en cada envío [P3]. Windows solo actualiza a una versión mayor (inferencia), así que en la práctica cada release sube la versión, como ya se hace.

### 2.5 Firma: no para subirlo, sí para probarlo

- **Subida:** se acepta `.msix`, `.msixupload` y otros. La Store firma: "will automatically re-sign your MSIX/AppX packages with a Microsoft certificate during the publishing process after your app passes certification" [P3]. Recomienda `.msixupload` para incluir símbolos [P3]. Ramal no publica símbolos, así que basta con el `.msix` (inferencia).
- **Prueba local o en CI:** un MSIX solo se instala firmado. "the "Subject" in the certificate must match the "Publisher" section in your app's manifest", y el certificado tiene que estar en "the Local Machine Trusted People certificate store" [M3].
  - `signtool sign /fd SHA256 /f prueba.pfx /p … ramal.msix`; el algoritmo tiene que ser el mismo que el de `MakeAppx` [M2].
  - Probado: `New-SelfSignedCertificate -Type Custom -KeyUsage DigitalSignature -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3","2.5.29.19={text}") -Subject "CN=<GUID>"`, exportado a PFX y firmado con el `signtool` 10.0.26100. `Get-AuthenticodeSignature` da `UnknownError` porque la raíz no es de confianza, como se esperaba **(probado)**.
- **Alternativa sin firma:** desde Windows 11 hay paquetes sin firmar con `Add-AppxPackage -AllowUnsigned` [M6]. Pero el `Publisher` tiene que llevar `OID.2.25.311729368913984317654407730594956997722=1`, los que tienen ejecutables "must be installed for all users" por un administrador, y "will never have the same identity as a package that's signed" [M6]. Obligaría a un segundo manifiesto. Firmar con un certificado efímero es más sencillo.
- Conviene firmar **una copia** para la prueba y conservar el `.msix` sin firmar para subirlo. Así el artefacto que va a la Store es exactamente el que sale de `MakeAppx` (inferencia). Que la Store acepte también un paquete firmado con un certificado no reconocido está **(sin verificar)**.

### 2.6 Probarlo en el runner

Esquema del paso, a continuación del NSIS en el mismo job, que ya tiene `target/release/ramal.exe` (unas 40–60 líneas; inferencia):

```powershell
$sdk = (Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\10.*\x64\makeappx.exe' | Sort-Object FullName | Select-Object -Last 1).DirectoryName
# 1. Carpeta: ramal.exe, THIRD-PARTY-NOTICES.txt, Assets\*.png, AppxManifest.xml (plantilla con la versión y la identidad)
& "$sdk\makeappx.exe" pack /o /h SHA256 /d layout /p "ramal_$v.0_x64.msix"
# 2. Copia firmada con un certificado efímero (Subject = Publisher del manifiesto)
New-SelfSignedCertificate … ; Export-PfxCertificate … ; Import-PfxCertificate -CertStoreLocation Cert:\LocalMachine\TrustedPeople …
& "$sdk\signtool.exe" sign /fd SHA256 /f prueba.pfx /p … prueba.msix
# 3. Instalar, comprobar, arrancar, desinstalar
Add-AppxPackage prueba.msix
$pkg = Get-AppxPackage -Name $identityName           # InstallLocation, PackageFamilyName
Start-Process "shell:AppsFolder\$($pkg.PackageFamilyName)!Ramal"   # abre su ventana, como en el NSIS
Remove-AppxPackage $pkg.PackageFullName
```

Qué comprobar, en paralelo con lo que ya se comprueba del NSIS:

- Se instala y aparece en `Get-AppxPackage`. Lleva `THIRD-PARTY-NOTICES.txt` en `InstallLocation`.
- Abre su ventana por el AUMID y por el alias `ramal.exe`, y sigue abierta cinco segundos.
- Al desinstalar desaparece de `Get-AppxPackage`. Si existía, se conserva `%APPDATA%\Ramal\settings.toml` de la copia NSIS.
- Las pruebas de §3 que se decidan (AppData, `git`, askpass).

Riesgos del runner:

- MSIX funciona en "Windows Server 2019 LTSC, and later", aunque la tabla de Learn solo nombra 2019 y 2022 [M4]. Es **(sin verificar)** que `Add-AppxPackage` y la activación por AUMID funcionen en el runner de Server 2025. Es lo primero que debe probar el prototipo.
- El runner es una sesión de servicio. Que una app empaquetada muestre ventana allí es igual de incierto que con el NSIS, que ya se comprueba con `MainWindowTitle` (inferencia).

## 3. Ramal empaquetado

### 3.1 `%APPDATA%\Ramal` y convivencia con la copia NSIS

Lo que dice Learn de una app de escritorio empaquetada (página actualizada el 12/10/2026) [V1]:

- **Escribir** bajo `AppData` (Local, Roaming…) en Windows 10 1903 o posterior: los ficheros y carpetas **nuevos** van a "a per-user, per-package private location".
- **Modificar** ficheros que ya existen: "Modifications to existing files under the user's AppData folder is allowed". Se hace "on the unvirtualized files" [V2].
- **Leer:** "the OS will open the file from the per-user, per-package location first"; si no está, lee el `AppData` real.
- **Borrar** ficheros de `AppData` se permite si el usuario tiene permiso.
- **Desinstalar** borra la carpeta del paquete "as well as any redirected writes to AppData or the registry".
- Las escrituras en `HKCU` también se copian a una colmena privada [V1][V2]. Ramal no usa el registro.
- Learn no da la ruta de la copia privada. Suele ser `%LOCALAPPDATA%\Packages\<PFN>\LocalCache\Roaming\…` **(sin verificar)**.
- Esas secciones dicen aplicarse "only to virtualized apps". Ninguna página dice expresamente si una app `packagedClassicApp` + `mediumIL` lo es, aunque el nombre "Desktop Bridge" de la página sugiere que sí **(sin verificar)**.

Qué le pasaría a Ramal tal como está (inferencia, por probar):

- **Sin copia NSIS previa:** `settings.toml` y `state.json` son nuevos y van a la copia privada. La copia NSIS no los ve, y se pierden al desinstalar la de la Store.
- **Con copia NSIS previa:** la de la Store lee las preferencias existentes. Pero al guardar escribe `settings.toml.tmp`, que es nuevo y va a la copia privada, y lo renombra encima del real. Learn no dice qué hace la virtualización con un `rename` de un fichero privado sobre uno real. Lo más probable es que, desde el primer guardado, cada copia tenga sus preferencias y la de la Store "vea" las suyas por delante.
- **Instancia única:** las dos copias usan la misma tubería `ramal-<USERNAME>`. Si una está abierta, lanzar la otra le pasa las rutas y termina. Es razonable (inferencia), pero conviene decirlo en el PRD.

Opciones:

| | A. Dejarlo a la virtualización | B. Quitar la virtualización de `%APPDATA%\Ramal` | C. Carpeta propia explícita con importación |
|---|---|---|---|
| Cómo | No cambiar nada | `virtualization:FileSystemWriteVirtualization` con `ExcludedDirectory` `$(KnownFolder:RoamingAppData)\Ramal` (Windows 11) o `desktop6:FileSystemWriteVirtualization` (todo AppData), más `rescap:unvirtualizedResources` [V2][V4] | Si está empaquetada, `config_dir` pasa a la carpeta del paquete (p. ej. `%LOCALAPPDATA%\Packages\<PFN>\LocalState\`, a partir de `GetCurrentPackageFamilyName`). La primera vez copia `%APPDATA%\Ramal\*` si existe |
| Comparte con NSIS | A medias e impredecible (lecturas sí; tras guardar, probablemente no) | Sí, del todo | No: importa una vez y luego cada una va por su lado |
| Al desinstalar la Store | Se borra lo suyo | Se conserva (no está virtualizado) | Se borra lo suyo |
| Riesgo en la Store | Ninguno | `unvirtualizedResources` es restringida y está "designed for certain types of desktop PC games… not intended to be used for other scenarios" [V3]; probable rechazo (inferencia) | Ninguno |
| Coste | Cero, pero comportamiento difícil de explicar y de probar | Pocas líneas de manifiesto | Una función en `ramal-core` y un test |

Recomendación: **C**. Es lo único determinista que no depende de una capacidad que Microsoft reserva a juegos. Encaja con que el usuario normalmente tenga una sola copia: Microsoft sugiere "prevent users from installing both versions or migrate users" [P10].

Alternativa más barata: **A**, documentando en el PRD que las preferencias de las dos copias pueden divergir. Pero cuesta lo mismo probarla que implementar C.

### 3.2 `git`, GCM y procesos hijos

- La documentación de `PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY` dice de `PROCESS_CREATION_DESKTOP_APP_BREAKAWAY_ENABLE_PROCESS_TREE` que los hijos corren "outside of the desktop app runtime environment. This behavior is the default for processes for which no policy has been set" [D4]. El atributo existe desde Windows 10 1703.
- Si es así, `git.exe` (y GCM, ssh, el difftool) correrían sin identidad y sin virtualización. Es lo que Ramal necesita: que `git config --global`, las credenciales y `%LOCALAPPDATA%\GitCredentialManager` sean las de siempre.
- Hay informes de la comunidad de hijos que se quedan dentro del contenedor y otros que salen [C1]. Learn no lo explica para apps `mediumIL` [D5]. **(sin verificar)**: hay que probarlo, por ejemplo lanzando desde la app empaquetada un hijo que escriba un fichero nuevo en `%APPDATA%` y comprobando dónde acaba.
- Si los hijos heredaran el contenedor, `Command::new` puede pedir *breakaway* con `PROCESS_CREATION_DESKTOP_APP_BREAKAWAY_ENABLE_PROCESS_TREE` [D4]. Implica `UpdateProcThreadAttribute` en `ramal-git::git` (inferencia).
- Lanzar programas no está prohibido por la política de la Store, que solo exige:
  - declarar al principio de la descripción que el producto depende de software no integrado: "if you disclose the dependency at the beginning of the description" (10.2.4) [P8];
  - no ofrecer instalar software secundario ajeno que no mejore el producto (10.2.3) [P8]. Ofrecer instalar Git podría rozarla; basta con enlazar a git-scm.com (inferencia).
- `ramal-git::locate` sigue funcionando: lee `PATH`, `ProgramFiles` y `LOCALAPPDATA` del entorno, que no cambian al empaquetar (inferencia).

### 3.3 Abrir carpetas y URLs

- **Arrastrar** carpetas desde el Explorador a una app `mediumIL` empaquetada: no se ha encontrado nada específico. Con la misma integridad que el Explorador, el UIPI no lo bloquea **(inferencia, sin verificar)**.
- **Argumentos:** hoy el NSIS no pone Ramal en el `PATH`, así que los argumentos llegan desde accesos directos o scripts con la ruta completa. Empaquetado, la ruta cambia con cada versión (`WindowsApps\<PackageFullName>`), así que la vía estable es el **alias** `ramal.exe` [D5]. Learn no dice expresamente que el alias pase los argumentos **(sin verificar)**; se prueba con `ramal.exe C:\repo` en CI.
- **"Abrir con Ramal" en el menú del Explorador:** no existe hoy en el NSIS y queda fuera (inferencia).
- **URLs:** gpui las abre con `ShellExecute` y el navegador predeterminado (`cx.open_url`). Una app de confianza total no tiene restricciones para eso (inferencia).

### 3.4 Askpass y editor de rebase desde `WindowsApps`

- Ramal pasa a `git` su propia ruta (`current_exe()`) como `GIT_ASKPASS`, `SSH_ASKPASS` y editor (`GIT_EDITOR`, `GIT_SEQUENCE_EDITOR`). Empaquetado, esa ruta está dentro de `C:\Program Files\WindowsApps\<PackageFullName>\`, que está "heavily locked down" [V1].
- No se ha encontrado en Learn ni en el blog Inside MSIX si un proceso sin paquete (`git.exe`) puede **ejecutar** ese exe por su ruta, ni con qué identidad correría [D3][D5]. **(sin verificar)**, y es el punto que más puede romper: sin askpass, Ramal no puede pedir credenciales ni hacer rebase guiado.
- El askpass solo necesita conectar a la tubería `ramal-<USERNAME>`, no identidad de paquete (inferencia). Si ejecutarlo por ruta funciona, basta.
- Si no funciona, la alternativa es usar el alias, `%LOCALAPPDATA%\Microsoft\WindowsApps\ramal.exe`. Pero la activación por alias pasa por el sistema de activación y puede ser más lenta, y no se ha comprobado que funcione como `GIT_ASKPASS` en `git` para Windows **(sin verificar)**.
- Prueba propuesta para el prototipo: con el MSIX instalado, ejecutar desde PowerShell, sin paquete, `& "$($pkg.InstallLocation)\ramal.exe" --askpass "¿?"` y el alias. Comprobar que arrancan (código de salida de "no hay Ramal escuchando", no `Access denied`).

## 4. Desactivar el actualizador en la copia de la Store

- **Detección en tiempo de ejecución:** el blog Inside MSIX recomienda `GetCurrentPackageFullName` y comprobar el resultado [D3]:
  - `ERROR_INSUFFICIENT_BUFFER` significa que el proceso tiene identidad;
  - `APPMODEL_ERROR_NO_PACKAGE` significa que no la tiene [D1][D3].
  - Está en `kernel32` desde Windows 8 [D1].
  - En Rust: `windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName`, con las features `Win32_Storage_Packaging_Appx` y `Win32_Foundation` [D2]. Con `windows-sys` 0.61.2 compila y devuelve `15700` sin paquete **(probado)**. Esa versión ya está en `Cargo.lock` como dependencia transitiva.
- **Matiz:** una app con identidad no tiene por qué ser de la Store. Un paquete instalado a mano (la copia de prueba del CI) o un "sparse package" también tienen identidad [D3]. Para Ramal da igual: cualquier copia empaquetada se actualiza por su canal, no con el `setup.exe` (inferencia).
- **El askpass lanzado por `git`** desde `WindowsApps` podría correr sin identidad (§3.4). No importa, porque ese modo nunca busca actualizaciones.

| | Detección en tiempo de ejecución | Feature de compilación (`--features store`) |
|---|---|---|
| Binarios | Uno para NSIS y MSIX | Dos `cargo build` en el job (o uno por canal) |
| Riesgo de error | Ninguno: lo decide el sistema | Subir a la Store el binario equivocado |
| Coste | Una función en `ramal-core` (~15 líneas `unsafe`) | Un `cfg` y un segundo build (~5 min más en CI; inferencia) |
| Probarlo | Test unitario (sin paquete devuelve `false`) y la prueba del MSIX en CI | Igual, por partida doble |

Recomendación: **en tiempo de ejecución**. Lo que cambia empaquetado:

- no se comprueba al arrancar;
- no aparece "Buscar actualizaciones";
- la casilla de Preferencias se oculta o queda desactivada con una nota ("Las actualizaciones las instala la Microsoft Store").

La política 10.2.2 de la Store prohíbe extender la funcionalidad "through any form of dynamic inclusion of code" [P8]. No nombra los actualizadores, pero un actualizador que descarga y ejecuta un `setup.exe` desde una copia de la Store lo rozaría (inferencia). Es otra razón para apagarlo del todo.

## 5. Partner Center

### 5.1 Alta de particular

- Gratis: "there are no registration fees for either account type" [A1].
- Tipo de cuenta:
  - Individual es para quien publica "not in relation to their business, trade, or profession", como un "hobbyist, amateur, school, or personal project" [A1]. Ramal encaja.
  - "Choose an Individual account if you want to publish apps under your own name" [A1].
  - No se puede pasar luego a empresa [A1].
- Verificación: "a government-issued ID and selfie" [A1]. Las de empresa tardan "2–5 business days"; para particulares no da plazo.
- Hay que usar una cuenta Microsoft personal: "Individual developer accounts must use a personal Microsoft account" [A1].
- Learn no aclara si el nombre que se muestra como editor es el legal o uno elegido **(sin verificar)**. El IARC recibe el nombre del editor y el correo [P5].

### 5.2 Reservar "Ramal"

- Se reserva sin enviar nada. "Reserved names not used within three months will have the reservation removed" [P1].
- "All apps on the Microsoft Store must have a unique name" [P1]. No se ha comprobado si "Ramal" está libre; solo se sabe al intentarlo en Partner Center.
- No usar marcas ajenas (10.1.1) [P1][P8]. "Ramal" no tiene ese problema (inferencia).
- Tras reservar, *Product identity* da los valores del manifiesto y el Store ID [P2].
- **Orden:** reservar el nombre **antes** del corte que genera el MSIX, porque el manifiesto necesita `Name` y `Publisher`. Y no reservarlo más de tres meses antes del primer envío.

### 5.3 Qué pide el envío

| Campo | Qué pide | Para Ramal |
|---|---|---|
| Precio y mercados | "Free" o un precio; por defecto "all possible markets" [P7] | Gratis, todos |
| Propiedades | Categoría obligatoria; existe "Developer tools" (ejemplos: "source code management") [P7] | Developer tools |
| Política de privacidad | 10.5.1: obligatoria si trata datos personales, y "Desktop Bridge and Win32 products… must always have privacy policies" [P8] | Hace falta una URL pública: p. ej. `PRIVACY.md` en el repo o una página. Contenido: sin telemetría, la red solo a través de git, y la copia NSIS consulta `releases/latest/download` |
| Edades | Cuestionario IARC la primera vez; se arrastra a los siguientes envíos [P5] | Sin contenido sensible |
| Ficha | Descripción hasta 10.000 caracteres, sin HTML ni URL; al menos un idioma [P6] | Inglés y español; empezar la descripción con "Requires Git for Windows" (10.2.4) [P8] |
| Capturas | "Only one screenshot… is required", recomienda cuatro; escritorio "1366 x 768 pixels or larger", PNG [P6] | 2–4 capturas del grafo |
| Logos de la Store | Opcionales; recomienda el icono de 300×300 [P6] | Desde `icon.svg` |
| Opciones del envío | Capacidades restringidas: "tell us why your app needs to declare the capability and how it is used" [P4] | Justificar `runFullTrust` (§5.4) |
| Paquete | `.msix`/`.msixupload`, x64, cuarta cifra 0 [P3] | `ramal_0.6.0.0_x64.msix` |

### 5.4 `runFullTrust`

- Es restringida: "Restricted capabilities… require approval for Microsoft Store submission", y si se deniega falla la certificación [V3][P4]. Hacer *sideload* no necesita aprobación [V3].
- Learn no da un plazo concreto: "this may add some additional time" [P4]. La investigación anterior citaba "5 business days or longer" para la aprobación previa (firma-de-codigo-en-windows.md, [M3]).
- En foros antiguos aparece un error de "developer account isn't authorized to submit apps that use the runFullTrust capability", y Microsoft respondió en 2020 que el flujo debía pedir una justificación en vez de bloquear [C2]. Es **(sin verificar)** cómo está hoy para una cuenta de particular.
- Texto propuesto (inferencia): "Ramal is a Win32 desktop app built with Rust (not UWP). It needs full trust to run the user's installed Git (git.exe, Git Credential Manager, ssh) as child processes on folders the user chooses, which is its core function as a Git history viewer."

### 5.5 Certificación y publicación

- "This process can take up to three business days" [P9].
- Por defecto se publica al aprobarse. También se puede esperar a "Publish now" o fijar una fecha con al menos 24 h de margen [P9].
- La ficha aparece "on average… within 15 minutes" [P9].
- El primer envío además pasa la revisión de `runFullTrust` (§5.4). Conviene contar con **una o dos semanas** para la primera publicación (inferencia).

## 6. Automatizar el envío

- **Herramienta:** Microsoft Store Developer CLI (`msstore`), v0.4.5 del 08/12/2026 [S2], instalada con la acción `microsoft/microsoft-store-apppublisher` [S1][S4]. Ejemplo oficial [S1]:

  ```yaml
  - uses: microsoft/microsoft-store-apppublisher@v1.4
  - run: msstore reconfigure --tenantId ${{ secrets.AZURE_AD_TENANT_ID }} --sellerId ${{ secrets.SELLER_ID }} --clientId ${{ secrets.AZURE_AD_APPLICATION_CLIENT_ID }} --clientSecret ${{ secrets.AZURE_AD_APPLICATION_SECRET }}
  - run: msstore publish ramal_0.6.0.0_x64.msix -id <Store ID>
  ```

- **Qué hace `msstore publish`:** sube el paquete y confirma el envío. Admite `--noCommit` (lo deja en borrador), `--packageRolloutPercentage` y `--flightId` [S3]. Si ya hay un envío publicado, "deletes the pending draft and creates a new one" [S3]. `msstore submission poll` espera el resultado, y `updateMetadata` cambia la ficha, incluidas las notas de la versión [S3].
- **Límites:**
  - "You must complete your app's first publication to the Microsoft Store through Partner Center" [S1].
  - Solo actualiza productos gratuitos [S1], que es el caso de Ramal.
  - No funciona con actualizaciones obligatorias [S5].
- **Credenciales:**
  - Hacen falta un inquilino de Microsoft Entra ID asociado a la cuenta de Partner Center, una aplicación registrada en él con rol **Manager**, su *client secret* (o certificado), el Tenant ID y el Seller ID [S1][S3][S6].
  - "When signing in, don't use your MSA!" [S1].
  - Se puede crear un inquilino nuevo desde Partner Center "for no additional charge" [S5].
  - Pero las cuentas de particular entran con MSA, y el alta con Entra ID "is currently supported only for Company accounts" [A1]. Ninguna página dice si un particular puede asociar un inquilino solo para aplicaciones. **(sin verificar)**: se ve en *Account settings > User management* una vez dado de alta.
- **Coste de mantenerlo:**
  - un secreto de cliente que caduca y hay que renovar, con un *environment* de GitHub limitado a etiquetas, como la clave de minisign;
  - un paso que publica sin revisión humana, salvo con `--noCommit` (inferencia).
- **Recomendación:** en la v0.6, **envío a mano**. El primero lo es por obligación, y con una release cada varias semanas son cinco minutos en Partner Center. La automatización con `msstore publish --noCommit` (borrador que se confirma a mano) queda como mejora si la cuenta de particular admite Entra ID.

## 7. Actualizaciones por la Store y la release de GitHub

- La Store instala las actualizaciones sola ("Updates are delivered automatically through Windows") [P10], según el ajuste "Update apps automatically" del usuario [U1].
- Opciones del envío:
  - despliegue gradual por porcentaje, que se puede parar sin otro envío [P3];
  - *package flights* para grupos de prueba [P11];
  - "Make this update mandatory", que solo tiene efecto si la app usa `Windows.Services.Store` y "is not enforced by Microsoft" [P3][U1]. No hace falta.
- **Encaje con la release decidida en #155** (etiqueta `v*` → borrador con instalador, manifiesto y SHA-256 → publicación a mano), propuesta (inferencia):
  1. El mismo job de `instaladores.yml` genera también `ramal_<v>.0_x64.msix` (sin firmar) y lo prueba firmando una copia.
  2. Sube el `.msix` como **artefacto del workflow**, no a la release. Un usuario no puede instalar un MSIX sin firmar, y ponerlo en la release confundiría.
  3. Al publicar la release de GitHub, la persona descarga el artefacto y crea el envío en Partner Center (§5.3). Con `msstore`, sería un workflow `workflow_dispatch` o `release: published` que publica con `--noCommit`.
  4. La copia NSIS se entera por `latest.json` en cuanto se publica la release. La de la Store, cuando se certifica, hasta tres días hábiles después [P9]. Ese desfase es normal y no hace falta sincronizarlo (inferencia).
- **Quien pase de NSIS a Store** (o al revés) tiene dos copias hasta que desinstale una. Microsoft solo sugiere evitarlo o migrar [P10]; la guía que enlaza da 404. Con la opción C de §3.1, la de la Store importa las preferencias al primer arranque. Si se quiere, la copia NSIS puede decir en "Acerca de" que existe la de la Store (inferencia).

## 8. Recomendación

1. **Prototipo en CI antes del PRD**, con el `ramal.exe` real y el manifiesto de §2.2, firmado con un certificado efímero. Debe confirmar:
   - que `Add-AppxPackage` y la activación por AUMID y alias funcionan en `windows-latest`;
   - dónde acaban `settings.toml` (nuevo y renombrado) y un fichero escrito por un hijo;
   - que `git` puede ejecutar el `ramal.exe` de `WindowsApps` como askpass y editor.

   Es lo único que puede tumbar el plan.
2. **Un solo `ramal.exe`**, con la detección por `GetCurrentPackageFullName` en `ramal-core` para apagar el actualizador y su casilla.
3. **MSIX con `MakeAppx` del SDK del runner** en el job existente: logos versionados, identidad en variables del repo, versión `x.y.z.0`. Instalar, arrancar y desinstalar como con el NSIS. El `.msix` sin firmar, como artefacto.
4. **Preferencias de la copia de la Store en su carpeta**, con importación única desde `%APPDATA%\Ramal` (opción C), salvo que el prototipo muestre que la virtualización ya se comporta de forma útil.
5. **Partner Center a mano en la v0.6:** alta, reserva de "Ramal", política de privacidad publicada, ficha en inglés y español, justificación de `runFullTrust` y primer envío. `msstore` solo después, y solo si la cuenta de particular admite Entra ID.

## 9. Pasos que solo puede hacer una persona

- Darse de alta como particular en Partner Center con una cuenta Microsoft personal: DNI o pasaporte y selfi [A1]. Elegir el nombre de editor que se verá.
- Reservar "Ramal" (como mucho tres meses antes del primer envío) y copiar de *Product identity* `Name`, `Publisher` y `PublisherDisplayName` a variables del repo [P1][P2].
- Escribir y publicar la política de privacidad en una URL estable [P8].
- Rellenar el cuestionario IARC, la ficha en inglés y español, las capturas, la categoría y la justificación de `runFullTrust`, y hacer el primer envío [P4][P5][P6][P7].
- En cada release: subir el `.msix` del artefacto y confirmar el envío, o lanzar el workflow de `msstore` si se automatiza.
- Si se automatiza: crear o asociar el inquilino de Entra ID, registrar la aplicación, darle el rol Manager, guardar los cuatro valores como secretos de un *environment* y renovar el secreto antes de que caduque [S1][S6].

## Fuentes

- [A1] Microsoft Learn, abrir una cuenta de desarrollador (actualizada el 29/10/2026): https://learn.microsoft.com/en-us/windows/apps/publish/partner-center/open-a-developer-account
- [C1] Microsoft Tech Community, foros de MSIX sobre procesos hijos y *breakaway* (no oficial): https://techcommunity.microsoft.com/t5/msix/msix-breakaway-in-22h2-win-10-11/m-p/4006620 y https://techcommunity.microsoft.com/idea/msixideas/configurable-breakaway-for-msix-packages-in-app-manifest/4003518/comments/4082932
- [C2] Microsoft Tech Community / Q&A sobre `runFullTrust` en Partner Center (no oficial): https://techcommunity.microsoft.com/t5/msix/msix-package-not-accepted-at-partner-center/m-p/1106994 y https://learn.microsoft.com/en-us/answers/questions/646002/error-message-about-runfulltrust-when-loading-pack
- [D1] Microsoft Learn, `GetCurrentPackageFullName` (actualizada el 01/07/2025): https://learn.microsoft.com/en-us/windows/win32/api/appmodel/nf-appmodel-getcurrentpackagefullname; `GetCurrentPackageFamilyName`: https://learn.microsoft.com/en-us/windows/win32/api/appmodel/nf-appmodel-getcurrentpackagefamilyname
- [D2] docs.rs, `windows-sys` 0.61, `Win32::Storage::Packaging::Appx::GetCurrentPackageFullName`: https://docs.rs/windows-sys/0.61.0/windows_sys/Win32/Storage/Packaging/Appx/fn.GetCurrentPackageFullName.html
- [D3] Inside MSIX (blog de Microsoft), "Is This a Packaged Process?" (12/05/2026): https://devblogs.microsoft.com/insidemsix/is-this-a-packaged-process/; "Package Identity" (19/05/2026): https://devblogs.microsoft.com/insidemsix/package-identity/; "Is it MSIX? Part 2" (06/10/2026): https://devblogs.microsoft.com/insidemsix/find-package-identity-with-apis/
- [D4] Microsoft Learn, `UpdateProcThreadAttribute`, `PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY` (actualizada el 01/07/2025): https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-updateprocthreadattribute
- [D5] Inside MSIX, "Activation via Command Line" (17/11/2026): https://devblogs.microsoft.com/insidemsix/activation-via-command-line/; "Activatable Extension Points" (20/10/2026): https://devblogs.microsoft.com/insidemsix/activatable-extension-points/; Microsoft Learn, contenedor MSIX (15/04/2026): https://learn.microsoft.com/en-us/windows/msix/msix-container
- [M1] Microsoft Learn, empaquetar a mano una app de escritorio (actualizada el 15/04/2026): https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-manual-conversion
- [M2] Microsoft Learn, MakeAppx (10/06/2025): https://learn.microsoft.com/en-us/windows/msix/package/create-app-package-with-makeappx-tool; SignTool (20/04/2026): https://learn.microsoft.com/en-us/windows/msix/package/sign-app-package-using-signtool
- [M3] Microsoft Learn, crear un certificado para firmar paquetes (10/06/2025): https://learn.microsoft.com/en-us/windows/msix/package/create-certificate-package-signing
- [M4] Microsoft Learn, plataformas soportadas por MSIX (27/01/2025): https://learn.microsoft.com/en-us/windows/msix/supported-platforms
- [M5] Microsoft Learn, extensiones de apps de escritorio empaquetadas, alias de ejecución (28/09/2026): https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/desktop-to-uwp-extensions; esquema `uap5:AppExecutionAlias`: https://learn.microsoft.com/en-us/uwp/schemas/appxpackage/uapmanifestschema/element-uap5-appexecutionalias
- [M6] Microsoft Learn, paquetes sin firmar (15/04/2026): https://learn.microsoft.com/en-us/windows/msix/package/unsigned-package
- [P1] Microsoft Learn, reservar el nombre (24/08/2026): https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/reserve-your-apps-name
- [P2] Microsoft Learn, identidad de la app (18/12/2025): https://learn.microsoft.com/en-us/windows/apps/publish/view-app-identity-details
- [P3] Microsoft Learn, requisitos del paquete MSIX (24/08/2026): https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/app-package-requirements; subir paquetes, despliegue gradual y actualizaciones obligatorias (03/12/2026): https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/upload-app-packages
- [P4] Microsoft Learn, opciones del envío y capacidades restringidas (17/08/2026): https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/manage-submission-options
- [P5] Microsoft Learn, clasificación por edades (23/08/2026): https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/age-ratings
- [P6] Microsoft Learn, ficha de la Store (18/12/2026): https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/add-and-edit-store-listing-info; capturas e imágenes (24/08/2026): https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/screenshots-and-images
- [P7] Microsoft Learn, propiedades (03/12/2026): https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/enter-app-properties; categorías (27/05/2026): https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/categories-and-subcategories; precio y mercados (16/12/2026): https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/price-and-availability
- [P8] Microsoft Learn, políticas de la Store, versión 7.20 (publicada el 15/09/2026, en vigor desde el 22/10/2026), secciones 10.1.1, 10.2.2, 10.2.3, 10.2.4 y 10.5.1: https://learn.microsoft.com/en-us/windows/apps/publish/store-policies
- [P9] Microsoft Learn, proceso de certificación (24/08/2026): https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/app-certification-process
- [P10] Microsoft Learn, FAQ de la Store (24/08/2026): https://learn.microsoft.com/en-us/windows/apps/publish/faq/get-started-with-the-microsoft-store
- [P11] Microsoft Learn, *package flights* (24/08/2026): https://learn.microsoft.com/en-us/windows/apps/publish/package-flights
- [R1] GitHub runner images, Windows Server 2025 (imagen 20261213): https://github.com/actions/runner-images/blob/main/images/windows/Windows2025-Readme.md y https://github.com/actions/runner-images/blob/main/README.md
- [S1] Microsoft Learn, Microsoft Store Developer CLI, visión general (06/10/2026): https://learn.microsoft.com/en-us/windows/apps/publish/msstore-dev-cli/overview; con GitHub Actions (30/08/2026): https://learn.microsoft.com/en-us/windows/apps/publish/msstore-dev-cli/github-actions
- [S2] `microsoft/msstore-cli`, releases (v0.4.5): https://github.com/microsoft/msstore-cli/releases
- [S3] Microsoft Learn, comandos de `msstore` (08/12/2026): https://learn.microsoft.com/en-us/windows/apps/publish/msstore-dev-cli/commands
- [S4] `microsoft/microsoft-store-apppublisher` (README): https://github.com/microsoft/microsoft-store-apppublisher
- [S5] Microsoft Learn, API de envíos de la Microsoft Store (09/03/2026): https://learn.microsoft.com/en-us/windows/uwp/monetize/create-and-manage-submissions-using-windows-store-services; gestionar envíos (26/11/2026): https://learn.microsoft.com/en-us/windows/uwp/monetize/manage-app-submissions
- [S6] Microsoft Learn, aplicaciones de Microsoft Entra en Partner Center (21/08/2025): https://learn.microsoft.com/en-us/windows/apps/publish/partner-center/manage-azure-ad-applications-in-partner-center
- [U1] Microsoft Learn, descargar e instalar actualizaciones desde la app (10/06/2025): https://learn.microsoft.com/en-us/windows/uwp/packaging/self-install-package-updates
- [V1] Microsoft Learn, entre bastidores de una app de escritorio empaquetada (actualizada el 12/10/2026): https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-behind-the-scenes
- [V2] Microsoft Learn, virtualización flexible (28/01/2026): https://learn.microsoft.com/en-us/windows/msix/desktop/flexible-virtualization
- [V3] Microsoft Learn, declaraciones de capacidades (03/12/2026), filas `runFullTrust` y `unvirtualizedResources`: https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/app-capability-declarations
- [V4] Microsoft Learn, `virtualization:FileSystemWriteVirtualization` (17/06/2026): https://learn.microsoft.com/en-us/uwp/schemas/appxpackage/uapmanifestschema/element-virtualization-filesystemwritevirtualization
- [W5] Microsoft Learn, Windows App Development CLI (09/11/2026): https://learn.microsoft.com/en-us/windows/apps/dev-tools/winapp-cli; `microsoft/winappCli` (v0.9.0) y su guía para empaquetar un exe: https://github.com/microsoft/winappCli/blob/main/docs/guides/packaging-cli.md

## Preguntas abiertas para el mapa

- **Prototipo previo:** ¿se hace un prototipo en CI (rama aparte, sin release) antes de escribir el PRD, para confirmar instalación en Server 2025, AppData, procesos hijos y askpass desde `WindowsApps`? ¿O se deja como primer corte, con riesgo de rehacer decisiones?
- **Preferencias de la copia de la Store:** ¿opción C (carpeta propia con importación única desde `%APPDATA%\Ramal`, recomendada), A (dejarlo a la virtualización y documentar que pueden divergir) o B (`unvirtualizedResources`, compartidas del todo pero con probable rechazo en la Store)?
- **Detección:** ¿en tiempo de ejecución con `GetCurrentPackageFullName` y un solo binario (recomendado), o feature de compilación? ¿Qué muestra Preferencias en la copia de la Store: casilla oculta o desactivada con una nota?
- **Alias `ramal.exe`:** ¿se declara? Da `ramal <ruta>` desde el terminal (algo que el NSIS no ofrece) y es la alternativa si el askpass por ruta no funciona.
- **Qué se publica en la release de GitHub:** ¿el `.msix` sin firmar solo como artefacto del workflow (recomendado), o también en la release como referencia?
- **Envío:** ¿a mano en la v0.6 (recomendado) o se intenta `msstore` desde el principio? Depende de algo que solo se sabe tras darse de alta: si una cuenta de particular puede asociar Entra ID.
- **Política de privacidad:** ¿dónde vive (`PRIVACY.md` en el repo, GitHub Pages) y qué dice de la comprobación de actualizaciones de la copia NSIS?
- **Nombre del editor:** ¿qué `PublisherDisplayName` se elige al darse de alta (nombre propio o "fcohermoso")? ¿Se alinea con el `publisher = "fcohermoso"` del `Cargo.toml`?
- **Calendario:** el alta, la reserva (caduca a los tres meses) y la primera certificación con `runFullTrust` (una o dos semanas) condicionan cuándo sale la v0.6 en la Store. ¿La v0.6 de GitHub espera a la Store o salen por separado?
- **Requisito de Windows:** ¿`MinVersion` 10.0.19041 (Windows 10 2004) para la copia de la Store? ¿Hay un mínimo ya fijado para Ramal con el que alinearlo?
