# Firma de código en Windows para un particular en la UE

Ticket: #153 (mapa #155). Fecha de corte: 22 de diciembre de 2026.
Parte de [empaquetado-firma.md](empaquetado-firma.md) (diciembre de 2026, con el repo aún privado) y la actualiza. El código de cargo-packager citado es el de la etiqueta `cargo-packager-v0.11.8`, la versión que fija `instaladores.yml`. Lo marcado **(sin verificar)** no se ha podido confirmar en una fuente primaria. Lo marcado **(inferencia)** es una deducción a partir de las fuentes, no algo que digan.

## Pregunta

¿Qué vía de firma de código en Windows puede usar hoy un mantenedor particular residente en España para Ramal, y cómo encaja cada una en `instaladores.yml` (cargo-packager 0.11.8, NSIS por usuario)? En concreto:

- SignPath Foundation, Certum Open Source (SimplySign) y Azure Artifact Signing.
- Microsoft Store con MSIX.
- Qué firmar y cómo con cargo-packager.
- Qué gana el usuario con SmartScreen y Smart App Control en cada vía.

## Respuesta corta

- **Azure Artifact Signing sigue cerrado a particulares de la UE.** La quickstart, actualizada el 20 de noviembre de 2026, dice: "Individual developers must be located in the United States or Canada". Las organizaciones de la UE sí pueden [A1]. No hay rastro de ampliación, preview ni lista de espera. Solo sería viable creando una entidad jurídica.
- **Certum Open Source en la nube es la vía más directa a nombre propio:**
  - Cuesta **49 €** y dura 1 año. Lo emiten en 1 a 5 días, solo a particulares y para software no comercial [C1][C2][C3].
  - El certificado lleva "Open Source Developer" en el CN y en la O [C3].
  - Se firma desde un runner sin intervención con **jsign** (`--storetype CERTUMCLOUD`). La contraseña es `email|semilla TOTP` y jsign la lee de una variable de entorno [J1]. Es una integración de jsign, no de Certum, y no se ha encontrado qué opina Certum de firmar sin intervención.
- **SignPath Foundation es gratis, pero encaja mal con cargo-packager y con un mantenedor solo:**
  - El editor que ve el usuario es **"SignPath Foundation"** [S1].
  - Cada release necesita aprobación manual [S1], y para OSS la petición tiene que salir de un artefacto de GitHub Actions en runners de GitHub [S2].
  - No sabe abrir un instalador NSIS [S3]. Firmar `ramal.exe`, el desinstalador y el instalador obliga a sacar la firma fuera de cargo-packager y a hacer **dos peticiones (dos aprobaciones) por release** (inferencia).
  - Los términos hablan de "equipo" y exigen una "reputación verificable" sin cifras [S1]. No está claro que acepten a un mantenedor solo con un proyecto pequeño.
- **Microsoft Store:**
  - El registro de particulares es gratis: DNI o pasaporte y un selfi [M1].
  - Con **MSIX**, la Store firma el paquete y Microsoft dice que esas apps "are never subject to SmartScreen download warnings" [W1].
  - Generar el MSIX es trabajo aparte: cargo-packager no lo hace. Hacen falta `AppxManifest.xml`, logos PNG, `MakeAppx pack` y la capacidad restringida `runFullTrust`, justificada en el envío [M2][M3].
  - Convive con el NSIS, pero con datos separados en parte [M4] y con un actualizador que no debe actuar en la copia de la Store.
  - Subir el EXE/MSI a la Store no ahorra el certificado: tiene que venir firmado de una CA del programa raíz de Microsoft [M5].
- **cargo-packager ya firma las tres piezas si se le da con qué:** con `certificate-thumbprint` o `sign-command` firma `ramal.exe` antes de empaquetar, el desinstalador con `!uninstfinalize` dentro de makensis y el instalador al final [P1][P2][P3].
  - El sello de tiempo solo lo pone en la ruta de `signtool`, con `timestamp-url` (y `tsp = true` para RFC 3161).
  - Con `sign-command`, el sello de tiempo es cosa del comando.
- **Smart App Control es lo que más pesa:** bloquea ejecutables sin firmar que no tengan reputación, y permite los firmados por una CA del Trusted Root Program aunque no tengan reputación [W2][W1].
  - Por tanto hay que firmar también `ramal.exe` y `uninstall.exe`, no solo el instalador.
  - SmartScreen seguirá avisando ("no reconocida", ya con el nombre del editor) hasta que el certificado o el hash ganen reputación. Microsoft habla de "several weeks and hundreds of clean installs" [W1].
- **Recomendación:** **Certum Open Source con jsign** como vía principal, firmando las tres piezas dentro de `cargo packager` solo en las etiquetas `v*` y comprobando las firmas en el job que ya instala y desinstala.
  - Coste: 49 €/año más guardar la semilla TOTP como secreto.
  - **SignPath Foundation** como alternativa gratuita si no importa que el editor sea "SignPath Foundation" y se aceptan dos aprobaciones por release y un workflow más largo.
  - **Store con MSIX**, mejor "más adelante", como canal adicional.
  - **Artifact Signing**, solo si se crea una entidad por otros motivos.

## 1. Qué hace hoy el empaquetado

- `crates/ramal/Cargo.toml` tiene `[package.metadata.packager]` con `publisher = "fcohermoso"`, `before-packaging-command = "cargo build --release --locked -p ramal"` y una sección `nsis` vacía. No hay sección `windows`, así que **no se firma nada**.
- `.github/workflows/instaladores.yml`:
  - Corre a mano o con etiquetas `v*` en `windows-latest`.
  - Instala `cargo-packager` 0.11.8, ejecuta `cargo packager --release -p ramal` y sube `*-setup.exe`.
  - Después instala en silencio (`/S`), comprueba la ruta `%LOCALAPPDATA%\Ramal`, arranca `ramal.exe` y desinstala con `uninstall.exe /S`.
  - Ese job es el sitio natural para comprobar las firmas.

## 2. Cómo firma cargo-packager 0.11.8

### 2.1 Qué firma y cuándo

En `package/nsis/mod.rs`, si `config.can_sign()` (hay `certificate_thumbprint` o `sign_command`) [P1]:

1. **`ramal.exe`**, en su sitio (`binaries-dir`, es decir `target/release/ramal.exe`), **antes** de generar el `.nsi`: `codesign::try_sign(&main_binary_path, config)`.
2. **El desinstalador**: mete en la plantilla `uninstaller_sign_cmd = format!("{:?}", sign_command("%1", ...))`. La plantilla hace `!uninstfinalize '${UNINSTALLERSIGNCOMMAND}'` [P2], así que makensis firma `uninstall.exe` mientras compila, antes de incrustarlo en el instalador. El `WriteUninstaller "$INSTDIR\uninstall.exe"` del instalador escribe ese binario ya firmado.
3. **El instalador** `*-setup.exe`, después de makensis: `codesign::try_sign(&installer_path, config)`.

Solo firma el binario principal. Los recursos (`THIRD-PARTY-NOTICES.txt`) no son ejecutables. Si algún día se añade otro `.exe` o una `.dll`, habría que firmarlos a mano.

### 2.2 Las dos formas de configurarlo

Campos de `WindowsConfig` [P3]:

| Campo | Qué hace |
|---|---|
| `certificate-thumbprint` | Huella SHA-1 de un certificado del almacén de Windows. Usa `signtool.exe`, que busca en el Windows SDK a partir del registro (`KitsRoot10`) [P1]. |
| `digest-algorithm` | Por defecto `sha256` (`/fd`). |
| `timestamp-url` | Servidor de sello de tiempo. **Sin él, `signtool` no pone sello.** |
| `tsp` | Con `true` usa RFC 3161 (`/tr` + `/td`). Con `false`, el sello Authenticode antiguo (`/t`). |
| `sign-command` | Comando libre con `%1` en el lugar de la ruta. **Sustituye a `signtool` del todo**: `timestamp-url` y `tsp` se ignoran, así que el comando tiene que poner su propio sello. |

Detalles del `sign-command` que hay que tener en cuenta [P1]:

- Se trocea con `split(' ')`: no admite argumentos con espacios ni comillas. `%1` solo se sustituye si es un argumento entero.
- Para el desinstalador se ejecuta **desde la carpeta intermedia de NSIS** (`current_dir(intermediates_path)`), así que una ruta relativa a un script del repo **no** sirve. Hay que usar un programa del `PATH` o una ruta absoluta (inferencia a partir del código).
- Si el comando falla, cargo-packager falla (`CustomSignCommandFailed`). No hay firma "a medias" en silencio.
- `cargo packager -c/--config` acepta un fichero o un JSON en línea [P4]. No se ha comprobado si se combina con el `Cargo.toml` o lo sustituye **(sin verificar)**. La alternativa sencilla es añadir la sección `[package.metadata.packager.windows]` al `Cargo.toml` solo en el job de la etiqueta, para que los builds locales y los de ramas sigan sin firmar.

### 2.3 Herramientas en el runner

La imagen Windows Server 2025 de GitHub trae el Windows SDK 10.0.26100 y JDK 8, 11, 17 (por defecto), 21 y 25 [R1]. Que `signtool.exe` y `makeappx.exe` estén ahí se deduce del SDK, porque la lista no los nombra (inferencia). Tampoco se ha comprobado que `windows-latest` apunte ya a la imagen 2025 **(sin verificar)**.

### 2.4 Comprobarlo en el workflow

En el paso "Instalar, arrancar y desinstalar" ya están el instalador, el `ramal.exe` instalado y el `uninstall.exe` instalado. Comprobar las copias **instaladas** demuestra además que el instalador llevaba dentro los binarios firmados:

```powershell
function Assert-Signed($path, $subject) {
  $s = Get-AuthenticodeSignature $path
  Assert ($s.Status -eq 'Valid') "$path: firma válida ($($s.Status))"
  Assert ($s.SignerCertificate.Subject -match $subject) "$path: editor esperado"
  Assert ($null -ne $s.TimeStamperCertificate) "$path: lleva sello de tiempo"
}
Assert-Signed $setup               'Open Source Developer'   # o 'SignPath Foundation'
Assert-Signed "$dir\ramal.exe"     'Open Source Developer'
Assert-Signed "$dir\uninstall.exe" 'Open Source Developer'
```

`Get-AuthenticodeSignature` devuelve `Status`, `SignerCertificate` y `TimeStamperCertificate` (cmdlet estándar de PowerShell; no se ha releído su página para este ticket). Esa comprobación tiene que ir solo en las ejecuciones que firman (etiquetas). En las manuales sin secretos hay que comprobar lo contrario o nada.

## 3. Las vías, una por una

### 3.1 Azure Artifact Signing

- **Elegibilidad (sin cambios en 2026):**
  - Organizaciones de EE. UU., Canadá, UE, Reino Unido, Australia, Nueva Zelanda, Japón, Corea del Sur, Singapur, Suiza, Noruega e Israel.
  - "Individual developers must be located in the United States or Canada".
  - Las restricciones no se aplican a *Private Trust*, que no sirve para distribuir al público [A1].
- **Organización:** pide nombre legal, identificador fiscal, dirección y un correo del dominio de la entidad. La validación tarda de 1 a 30 días hábiles [A1]. No se ha comprobado si un autónomo español cuenta como organización **(sin verificar)**. Los campos piden una entidad con identificador mercantil, así que en la práctica supone una sociedad o una asociación (inferencia).
- **Requisitos y precio:**
  - Exige una suscripción de pago: "doesn't support free, trial, or sponsored Azure subscriptions" [A2].
  - El precio de entrada es "Starts at $9.99/month" [W1]. La página de precios no mostró las cifras al leerla; los 9,99 y 99,99 USD/mes de la investigación anterior siguen siendo la referencia.
  - Se factura desde la creación de la cuenta, sin prorrateo [A3].
- **Certificado:**
  - El CN es siempre el nombre legal validado [A2].
  - Los certificados son de vida corta, así que **el sello de tiempo es obligatorio**: "must be signed with timestamping enabled in order for the signatures to be valid for longer than 3 days" (`http://timestamp.acs.microsoft.com`) [A4].
  - Microsoft la llama "the preferred way to sign your app" para Smart App Control [W1].
- **Con cargo-packager:** `sign-command` con `signtool sign /fd SHA256 /tr http://timestamp.acs.microsoft.com /td SHA256 /dlib <Azure.CodeSigning.Dlib.dll> /dmdf <metadata.json> %1`, o la acción `azure/artifact-signing-action@v2` [A4]. La acción firma ficheros ya hechos, así que no sirve para el desinstalador; para eso hace falta `sign-command` (inferencia).

**Para Ramal:** solo si se crea una entidad. No es una vía para un particular.

### 3.2 SignPath Foundation

**Requisitos del programa.** Los términos de [signpath.org/terms](https://signpath.org/terms) [S1] están marcados como borrador. Dicen:

- **Licencia y código:**
  - Licencia OSI "without commercial dual-licensing for all components".
  - Ningún componente propietario.
- **Estado del proyecto:**
  - "actively maintained".
  - "already be released in the form that should be signed". Ramal cumple: hay releases sin firmar.
- **Reputación:** "For executable programs ... we require a certain verifiable reputation". No da cifras, y "We're under no obligation to accept your project".
- **Página del proyecto:**
  - Una sección **"Code signing policy"** en la página de inicio y en la de descargas, con la frase "Free code signing provided by SignPath.io, certificate by SignPath Foundation".
  - En esa sección, los roles (autores, revisores, aprobadores) con sus miembros.
  - También una **declaración de privacidad**. El ejemplo es "This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it". Esto choca con buscar actualizaciones al arrancar sin pedirlo (ver #154).
- **Seguridad y proceso:**
  - MFA para todo el equipo en SignPath y en GitHub.
  - "Every release needs manual approval for signing".
  - Los cambios de quien no es del equipo los revisa un miembro.
- **Editor:** el certificado "is issued to SignPath Foundation" y "SignPath Foundation is the publisher".
- **Retirada:** pueden pausar la suscripción o revocar el certificado "effective immediately or retroactively".

No se ha encontrado **(sin verificar)**:

- Si aceptan un mantenedor solo. El texto habla siempre de "team" y no da un mínimo.
- Cuánto tarda la revisión, o si hay lista de espera. El formulario de [signpath.org/apply](https://signpath.org/apply) se pinta con JavaScript y `/faq` da 404.
- Si hay cambios del programa en 2025–2026.

**Integración con GitHub Actions** [S2][S4]:

1. Subir el fichero sin firmar con `actions/upload-artifact` (v4 o posterior) y un `id`.
2. `signpath/github-action-submit-signing-request@v3`:
   - Entradas: `api-token`, `organization-id`, `project-slug`, `signing-policy-slug`, `artifact-configuration-slug`, `github-artifact-id: ${{ steps.<id>.outputs.artifact-id }}`, `wait-for-completion` (por defecto `true`, con un límite de 600 s) y `output-artifact-directory` para descargar lo firmado.
   - Por defecto el artefacto es un ZIP, así que la configuración del artefacto empieza en `<zip-file>`.
3. El conector comprueba el origen con datos de GitHub (repo, commit, rama, URL del job). Para OSS exige que "All jobs of the GitHub workflow leading up to the signing request were executed on GitHub-hosted agents".
   - La política puede limitar ramas o etiquetas, prohibir reejecuciones (`disallow_reruns`) y exigir reglas de rama.
   - Para OSS, la comprobación del sistema de build es "required" [S5]. El módulo de PowerShell (`Submit-SigningRequest -WaitForCompletion`) existe, pero su `-Origin` "should only be used from a Trusted Build System" [S6]. Lo práctico es el conector de GitHub (inferencia).
4. **Aprobación:** el aprobador recibe un correo, aprueba en la web de SignPath (o por API) y la acción, que espera, descarga el resultado.
   - Hay quórum k de n, y existe la opción "Allow self-approval" [S7].
   - El análisis antivirus no se puede desactivar en OSS.
   - Se pueden tener políticas `test-signing` sin aprobación y `release-signing` con ella [S5]. No está claro que la Foundation permita la primera **(sin verificar)**.

**Firma anidada y NSIS.** SignPath firma "de dentro afuera" en contenedores que sabe abrir: MSI, CAB, APPX/MSIX, ZIP, NuGet, JAR, directorios… [S3]. **NSIS no está en la lista.** El instalador se firma como un `<pe-file>` más, pero SignPath no puede llegar al `ramal.exe` ni al `uninstall.exe` que lleva dentro.

Tampoco encaja con el `sign-command` de cargo-packager. La firma tiene que pasar por un artefacto subido desde el workflow, y el desinstalador solo existe mientras corre makensis (`!uninstfinalize`). El esquema que sale (inferencia, **sin probar**):

1. Primera pasada de `cargo packager` con un `sign-command` que solo **copia** `%1` a una carpeta (recoge `ramal.exe` y `uninstall.exe`).
2. Primera petición a SignPath con un ZIP de los dos `pe-file`. **Primera aprobación.**
3. Segunda pasada de `cargo packager` con un `sign-command` que **sustituye** `%1` por la copia firmada si es `ramal.exe` o el desinstalador, y deja pasar el instalador.
   - Ojo: `before-packaging-command` vuelve a ejecutar `cargo build`. No se ha comprobado si Cargo reescribe `target/release/ramal.exe` estando al día **(sin verificar)**, así que el `sign-command` debe sustituirlo igualmente.
4. Segunda petición con el `*-setup.exe`. **Segunda aprobación.**

Otra opción es firmar solo el instalador, que es una sola petición. Pero entonces `ramal.exe` y `uninstall.exe` van sin firmar y Smart App Control los puede bloquear (ver 4).

**Sello de tiempo:** la documentación leída no lo menciona **(sin verificar)**.

**Para Ramal:** gratis y con un nombre que puede que ya tenga reputación (inferencia: la Foundation firma muchos proyectos con el mismo certificado [S8], pero Microsoft no publica datos). A cambio:

- El editor no es el autor.
- Hay dos aprobaciones por release y el workflow es más largo y frágil.
- La aceptación es incierta.
- La declaración de privacidad condiciona el diseño del auto-update.

### 3.3 Certum Open Source Code Signing en la nube (SimplySign)

- **Precio y validez:**
  - **49,00 €** (la tienda muestra el mismo importe "gross" y "net"; habrá que mirar el IVA al pagar).
  - Cantidad, sin elegir plazo [C1].
  - La tabla de Certum da al Open Source una validez de "1 year" y "Standard issue time 1-5 days" [C2]. La misma tabla dice "price from € 25.00" para la variante en la nube, lo que no cuadra con la tienda.
  - No se ha encontrado precio de renovación ni si hay que volver a validar la identidad al renovar **(sin verificar)**.
  - El año de validez cabe de sobra en los 460 días máximos de la votación CSC-31 del CA/B Forum [CAB].
- **Límite de uso:** 5.000 firmas al mes [C1]. Ramal usa 3 por release.
- **Requisitos** [C3]:
  - Solo particulares.
  - Identificación automática (recomendada), presencial, notarial o con fotos del documento.
  - Una factura a nombre del solicitante.
  - La "website address of the ongoing Open Source project", que "must be publicly available and indicate clearly the subscriber's relationship with the project".
  - Revocan el certificado si se usa para software distribuido comercialmente.
- **Nombre:** "Open Source Developer" va en el CN y la O es "Open Source Developer" [C3]. No se ha visto el formato exacto del CN (probablemente "Open Source Developer, Nombre Apellidos") ni si incluye localidad **(sin verificar)**.
- **Cómo se firma oficialmente:**
  - Con SimplySign Desktop (tarjeta virtual) y la app móvil, que genera los códigos [C4].
  - Certum menciona una "API" para empresas, sin documentación pública [C4].
  - Sus manuales de `signtool` en PDF no se pudieron leer **(sin verificar)**.
- **Desde un runner, con jsign 7.7** [J1]:
  - Tiene un almacén `CERTUMCLOUD`. `--storepass` es `"<email>|<semilla>"`, y la semilla es el `secret` del enlace `otpauth://` que da Certum al activar la app de autenticación.
  - La contraseña se puede leer de una variable con el prefijo `env:`.
  - Cada código TOTP vale una vez, y dos autenticaciones en la misma ventana de 30 s fallan. jsign guarda el token 30 minutos, así que las tres firmas de una release (en tres procesos) pueden chocar si no se reutiliza el token (inferencia; jsign dice que lo cachea en disco).
  - Firma `.exe`/`.dll`, corre en Windows con Java, admite `--tsaurl` (varias URL como respaldo) y `--tsmode` (por defecto Authenticode; `RFC3161` como opción).
  - Hay paquetes de Chocolatey y Scoop, y una URL de descarga fija del `.jar`.
  - El servidor de sellos de Certum sería `http://time.certum.pl` (visto como enlace dentro de un PDF de Certum) **(sin verificar)**.
- **Esbozo con cargo-packager (sin probar):**

  ```toml
  # Solo en el job de la etiqueta (añadido al Cargo.toml antes de empaquetar)
  [package.metadata.packager.windows]
  sign-command = "jsign --storetype CERTUMCLOUD --storepass env:CERTUM_STOREPASS --tsaurl http://time.certum.pl --tsmode RFC3161 %1"
  ```

  - `jsign` tiene que estar en el `PATH` (por Chocolatey o con un `.cmd` de envoltorio).
  - No se ha comprobado si hace falta `--alias` o `--keystore` (número de tarjeta) con un solo certificado **(sin verificar)**.
  - Con esto, una sola ejecución de `cargo packager` firma las tres piezas, sin pasos de aprobación.
- **Custodia:** quien tenga el correo y la semilla TOTP puede firmar como el mantenedor, así que es el secreto más delicado del repo. Tiene que vivir en un *environment* de GitHub protegido y limitado a etiquetas. Si se filtra, hay que pedir a Certum la revocación. Certum no ha dicho nada que permita ni prohíba esta automatización **(sin verificar)**.

**Para Ramal:** firma a nombre propio por 49 €/año, encaja en `sign-command` sin rediseñar el workflow y no depende de que nadie acepte el proyecto. Inconvenientes:

- La firma sin intervención descansa en una herramienta de terceros.
- Hay que renovar cada año. Cada certificado nuevo puede afectar a la reputación de SmartScreen: Microsoft advierte que "changing your signing certificate affects the publisher trust signal" [W1].

### 3.4 Microsoft Store

- **Cuenta:** gratis para particulares, sin tarjeta. Se verifica con un documento oficial y un selfi desde `storedeveloper.microsoft.com` [M1]. Una cuenta de particular no se puede pasar luego a empresa.
- **Vía MSIX:**
  - La Store vuelve a firmar el paquete, que "does not need to be signed with a CA-trusted certificate" [M6].
  - Las apps de la Store "are never subject to SmartScreen download warnings" [W1].
  - **Lo que hay que generar a mano** (cargo-packager no hace MSIX):
    - `AppxManifest.xml` con `Identity` (Name y Publisher copiados de Partner Center), `Properties` y logos, `TargetDeviceFamily Windows.Desktop`, `rescap:runFullTrust`, y `Application` con `uap10:RuntimeBehavior="packagedClassicApp"` y `TrustLevel="mediumIL"` [M2].
    - `MakeAppx pack /d <carpeta> /p ramal.msix` [M2].
    - Un `.msixupload` (el `.msix` en ZIP y renombrado) [M7].
  - `runFullTrust` es una capacidad restringida: hay que justificarla en el envío, y la aprobación previa tarda "5 business days or longer" [M3].
  - No se ha encontrado nada en las políticas sobre lanzar `git.exe` del sistema. Una app de confianza total puede crear procesos, pero la certificación es una revisión humana **(sin verificar)**.
  - Estimación (inferencia): unas 40–80 líneas de YAML y una plantilla de manifiesto, más los PNG de los logos, más la primera certificación. Los envíos siguientes, a mano en Partner Center o con la API de envíos.
- **Vía EXE/MSI** [M5]:
  - El instalador y "all of its Portable Executable (PE) files" tienen que venir firmados por una CA del Microsoft Trusted Root Program.
  - Tiene que instalarse en silencio. NSIS usa `/S`, pero ninguna fuente de Microsoft lo nombra.
  - Va alojado en una URL versionada propia que no puede cambiar.
  - La Store no lo actualiza.
  - **No ahorra el certificado**: solo sirve después de elegir una de las vías anteriores.
- **Convivencia con el NSIS:**
  - Microsoft da por hecho que pueden coexistir y sugiere evitarlo o migrar a los usuarios [M6].
  - La copia MSIX se instala en `WindowsApps` (solo lectura).
  - En las apps empaquetadas, los ficheros **nuevos** de `AppData` van a una ubicación privada por app, fusionada al leer. La copia de la Store vería el `%APPDATA%\Ramal\settings.toml` existente, pero las preferencias que cree ella no las vería la copia NSIS, y se borran al desinstalar [M4].
  - No está claro que esa virtualización se aplique a `packagedClassicApp` con `mediumIL` **(sin verificar)**; habría que probarlo con Process Monitor.
  - La copia de la Store la actualiza la Store, así que el auto-update de #154 tiene que desactivarse cuando Ramal corre empaquetado (inferencia).

**Para Ramal:** es el único canal sin avisos de SmartScreen y sin coste para un particular. Pero es un segundo formato que mantener, depende de una revisión humana y no ayuda al NSIS descargable. Encaja mejor como canal adicional cuando el NSIS ya esté firmado.

### 3.5 Sin firmar (situación actual)

- SmartScreen muestra "Windows protected your PC" y hay que pulsar "Run anyway" [W1]. La política de empresa puede impedirlo.
- Con Smart App Control en modo de aplicación, el instalador y `ramal.exe` se bloquean si no tienen reputación [W2].

## 4. SmartScreen y Smart App Control: qué gana el usuario

Lo que dicen las fuentes:

- **SmartScreen** mira la reputación del editor (el certificado) y la del hash. Un binario firmado y nuevo sigue saliendo como "unrecognized", pero "the verified publisher name is displayed".
- Sin firma, la reputación empieza de cero en cada versión, y solo se transfiere entre versiones firmadas con la misma identidad.
- No hay forma de pedir una revisión manual. "EV certificates no longer bypass SmartScreen" [W1].
- **Smart App Control:**
  - Bloquea "unknown, unsigned code".
  - Si el servicio no puede predecir, "will still allow an app to run if it is signed with a certificate issued by a certificate authority (CA) within the Trusted Root Program" [W2][W3].
  - Sus comprobaciones "apply to all executable files, not just those downloaded from the Internet" [W1].
  - Desde actualizaciones recientes se puede volver a activar sin reinstalar Windows [W4]. No se ha confirmado que venga activo por defecto en instalaciones nuevas; la FAQ dice "In most cases Smart App Control will automatically turn on" [W4].
- **Mark of the Web:** SmartScreen actúa sobre lo descargado. Lo que extrae el instalador no lleva la marca y no pasa por SmartScreen (inferencia; no se encontró una fuente de Microsoft que lo diga). Smart App Control sí revisa `ramal.exe` y `uninstall.exe` al ejecutarlos.

| Vía | SmartScreen al descargar el instalador | Smart App Control | Editor que se ve |
|---|---|---|---|
| Sin firmar | "Windows protegió su PC", "Ejecutar de todas formas" escondido | Bloquea si no hay reputación | Editor desconocido |
| Certum Open Source | "No reconocida" hasta acumular reputación; quizá vuelva a empezar al renovar el certificado | Permite las tres piezas si están firmadas | "Open Source Developer, <nombre>" |
| SignPath Foundation | Igual en principio. El certificado lo comparten muchos proyectos y puede que ya tenga reputación (inferencia) | Permite lo firmado. Si solo se firma el instalador, `ramal.exe` puede bloquearse | "SignPath Foundation" |
| Artifact Signing (con entidad) | "No reconocida" hasta acumular reputación | Permite; Microsoft la recomienda para SAC | Nombre legal de la entidad |
| Store (MSIX) | Sin aviso | Sin problema (firmado por Microsoft) | Nombre de la cuenta de Partner Center |

En resumen: **firmar elimina el bloqueo de Smart App Control y cambia "editor desconocido" por un nombre, pero no quita el aviso de SmartScreen de las primeras versiones**. Solo la Store lo quita desde el primer día.

## 5. Comparativa

| | Certum Open Source + jsign | SignPath Foundation | Store (MSIX) | Artifact Signing |
|---|---|---|---|---|
| Coste | 49 €/año | 0 | 0 | ≥ 9,99 USD/mes, más crear y mantener una entidad |
| ¿Disponible para un particular en España? | Sí | Sí, si aceptan el proyecto (incierto) | Sí | **No** |
| Alta | 1–5 días | Desconocido | Verificación inmediata; primera certificación más `runFullTrust` en ≥ 5 días hábiles | 1–30 días hábiles para la entidad |
| Editor | Nombre propio | SignPath Foundation | Cuenta de la Store | Entidad |
| Encaje en `instaladores.yml` | `sign-command` en una pasada | Dos pasadas y dos aprobaciones, o firmar solo el instalador | Job o paso nuevo con MakeAppx; el NSIS sigue igual | `sign-command` con `signtool /dlib` en una pasada |
| Intervención manual por release | Ninguna | Dos aprobaciones | Envío en Partner Center (o API) | Ninguna |
| Secretos | Correo y semilla TOTP | Token de API de SignPath | Credenciales de Partner Center (si se automatiza) | Credenciales de Azure (OIDC) |
| Restricciones sobre el producto | Uso no comercial | Política publicada, privacidad, MFA, OSI sin componentes propietarios | Políticas de la Store, AppData virtualizado, sin auto-update propio | — |

## 6. Recomendación

1. **Vía principal: Certum Open Source en la nube, firmando con jsign dentro de `cargo packager`**, solo en el job de las etiquetas `v*`, con los secretos en un *environment* protegido.
   - Firma `ramal.exe`, `uninstall.exe` y `*-setup.exe` con sello de tiempo RFC 3161.
   - El paso de instalar, arrancar y desinstalar comprueba con `Get-AuthenticodeSignature` las tres firmas: estado válido, editor esperado y sello de tiempo.
   - Antes de comprometerse hay que hacer una prueba real: comprar el certificado, firmar a mano con jsign y comprobar las tres firmas seguidas sin chocar con el TOTP.
2. **Alternativa gratuita: SignPath Foundation**, si el usuario prefiere no pagar y acepta que el editor sea "SignPath Foundation", dos aprobaciones por release y que la declaración de privacidad condicione el auto-update. Merece la pena pedir el alta en paralelo, porque no compromete a nada mientras se espera respuesta.
3. **Store con MSIX: más adelante**, como canal adicional una vez firmado el NSIS. Es la única forma de quitar el aviso de SmartScreen desde el primer día, pero añade un formato, una revisión humana y la excepción del auto-update.
4. **Artifact Signing: no**, salvo que se cree una entidad por otros motivos.
5. **En ningún caso firmar solo el instalador**: Smart App Control revisa también `ramal.exe` y `uninstall.exe`.

## 7. Pasos que solo puede hacer una persona

- Certum: comprar en la tienda, verificar la identidad, dar la URL del proyecto (el README o la web deben mostrar la relación con Ramal) y activar SimplySign. Guardar la semilla TOTP como secreto de GitHub y una copia sin conexión. Renovar cada año.
- SignPath: enviar el formulario de alta, publicar la "Code signing policy" y la declaración de privacidad, activar MFA en GitHub y SignPath, y aprobar cada petición.
- Store: darse de alta en `storedeveloper.microsoft.com`, reservar el nombre "Ramal", justificar `runFullTrust` y publicar la política de privacidad que exige la Store para apps Win32 [M5].
- Elegir qué nombre de editor ve el usuario (el campo `publisher = "fcohermoso"` del `Cargo.toml` no tiene nada que ver con el certificado).

## Fuentes

- [A1] Microsoft Learn, Artifact Signing quickstart (actualizada el 20/11/2026): https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart
- [A2] Microsoft Learn, Artifact Signing FAQ: https://learn.microsoft.com/en-us/azure/artifact-signing/faq
- [A3] Azure, precios de Artifact Signing: https://azure.microsoft.com/pricing/details/artifact-signing/
- [A4] `azure/artifact-signing-action`, README: https://github.com/Azure/artifact-signing-action
- [C1] Certum, tienda, Open Source Code Signing en SimplySign: https://shop.certum.eu/open-source-code-signing-on-simplysign.html y https://shop.certum.eu/code-signing.html
- [C2] Certum, certificados de firma de código: https://www.certum.eu/en/code-signing-certificates/
- [C3] Certum, documentos necesarios: https://support.certum.eu/en/code-signing-required-documents/
- [C4] Certum, SimplySign: https://www.certum.eu/en/simplysign/
- [CAB] CA/Browser Forum, votación CSC-31: https://cabforum.org/2025/11/17/ballot-csc-31-maximum-validity-reduction
- [J1] jsign (sección Certum, opciones `--storepass`, `--tsaurl` y `--tsmode`; versión 7.7): https://ebourg.github.io/jsign/ y https://github.com/ebourg/jsign/releases
- [M1] Microsoft Learn, abrir una cuenta de desarrollador (actualizada el 29/10/2026): https://learn.microsoft.com/en-us/windows/apps/publish/partner-center/open-a-developer-account; blog de Windows, registro gratuito: https://blogs.windows.com/windowsdeveloper/2025/09/10/free-developer-registration-for-individual-developers-on-microsoft-store/
- [M2] Microsoft Learn, empaquetado manual: https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-manual-conversion y https://learn.microsoft.com/en-us/windows/msix/package/create-app-package-with-makeappx-tool
- [M3] Microsoft Learn, declaraciones de capacidades: https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/app-capability-declarations
- [M4] Microsoft Learn, entre bastidores de una app de escritorio empaquetada (actualizada el 12/10/2026): https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-behind-the-scenes
- [M5] Microsoft Learn, requisitos de paquetes MSI/EXE (actualizada el 24/08/2026): https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msi/app-package-requirements; políticas de la Store 7.20: https://learn.microsoft.com/en-us/windows/apps/publish/store-policies
- [M6] Microsoft Learn, FAQ de la Store: https://learn.microsoft.com/en-us/windows/apps/publish/faq/get-started-with-the-microsoft-store
- [M7] Microsoft Learn, empaquetar apps: https://learn.microsoft.com/en-us/windows/msix/package/packaging-uwp-apps
- [P1] cargo-packager 0.11.8, `crates/packager/src/codesign/windows.rs` y `crates/packager/src/package/nsis/mod.rs`: https://github.com/crabnebula-dev/cargo-packager/tree/cargo-packager-v0.11.8/crates/packager/src
- [P2] cargo-packager 0.11.8, `crates/packager/src/package/nsis/installer.nsi` (`!uninstfinalize`, `WriteUninstaller`)
- [P3] cargo-packager 0.11.8, `crates/packager/src/config/mod.rs` (`WindowsConfig`)
- [P4] cargo-packager 0.11.8, `crates/packager/src/cli/mod.rs` (`--config`)
- [R1] GitHub runner images, Windows Server 2025: https://github.com/actions/runner-images/blob/main/images/windows/Windows2025-Readme.md
- [S1] SignPath Foundation, términos: https://signpath.org/terms
- [S2] SignPath, GitHub como sistema de build de confianza: https://docs.signpath.io/trusted-build-systems/github
- [S3] SignPath, configuración del artefacto: https://docs.signpath.io/artifact-configuration/reference y https://docs.signpath.io/artifact-configuration/syntax
- [S4] SignPath, `github-action-submit-signing-request`: https://github.com/SignPath/github-action-submit-signing-request
- [S5] SignPath, proyectos y políticas de firma: https://docs.signpath.io/projects
- [S6] SignPath, `Submit-SigningRequest`: https://docs.signpath.io/powershell/Submit-SigningRequest
- [S7] SignPath, firmar código (aprobaciones): https://docs.signpath.io/signing-code
- [S8] SignPath Foundation, proyectos: https://signpath.org/projects
- [W1] Microsoft Learn, SmartScreen reputation for Windows app developers (actualizada el 17/08/2026): https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation
- [W2] Microsoft Learn, Smart App Control overview (actualizada el 06/10/2026): https://learn.microsoft.com/en-us/windows/apps/develop/smart-app-control/overview
- [W3] Microsoft Learn, firma de código para Smart App Control (actualizada el 28/09/2026): https://learn.microsoft.com/en-us/windows/apps/develop/smart-app-control/code-signing-for-smart-app-control
- [W4] Soporte de Microsoft, qué es Smart App Control: https://support.microsoft.com/en-us/topic/what-is-smart-app-control-285ea03d-fa88-4d56-882e-6698afdb7003

## Preguntas abiertas para el mapa

- **Vía y editor:** ¿Certum a nombre propio ("Open Source Developer, <nombre>"), SignPath Foundation (gratis, editor ajeno, dos aprobaciones), o las dos (pedir SignPath y decidir según la respuesta)?
- **¿Se acepta un secreto que permite firmar sin intervención** (la semilla TOTP de Certum en GitHub, en un *environment* limitado a etiquetas)? ¿O se prefiere una aprobación manual por release aunque cueste más?
- **Microsoft Store:** ¿sí, no o más adelante? Si es sí, ¿cómo se reparten las preferencias entre la copia de la Store y la del NSIS, y cómo se apaga el auto-update en la copia de la Store?
- **Privacidad y auto-update:** si se elige SignPath, su declaración de privacidad obliga a que buscar actualizaciones sea a petición o tenga un consentimiento explícito. ¿Se fija eso ya como restricción para #154?
- **Qué ejecuciones firman:** ¿solo las etiquetas `v*` (propuesta) o también las ejecuciones manuales? ¿Qué comprueba el workflow cuando no firma?
- **Prueba previa:** ¿se compra el certificado (o se pide el alta en SignPath) antes de escribir el PRD, para validar el flujo real (TOTP en tres firmas seguidas, `--alias`, sello de tiempo), o se deja como primer corte con un paso manual?
- **Renovación:** con Certum, ¿quién y cómo se renueva cada año? ¿Se acepta que la reputación de SmartScreen pueda empezar de cero con cada certificado nuevo?
