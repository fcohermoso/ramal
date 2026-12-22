# Prototipo: Ramal empaquetado como MSIX

Ticket: #157 (mapa #155). Fecha: 22 de diciembre de 2026.
Parte de [microsoft-store-msix.md](microsoft-store-msix.md) (#156) y comprueba sus riesgos marcados **(sin verificar)**. Prototipo desechable: el código vive en la rama [`proto/msix`](https://github.com/fcohermoso/ramal/tree/proto/msix) y no se fusiona.

En este documento, **verificado** significa comprobado en una ejecución de CI enlazada. **Sin verificar** significa que el runner no permite probarlo y queda como paso manual. **Inferencia** es una deducción que no se ha probado.

## Pregunta

¿Funciona el Ramal real (`ramal.exe` de `cargo build --release`) empaquetado como MSIX en Windows para lo que necesita? En concreto:

1. **CI:** ¿se genera, se firma con un certificado de prueba, se instala, se arranca y se desinstala en `windows-latest`?
2. **Detección:** ¿`GetCurrentPackageFullName` reconoce la copia empaquetada?
3. **git desde la app empaquetada:** ¿corren git y GCM y dónde escriben?
4. **git lanzando `ramal.exe` de `WindowsApps`:** ¿puede usarlo como askpass y como editor del rebase guiado, por su ruta y por el alias?
5. **AppData:** ¿dónde acaban `settings.toml` y `state.json`?

## Respuesta corta

| # | Riesgo | Veredicto | Resumen |
|---|---|---|---|
| 1 | Instalar el MSIX en el runner | **Verificado** | `MakeAppx` + `signtool` + `Add-AppxPackage` funcionan en Windows Server 2025 (`windows-latest`). Abre la ventana por el alias, por `shell:AppsFolder` y por su ruta, y se desinstala del todo. Se añaden unos 2 minutos a la compilación. |
| 1b | El alias pasa argumentos | **Verificado** | `ramal.exe C:\proto\repo` por el alias abre el repo (título "repo — Ramal"). |
| 2 | `GetCurrentPackageFullName` | **Verificado** | Devuelve `fcohermoso.RamalPrueba_0.5.0.0_x64__dgstn524w9xd8` si se lanza por el alias, por la ruta y desde git. Un hijo que no es del paquete (PowerShell) no tiene identidad (`0x80073D54`). |
| 3 | git y GCM desde la app empaquetada | **Verificado** en CI, salvo la ventana de GCM | git 2.56.1 y GCM 3.1.0 arrancan desde el paquete con el entorno de Ramal. `git ls-remote https://github.com/…` funciona. git y su `sh` corren **sin identidad de paquete** y escriben en el `%APPDATA%` real. Que GCM pida credenciales de verdad queda **sin verificar** (paso manual M2). |
| 4 | git ejecuta el `ramal.exe` de `WindowsApps` | **Verificado** | `GIT_SEQUENCE_EDITOR`, `GIT_EDITOR` y `GIT_ASKPASS` funcionan con la ruta `C:\Program Files\WindowsApps\…\ramal.exe` (con espacios) y con el alias. El askpass habló con una tubería de prueba que hacía de Ramal. Un proceso sin paquete conecta con la tubería `ramal-<usuario>.sock` de la copia empaquetada. Con la UI real, pasos manuales M3 y M4. |
| 5 | Virtualización de AppData | **Sin verificar** | En el runner, Ramal empaquetado corre con **integridad alta** (administrador) y **no se virtualiza nada**: los ficheros nuevos, el `.tmp` + `rename` y `state.json` van al `%APPDATA%\Ramal` real. No se consiguió lanzarlo con integridad media (`runas /trustlevel` y una tarea `Limited` siguieron en alta). Paso manual M1. La opción C de #156 (carpeta propia con importación) no depende de este resultado. |

Ningún riesgo **falla**. Lo que queda abierto es el comportamiento de AppData con un usuario normal y las pruebas con la UI (GCM, askpass y rebase), descritos en [Pasos manuales](#pasos-manuales-pendientes).

## Qué se hizo

- [`proto-msix.yml`](https://github.com/fcohermoso/ramal/blob/proto/msix/.github/workflows/proto-msix.yml), en `windows-latest`:
  - compila `cargo build --release --locked -p ramal`;
  - genera los logos (150, 44 y 50 px) desde el marco PNG de 256 px de `icons/icon.ico`;
  - escribe el manifiesto de #156 (`packagedClassicApp`, `mediumIL`, `runFullTrust`, alias `ramal.exe`, `MinVersion` 10.0.19045.0, `en-us` y `es-es`) con la identidad de prueba `fcohermoso.RamalPrueba` / `CN=Ramal Prueba MSIX`;
  - `makeappx pack /h SHA256`, certificado con `New-SelfSignedCertificate`, `signtool sign /fd SHA256`, `.cer` en `LocalMachine\TrustedPeople`;
  - sube como artefacto el `.msix` sin firmar, la copia firmada y el `.cer`;
  - instala, arranca, prueba y desinstala.
- Un modo de diagnóstico solo del prototipo, [`ramal --diag-package <informe>`](https://github.com/fcohermoso/ramal/blob/proto/msix/crates/ramal/src/diag.rs). Escribe en un fichero fuera de AppData:
  - `GetCurrentPackageFullName` y `GetCurrentPackageFamilyName`, por FFI directa a `kernel32`;
  - la integridad del proceso, sacada de `whoami /groups`;
  - un fichero nuevo y un `.tmp` + `rename` sobre un fichero que ya existía en `%APPDATA%\Ramal`, como hace `SettingsFile::save`;
  - un hijo `ramal.exe --diag-child`, con `Command::new`;
  - un hijo PowerShell que pregunta su identidad por WinRT;
  - git lanzado con `Git::locate` + `Git::command`, igual que Ramal: `config --file` (fichero nuevo en AppData), `credential-manager --version`, `ls-remote https`, y un alias `!sh` que escribe en AppData.
- **Desviación:** `workflow_dispatch` no se puede lanzar si el workflow no está en la rama por defecto (`HTTP 404: workflow proto-msix.yml not found on the default branch`). Como este no se fusiona, se añadió `push: branches: [proto/msix]`. No hace falta en `instaladores.yml`, que ya está en `main`.

Ejecuciones:

| Ejecución | Resultado |
|---|---|
| [51003769721](https://github.com/fcohermoso/ramal/actions/runs/51003769721) | Falla al generar los logos: `Icon.ToBitmap()` de .NET Framework no lee el marco PNG de 256 px (`Requested range extends past the end of the array`). Se cambió por la extracción directa del PNG. |
| [51005434757](https://github.com/fcohermoso/ramal/actions/runs/51005434757) | Todo bien salvo el askpass, por un fallo del arnés: PowerShell 5.1 mandó mal la entrada a `git credential fill` (`refusing to work with credential missing protocol field`). |
| [51008549372](https://github.com/fcohermoso/ramal/actions/runs/51008549372) | Todo en verde. Añade la integridad del proceso y la identidad de un hijo ajeno al paquete. |
| [51010578874](https://github.com/fcohermoso/ramal/actions/runs/51010578874) | **La de referencia.** 44 comprobaciones bien. Las 4 que fallan son los intentos de integridad media. Su artefacto [`ramal-msix-prueba`](https://github.com/fcohermoso/ramal/actions/runs/51010578874) es el que se usa en los pasos manuales (caduca el 22/03/2027). |

## Resultados

### 1. CI: generar, firmar, instalar, arrancar y desinstalar (verificado)

- El runner es "Microsoft Windows Server 2025 Datacenter", 10.0.26100. Lleva git 2.56.1.windows.2 y GCM 3.1.0.
- El **modo desarrollador ya está activo** en la imagen (`AppModelUnlock\AllowDevelopmentWithoutDevLicense = 1`). UAC también (`EnableLUA = 1`), pero con `ConsentPromptBehaviorAdmin = 0`, y el job corre como `runneradmin` con integridad alta.
- `makeappx.exe` y `signtool.exe` están en `C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64`. Se localizan con `Get-ChildItem`, como proponía #156.
- `MakeAppx` acepta el manifiesto con `MinVersion="10.0.19045.0"` sin avisos. La firma con el certificado efímero funciona. Fuera de `TrustedPeople`, `Get-AuthenticodeSignature` da `UnknownError`, como se esperaba.
- `Add-AppxPackage` instala sin errores con Windows PowerShell 5.1 (`shell: powershell`). `Get-AppxPackage` da:
  - `SignatureKind: Developer`;
  - `InstallLocation: C:\Program Files\WindowsApps\fcohermoso.RamalPrueba_0.5.0.0_x64__dgstn524w9xd8`;
  - `PackageFamilyName: fcohermoso.RamalPrueba_dgstn524w9xd8`. El sufijo sale del `Publisher` y es estable para el mismo certificado.
- `THIRD-PARTY-NOTICES.txt` está en `InstallLocation`.
- El alias es `%LOCALAPPDATA%\Microsoft\WindowsApps\ramal.exe`: 0 bytes, atributos `Archive, ReparsePoint`. Esa carpeta está en el `PATH` del job.
- Ventana (`MainWindowTitle` "Ramal"; el proceso es el `ramal.exe` de `WindowsApps`):
  - por el alias, y sigue abierta 5 s;
  - por `Start-Process "shell:AppsFolder\<PFN>!Ramal"`;
  - por la ruta de `WindowsApps` lanzada directamente.
- El **alias pasa los argumentos**: con `ramal.exe C:\proto\repo` el título es "repo — Ramal".
- `Remove-AppxPackage`:
  - el paquete desaparece de `Get-AppxPackage`;
  - se quita el alias;
  - se borra `%LOCALAPPDATA%\Packages\<PFN>`;
  - lo que se escribió en el `%APPDATA%\Ramal` real (por ejemplo `state.json`) **se queda**.
- Tiempo: el paso MSIX y todas las pruebas suman menos de 2 minutos sobre la compilación con caché (job completo: 2 min 54 s).

### 2. Detección con `GetCurrentPackageFullName` (verificado)

- Lanzado por la ruta, por el alias o por git, el proceso devuelve `fcohermoso.RamalPrueba_0.5.0.0_x64__dgstn524w9xd8`. La FFI es la de #156: una primera llamada con buffer nulo devuelve 122 (`ERROR_INSUFFICIENT_BUFFER`).
- **Un `ramal.exe` del paquete lanzado por un proceso sin paquete** (git como editor o askpass) **también tiene identidad**: el exe está dentro del paquete. Para Ramal da igual, porque esos modos no buscan actualizaciones. Pero corrige la suposición de #156 §4 de que el askpass "podría correr sin identidad".
- Un hijo `ramal.exe` (el mismo exe, con `Command::new`) hereda la identidad.
- **Un hijo que no es del paquete** (`powershell`) no la tiene: `The process has no package identity. (Exception from HRESULT: 0x80073D54)`.

### 3. git y GCM desde la app empaquetada (verificado, salvo la ventana de GCM)

- `Git::locate` desde el paquete encuentra `C:\Program Files\Git\bin\git.exe` (por el `PATH` del runner) y lee su versión.
- Con el entorno de `Git::command` (`LC_ALL=C`, `GIT_TERMINAL_PROMPT=0`, `CREATE_NO_WINDOW`):
  - `git credential-manager --version` → `3.1.0+5c25c980…`;
  - `git ls-remote https://github.com/fcohermoso/ramal.git HEAD` → código 0 con el SHA de `main`, es decir, `git-remote-https` sale a la red desde el paquete;
  - `config --show-origin credential.helper` → `manager`, del `gitconfig` del sistema.
- Dónde escriben los hijos:
  - git escribe un fichero nuevo (`config --file %APPDATA%\Ramal\diag-child-git.txt`) en el `%APPDATA%` real;
  - el `sh` que git lanza para un alias `!…` también.
- Combinado con el punto 2, los hijos que no son del paquete **corren fuera del contenedor**, que es lo que dice `PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY`. No hace falta pedir *breakaway* en `ramal-git::git`.
- **Sin verificar:** que GCM abra su ventana cuando falta la credencial y guarde lo que el usuario escribe en el Administrador de credenciales real. Necesita escritorio interactivo y una cuenta real. Paso manual M2. Por lo anterior es muy probable que funcione igual que en la copia NSIS **(inferencia)**: GCM es un hijo sin identidad y se vio que escribe fuera del paquete.

### 4. git ejecuta el `ramal.exe` de `WindowsApps` (verificado)

Desde PowerShell sin paquete, con git 2.56.1. "Ruta" es `C:/Program Files/WindowsApps/fcohermoso.RamalPrueba_0.5.0.0_x64__dgstn524w9xd8/ramal.exe`, entre comillas simples dentro de la orden. "Alias" es `%LOCALAPPDATA%\Microsoft\WindowsApps\ramal.exe`.

| Prueba | Ruta | Alias |
|---|---|---|
| `GIT_SEQUENCE_EDITOR="'<exe>' --rebase-todo 'C:/proto/plan.txt'"` + `git rebase -i HEAD~2` (plan que invierte dos commits) | Bien: `c2,c3,c1`, "Successfully rebased" | Bien |
| `GIT_EDITOR="'<exe>' --rebase-todo --message 'C:/proto/msg-use.txt'"` + `git commit --amend` | Bien: el asunto pasa a "mensaje desde ramal" | Bien |
| `GIT_ASKPASS=<exe>` + `RAMAL_ASKPASS_TOKEN` / `RAMAL_ASKPASS_SOCKET` + `git -c credential.helper= credential fill` | Bien: la tubería recibe `{"askpass":{"token":"t1","prompt":"Username for 'https://example.invalid': "}}` y luego la de `Password`, y git devuelve `password=respuesta-prueba` | Bien |
| `git -c "alias.diag=!'<exe>' --diag-package …" diag` (git → `sh` → exe) | Arranca, con identidad de paquete | Arranca, con identidad |

- La tubería de prueba era un `NamedPipeServerStream('ramal-probe.sock')` de PowerShell. Así se comprueba que el askpass, lanzado por git desde `WindowsApps`, conecta con una tubería de **otro** proceso sin paquete.
- La otra dirección también funciona: con la copia empaquetada abierta, un `NamedPipeClientStream` de PowerShell (sin paquete) conecta con `ramal-runneradmin.sock`, manda `[]` y recibe `ok`.
- Consecuencias:
  - Ramal puede seguir pasando `current_exe()` a git. Empaquetado, es la ruta de `WindowsApps`, que git ejecuta sin problemas también desde `sh`. No hace falta cambiar al alias.
  - La única pega es que la ruta lleva la versión. Si la Store actualizara el paquete en mitad de un rebase con Ramal abierto, la ruta guardada en el entorno de git dejaría de existir. La Store no suele actualizar una app abierta **(inferencia)**, y el alias sería la alternativa.

### 5. AppData (sin verificar con integridad media)

Antes de cada diagnóstico se creó `%APPDATA%\Ramal\diag-existing.txt` con `outside`. Esto se observó en el runner:

| Qué | Dónde acabó |
|---|---|
| Fichero nuevo `diag-new.txt` escrito por el paquete | `%APPDATA%\Ramal` real |
| `.tmp` + `rename` sobre `diag-existing.txt` | El fichero real pasa a "renamed from package" |
| Fichero nuevo del hijo `ramal.exe`, de git y del `sh` de git | `%APPDATA%\Ramal` real |
| `state.json` de la GUI tras cerrar la ventana (`CloseMainWindow`) | `%APPDATA%\Ramal` real (796 bytes) |
| `%LOCALAPPDATA%\Packages\<PFN>\LocalCache\Roaming` | Solo `Microsoft\Windows\Start Menu\Programs` (vacío), creado por el sistema; nunca aparece `Ramal` |

- **No hubo ninguna virtualización.** Pero el proceso tenía **integridad alta** (`Mandatory Label\High Mandatory Level`), porque el job corre como administrador.
- Se intentó con integridad media de dos formas, y las dos siguieron en alta:
  - `runas /trustlevel:0x20000 "<alias> --diag-package …"`;
  - una tarea programada `S4U` con `RunLevel Limited` que lanza el alias.
- Learn describe la redirección de escrituras para un usuario normal, y no consta que se aplique a procesos elevados. Por eso el resultado del runner **no sirve para saber qué pasa en el Windows de un usuario**. Queda para el paso manual M1.
- **Hallazgo útil:** si alguien ejecuta Ramal empaquetado como administrador, escribe en el `%APPDATA%\Ramal` real, **compartido con la copia NSIS**. Es otra razón para la opción C de #156 (carpeta explícita del paquete con importación única): se comporta igual haya o no virtualización, y con cualquier nivel de integridad **(inferencia)**.

### Otros hallazgos

- **Instancia única compartida:** las dos copias usan la misma tubería `ramal-<USERNAME>.sock`, y cruza la frontera del paquete (punto 4). Si la copia NSIS está abierta, lanzar la de la Store le pasa las rutas y termina, y al revés. Hay que tenerlo en cuenta en los pasos manuales y decirlo en el PRD.
- **Logos:** `System.Drawing.Icon.ToBitmap()` de .NET Framework no lee marcos PNG. Si el PRD sigue con PNG versionados en `crates/ramal/icons/msix/` generados por `icons/build.mjs` (#156 §2.3), el problema no existe.
- **PowerShell:** se usó Windows PowerShell 5.1 (`shell: powershell`) para el módulo Appx. Con `pwsh` 7 no se probó.

## Pasos manuales pendientes

En el Windows 10/11 del usuario. Los pasos marcados **(admin)** necesitan una PowerShell como administrador; el resto, una PowerShell normal. **Cierra antes cualquier Ramal abierto** (la copia NSIS incluida): comparten la instancia única (ver [Otros hallazgos](#otros-hallazgos)).

### Preparación

```powershell
# 1. Descargar el artefacto de la ejecución de referencia
gh run download 51010578874 -R fcohermoso/ramal -n ramal-msix-prueba -D $env:TEMP\ramal-msix
cd $env:TEMP\ramal-msix      # ramal-prueba-firmado.msix, ramal-prueba.cer, ramal_0.5.0.0_x64.msix

# 2. (admin) Confiar en el certificado de prueba (solo vale para este paquete)
Import-Certificate -FilePath .\ramal-prueba.cer -CertStoreLocation Cert:\LocalMachine\TrustedPeople

# 3. Instalar (PowerShell normal, sin admin)
Add-AppxPackage .\ramal-prueba-firmado.msix
Get-AppxPackage fcohermoso.RamalPrueba | Format-List PackageFullName, InstallLocation

# 4. Copia de seguridad de las preferencias actuales
Copy-Item -Recurse $env:APPDATA\Ramal $env:TEMP\Ramal-backup -ErrorAction SilentlyContinue
$pkgData = "$env:LOCALAPPDATA\Packages\fcohermoso.RamalPrueba_dgstn524w9xd8"
$alias = "$env:LOCALAPPDATA\Microsoft\WindowsApps\ramal.exe"
```

- El certificado de prueba caduca el 20/02/2027 y el artefacto el 22/03/2027. Si `Add-AppxPackage` se queja de la firma, relanza la ejecución con `gh run rerun 51010578874 -R fcohermoso/ramal` y descarga el artefacto nuevo. El `.cer` cambia en cada ejecución.
- El modo desarrollador (Configuración → Sistema → Para programadores) **no hace falta** con el certificado en `TrustedPeople`.
- **Sin admin pero con modo desarrollador**, hay una alternativa: renombrar `ramal_0.5.0.0_x64.msix` a `.zip`, extraerlo y ejecutar `Add-AppxPackage -Register <carpeta>\AppxManifest.xml`. Instala desde esa carpeta y no desde `WindowsApps`, así que no sirve para M3 y M4 por la ruta.

### M1. AppData con integridad media (riesgo 5)

```powershell
New-Item -ItemType Directory -Force $env:APPDATA\Ramal | Out-Null
Set-Content $env:APPDATA\Ramal\diag-existing.txt 'outside'
Start-Process $alias -ArgumentList '--diag-package', "$env:TEMP\diag-m1.txt" -Wait
Get-Content $env:TEMP\diag-m1.txt                 # integrity debe decir Medium Mandatory Level
Get-ChildItem $env:APPDATA\Ramal                  # ¿está diag-new.txt? ¿y diag-child-git.txt?
Get-Content $env:APPDATA\Ramal\diag-existing.txt  # ¿outside o renamed from package?
Get-ChildItem -Recurse "$pkgData\LocalCache\Roaming\Ramal" -ErrorAction SilentlyContinue
```

Después:

1. Abre "Ramal (prueba)" desde Inicio, cambia una preferencia (por ejemplo el tema), mueve la ventana y ciérrala.
2. Mira dónde cambiaron `settings.toml` y `state.json`: `Get-ChildItem $env:APPDATA\Ramal, "$pkgData\LocalCache\Roaming\Ramal" | Format-Table FullName, LastWriteTime`.
3. Abre la copia NSIS y comprueba si ve el tema nuevo.
4. Anota los resultados.
5. Limpia: `Remove-Item $env:APPDATA\Ramal\diag-*`.

### M2. Fetch con GCM desde la copia empaquetada (riesgo 3)

1. Elige un clon con remoto HTTPS que pida credenciales, por ejemplo un repo privado de GitHub.
2. Para que GCM tenga que preguntar, borra la credencial guardada. Tendrás que volver a iniciar sesión, que es justo lo que se prueba:
   - `cmdkey /list | Select-String git:` para ver cuál es;
   - `cmdkey /delete:git:https://github.com`.
3. Abre el clon en "Ramal (prueba)" (`& $alias C:\ruta\al\clon`) y pulsa **Fetch**.
4. Esperado:
   - aparece la ventana de Git Credential Manager (anota si sale encima de Ramal);
   - tras iniciar sesión, el fetch termina bien;
   - `cmdkey /list | Select-String git:` vuelve a mostrar la credencial;
   - `Test-Path "$pkgData\LocalCache\Local\GitCredentialManager"` da `False`;
   - `git -C C:\ruta\al\clon fetch` desde una terminal ya no pregunta.

### M3. Askpass de Ramal desde la UI (riesgo 4, con la UI real)

1. En un clon de prueba con remoto HTTPS privado, ejecuta `git -C C:\ruta\al\clon config credential.helper ""`. El valor vacío anula GCM solo en ese repo.
2. En "Ramal (prueba)", **Fetch**. Esperado: **el diálogo de Ramal** pide usuario y contraseña (usa un token). El fetch termina bien.
3. Si usas SSH con passphrase o un host nuevo, repite con un remoto SSH: el diálogo de Ramal pide la passphrase o la huella.
4. Deshaz el cambio: `git -C C:\ruta\al\clon config --unset credential.helper`.

### M4. Rebase guiado desde la UI (riesgo 4, con la UI real)

```powershell
git init C:\temp\rebase-msix; cd C:\temp\rebase-msix
1..4 | % { Set-Content "f$_.txt" $_; git add .; git commit -m "c$_" }
& $alias C:\temp\rebase-msix
```

1. En Ramal, rebase guiado sobre `c1`: reordena `c3` y `c4` y descarta `c2`. Aplica.
2. Prueba también "Continuar con otro mensaje…" en un rebase con conflicto, si es cómodo.
3. Esperado: termina sin errores y `git log --oneline` muestra el orden elegido.

### M5. Desinstalar y limpiar

```powershell
Get-AppxPackage fcohermoso.RamalPrueba | Remove-AppxPackage
Test-Path $pkgData                       # False
Get-ChildItem $env:APPDATA\Ramal         # comparar con $env:TEMP\Ramal-backup
# (admin) quitar el certificado de prueba
Get-ChildItem Cert:\LocalMachine\TrustedPeople | ? Subject -eq 'CN=Ramal Prueba MSIX' | Remove-Item
```

Los resultados de M1 a M4 se añaden a este documento o se comentan en #157.

## Consecuencias para el PRD 05

- **El job MSIX va en `instaladores.yml`, en el mismo runner**, sin activar el modo desarrollador ni cambiar de imagen. Basta con `MakeAppx`, el certificado efímero en `TrustedPeople` y `Add-AppxPackage` con `shell: powershell`. Comprobaciones que conviene conservar, todas automatizadas aquí:
  - instala;
  - lleva `THIRD-PARTY-NOTICES.txt`;
  - abre la ventana por el alias y por `shell:AppsFolder`;
  - el alias pasa una ruta (título "repo — Ramal");
  - `GIT_SEQUENCE_EDITOR` y `GIT_EDITOR` con el `ramal.exe` de `WindowsApps`;
  - se desinstala del todo.
- **Detección:** `GetCurrentPackageFullName` en tiempo de ejecución funciona tal como se decidió. El askpass y el editor lanzados por git también se ven "empaquetados"; no importa.
- **Comprobar la identidad en CI:** el producto no necesita un flag de diagnóstico. Se puede probar con un test unitario (sin paquete devuelve `false`) y con la lista manual ("en la copia de la Store no aparece *Buscar actualizaciones*"). Si el PRD quiere comprobarlo en CI, haría falta una salida oculta como el `--diag-package` del prototipo. Es una decisión del PRD; la recomendación es no añadirla **(inferencia)**.
- **git y GCM:**
  - no hace falta *breakaway* ni ningún cambio en `ramal-git`: los hijos corren sin identidad y escriben en las rutas reales;
  - `current_exe()` sigue sirviendo como `GIT_ASKPASS`, `SSH_ASKPASS` y editor, sin pasar por el alias;
  - falta confirmar a mano la ventana de GCM (M2), que no se espera que cambie.
- **AppData:** se mantiene la opción C (carpeta propia del paquete e importación única desde `%APPDATA%\Ramal`). El prototipo la refuerza: con integridad alta no hay virtualización, así que solo una carpeta explícita da el mismo resultado en todos los casos.
  - La lógica de importación no debe suponer que existe la copia privada de `LocalCache`.
  - Sus tests deben usar rutas explícitas, no la virtualización.
  - M1 dirá cómo se comporta la virtualización con integridad media. No cambia la decisión, pero sí lo que se cuente a los usuarios que tengan las dos copias.
- **Instancia única:** el PRD debe decir que la copia NSIS y la de la Store comparten la instancia (la primera que se abre recibe las rutas de la otra), o separar las tuberías por canal. Es una decisión pendiente para el mapa.
- **Logos:** PNG versionados en `crates/ramal/icons/msix/`, no generados en el runner desde el `.ico`.
- **Manifiesto:** el de #156 con `MinVersion="10.0.19045.0"` vale tal cual. Solo cambian la identidad y el `Publisher`, que salen de Partner Center.

## Fuentes

- Ejecuciones: [51003769721](https://github.com/fcohermoso/ramal/actions/runs/51003769721), [51005434757](https://github.com/fcohermoso/ramal/actions/runs/51005434757), [51008549372](https://github.com/fcohermoso/ramal/actions/runs/51008549372), [51010578874](https://github.com/fcohermoso/ramal/actions/runs/51010578874) (de referencia).
- Código del prototipo: rama [`proto/msix`](https://github.com/fcohermoso/ramal/tree/proto/msix) ([`proto-msix.yml`](https://github.com/fcohermoso/ramal/blob/proto/msix/.github/workflows/proto-msix.yml), [`diag.rs`](https://github.com/fcohermoso/ramal/blob/proto/msix/crates/ramal/src/diag.rs)).
- Investigación previa y fuentes primarias: [microsoft-store-msix.md](microsoft-store-msix.md) y [credenciales-sin-terminal.md](credenciales-sin-terminal.md).
