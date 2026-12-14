# Empaquetado y firma de apps Rust en Windows y macOS

> Investigación para el ticket #6 del mapa #1 (Ramal). Fuentes consultadas en diciembre de 2026.
> Las fuentes primarias (Apple, Microsoft, CA/Browser Forum y la documentación de cada herramienta) van enlazadas en cada afirmación. Donde solo hay una fuente secundaria o no se ha podido confirmar algo, se indica.

## Resumen

- **macOS es sencillo y barato pero obligatorio de pagar:** firmar con *Developer ID Application* y notarizar exige el Apple Developer Program (99 USD/año). Sin eso, desde macOS Sequoia el usuario ya no puede abrir la app con Ctrl+clic y tiene que ir a Ajustes > Privacidad y seguridad. No hay alternativa gratuita para MIT/OSS (la exención de cuota no cubre a particulares).
- **Windows es más caro o más lento, según quién firme:**
  - **Azure Artifact Signing** (antes *Trusted Signing*) cuesta 9,99 USD/mes y es lo que recomienda Microsoft, pero **un particular solo puede usarlo si reside en EE. UU. o Canadá**. Una organización de la UE sí puede.
  - **SignPath Foundation** firma gratis proyectos OSS, pero el editor que ve el usuario es "SignPath Foundation" y hay requisitos de proceso (build en CI, aprobación manual, MFA).
  - **Un certificado OV clásico** de una CA cuesta entre ~70 € (Certum Open Source, para particulares) y ~130 USD/año (SSL.com), más el coste de la nube o el token de firma. Desde marzo de 2026 los certificados duran como máximo 460 días.
  - **Microsoft Store**: el registro de particulares es gratis y, si se publica como MSIX, Microsoft firma el paquete y no hay avisos de SmartScreen.
- **EV ya no sirve para evitar SmartScreen.** Microsoft lo dice explícitamente: OV y EV acumulan reputación igual, así que los primeros usuarios verán "aplicación no reconocida" sea cual sea el certificado.
- **Herramientas:** si el stack es **Tauri**, su bundler lo cubre todo (MSI/NSIS, .app/.dmg, universal, firma, notarización, updater) y `tauri-action` lo automatiza en GitHub Actions. Con **egui, Iced, Slint o gpui**, la opción más completa es **cargo-packager** (de CrabNebula, mismo origen que el bundler de Tauri e independiente del framework). **cargo-dist** está pensado para CLIs, y **cargo-bundle** está en alfa y no notariza.

## 1. macOS

### 1.1 Requisitos de Apple

| Requisito | Detalle | Fuente |
|---|---|---|
| Certificado | **Developer ID Application** (y *Developer ID Installer* si se distribuye un `.pkg`). Solo el *Account Holder* de la cuenta puede crearlo. | [Tauri: macOS signing](https://v2.tauri.app/distribute/sign/macos/), [Apple: Notarizing macOS software](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution) |
| Cuenta | Apple Developer Program, **99 USD/año**. La cuenta gratuita (*Personal Team*) no permite notarizar. Hay exención de cuota para organizaciones sin ánimo de lucro, centros educativos y organismos públicos; **los particulares y las empresas unipersonales quedan excluidos**. | [Apple: Fee waivers](https://developer.apple.com/help/account/membership/fee-waivers), [Apple: Compare memberships](https://developer.apple.com/support/compare-memberships/) |
| Notarización | Obligatoria para todo software distribuido con Developer ID desde macOS 10.15. Requisitos: firmar todos los ejecutables, *Hardened Runtime*, sello de tiempo seguro, no usar la entitlement `get-task-allow` y enlazar con el SDK 10.9 o posterior. Se pueden enviar apps, imágenes de disco (UDIF) y paquetes de instalación planos. | [Apple: Notarizing macOS software](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution) |
| Herramienta | `xcrun notarytool`. `altool` dejó de aceptarse el 1 de noviembre de 2023. Después se "grapa" el ticket con `xcrun stapler staple` para que Gatekeeper pueda verificarlo sin conexión. | Ídem |
| Gatekeeper | Desde macOS Sequoia (anunciado el 6 de agosto de 2024) ya no se puede saltar Gatekeeper con Ctrl+clic: el usuario tiene que ir a Ajustes del Sistema > Privacidad y seguridad. Una app sin notarizar tiene, por tanto, una fricción alta. | [Apple Developer News](https://developer.apple.com/news/?id=saqachfa) |
| Firma ad hoc | `signingIdentity: "-"` firma sin identidad de Apple. Es obligatoria en Apple Silicon para que el binario arranque, pero no evita el aviso de Gatekeeper. Solo sirve para builds de desarrollo o nightly. | [Tauri: macOS signing](https://v2.tauri.app/distribute/sign/macos/) |

Para autenticarse ante el servicio de notarización desde CI hay dos opciones: una **API key de App Store Connect** (recomendada en CI porque no depende de la contraseña de un Apple ID) o **Apple ID + contraseña específica de app + Team ID** ([Tauri: macOS signing](https://v2.tauri.app/distribute/sign/macos/)).

### 1.2 Binarios universales (arm64 + x86_64)

- Apple recomienda los binarios universales y documenta que se construyen compilando cada arquitectura por separado y uniéndolas con `lipo`. Se pueden generar desde un Mac con Apple Silicon ([Apple: Building a universal macOS binary](https://developer.apple.com/documentation/apple-silicon/building-a-universal-macos-binary)).
- En Rust basta con `rustup target add aarch64-apple-darwin x86_64-apple-darwin`, compilar ambos targets y hacer `lipo -create`. La CLI de Tauri lo hace sola con `tauri build --target universal-apple-darwin`, siempre que estén instalados los dos targets ([Tauri CLI reference](https://v2.tauri.app/reference/cli/)).
- **Contexto de plataforma:** Apple anunció en la WWDC25 que macOS 26 Tahoe es la última versión para Mac con Intel. Según la prensa (no se ha encontrado una página primaria de Apple), Rosetta 2 completo se mantiene hasta macOS 27 ([MacRumors](https://macrumors.com/2026/06/10/macos-golden-gate-last-to-support-intel-apps/), [TechRepublic](https://www.techrepublic.com/article/news-apple-macos-27-drops-intel-mac-support-rosetta/)). Para Ramal, el binario universal sigue teniendo sentido a corto plazo porque es barato (compilación cruzada desde arm64) y cubre los Intel que aún usan Tahoe. Dejar de generar el slice x86_64 es una decisión que se puede revisar más adelante.
- **GitHub Actions:** la imagen `macos-13` (Intel) se retiró el 4 de diciembre de 2025 ([GitHub changelog](https://github.blog/changelog/2025-09-19-github-actions-macos-13-runner-image-is-closing-down/)). Según fuentes secundarias, `macos-15-intel` es el último runner x86_64, con soporte hasta agosto de 2027. **Conclusión: compilar de forma cruzada x86_64 desde un runner arm64** (`macos-latest`) y no depender de runners Intel.

### 1.3 Formatos

`.app` dentro de un `.dmg` es lo habitual para apps GUI distribuidas fuera de la Mac App Store. La notarización acepta el `.dmg` directamente, y el ticket se puede grapar tanto al `.dmg` como al `.app`. La Mac App Store queda fuera de alcance: exige sandbox, lo que choca con invocar el `git` del sistema sobre repos arbitrarios.

## 2. Windows

### 2.1 Authenticode y SmartScreen: lo que ha cambiado

Según Microsoft ([SmartScreen reputation for Windows app developers](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation), actualizada en agosto de 2026):

- SmartScreen evalúa la **reputación del editor** (el certificado) y la **del hash** del fichero. Un binario firmado pero nuevo **seguirá mostrando aviso** ("aplicación no reconocida", aunque con el nombre del editor verificado) hasta que acumule reputación. No hay un umbral publicado: "puede llevar varias semanas y cientos de instalaciones limpias".
- **"EV certificates no longer bypass SmartScreen"**: Microsoft dice textualmente que pagar un EV solo para evitar SmartScreen "ya no está justificado". Tauri dice lo mismo desde 2024 ([Tauri: Windows signing](https://v2.tauri.app/distribute/sign/windows/)).
- La reputación del certificado se hereda entre versiones si siempre se firma con la misma identidad. Sin firma, cada versión empieza de cero.
- **Smart App Control** (Windows 11) puede bloquear ejecutables sin firmar aunque no se hayan descargado de Internet.
- Para el consumidor final no hay mecanismo de envío manual para ganar reputación.
- **Microsoft Store**: las apps distribuidas desde la Store nunca muestran aviso de SmartScreen.

### 2.2 Validez de los certificados

La votación **CSC-31** del CA/Browser Forum limita los certificados de firma de código emitidos desde el **1 de marzo de 2026** a **460 días como máximo** ([CA/B Forum, Ballot CSC-31](https://cabforum.org/2025/11/17/ballot-csc-31-maximum-validity-reduction), [Code Signing BRs](https://cabforum.org/working-groups/code-signing/requirements/)). Además, desde junio de 2023 la clave privada debe estar en un HSM o token hardware, así que ya no vale un `.pfx` en disco para certificados nuevos ([Tauri: Windows signing](https://v2.tauri.app/distribute/sign/windows/), que limita su guía de `.pfx` a certificados OV anteriores al 1 de junio de 2023). En la práctica eso supone firma en la nube (eSigner, SimplySign, Azure Key Vault…) o un token USB, que no se puede usar en un runner de GitHub.

### 2.3 Opciones de certificado y costes

| Opción | Coste | Quién puede usarla | Nombre de editor que ve el usuario | CI (GitHub Actions) | Notas |
|---|---|---|---|---|---|
| **Azure Artifact Signing** (antes Trusted Signing) | **Basic: 9,99 USD/mes** (5.000 firmas). Premium: 99,99 USD/mes (100.000 firmas). Firmas extra a 0,005 USD. Se factura el mes completo desde que se crea la cuenta. | **Organizaciones** de EE. UU., Canadá, UE, Reino Unido, Australia, Nueva Zelanda, Japón, Corea del Sur, Singapur, Suiza, Noruega e Israel. **Particulares: solo EE. UU. y Canadá.** Verificación de identidad de 1 a 30 días hábiles. | El nombre propio o el de la organización, validados por Microsoft | Sí: acción oficial y `artifact-signing-cli` para Tauri | Microsoft la recomienda para distribuir fuera de la Store. Microsoft gestiona el certificado en un HSM y lo renueva solo. [Quickstart](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart), [Pricing](https://azure.microsoft.com/pricing/details/artifact-signing/), [SmartScreen doc](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation) |
| **SignPath Foundation** (OSS) | **Gratis** | Proyectos con licencia aprobada por la OSI, sin componentes propietarios ni doble licencia comercial | **"SignPath Foundation"**, no el autor | Sí: el binario debe salir de un build automatizado y verificable del repo. La configuración de CI cuenta como código fuente. | Exige política de firma publicada, roles de autor/revisor/aprobador, MFA para todo el equipo y aprobación manual de cada release. No se ha confirmado que el plan gratuito cubra macOS (la demo de macOS es de SignPath.io, el producto de pago). [signpath.org](https://signpath.org/), [Términos](https://signpath.org/terms) |
| **Certum Open Source Code Signing** | ~69 € el certificado en la tienda oficial (el kit con lector y tarjeta cuesta 359 €). No se ha podido confirmar el precio de la variante en la nube (SimplySign). | Particulares que desarrollan OSS. El certificado lleva el prefijo "Open Source Developer" y el nombre de la persona. | "Open Source Developer, <nombre>" | Posible con SimplySign, pero es más incómodo (autenticación por OTP en el móvil) | Es la opción OV más barata para un particular en la UE. [Tienda Certum](https://shop.certum.eu/open-source-code-signing-on-simplysign.html) |
| **SSL.com OV** | 129 USD/año (baja a ~97 USD/año en planes plurianuales). La firma en la nube con eSigner es una suscripción aparte; el YubiKey cuesta 379 USD. | Particulares y organizaciones | Nombre validado | Sí, con eSigner (cargo-dist lo integra) | [SSL.com: precios](https://www.ssl.com/certificates/code-signing/buy/) |
| **EV (cualquier CA)** | Varios cientos de USD al año | Solo organizaciones | Nombre de la organización | Solo con firma en la nube | **No compensa** desde que dejó de saltarse SmartScreen (ver 2.1) |
| **Microsoft Store** | **Registro gratis para particulares** (desde septiembre de 2025) | Cualquiera | Microsoft vuelve a firmar los paquetes MSIX | Sí (API de envíos) | Si se sube como MSI/EXE, el instalador **debe venir ya firmado** con un certificado de una CA del programa raíz de Microsoft y alojarse en infraestructura propia; la Store no lo actualiza. Si se sube como **MSIX**, lo firma Microsoft y no hay SmartScreen. [Blog de Windows](https://blogs.windows.com/windowsdeveloper/2025/09/10/free-developer-registration-for-individual-developers-on-microsoft-store/), [Learn: MSI/EXE submission](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msi/create-app-submission) |
| Sin firmar o autofirmado | 0 | — | "Editor desconocido" | — | Aviso "Windows protegió su PC" con el botón *Ejecutar de todas formas* oculto. Smart App Control lo bloquea. Las políticas de empresa pueden impedir que se ejecute. |

**Lectura para Ramal** (un mantenedor particular, aparentemente en España): Artifact Signing **no está disponible para un particular en la UE**. Las vías realistas son:

- (a) **SignPath Foundation**: gratis, a cambio de figurar como "SignPath Foundation" y de un proceso con aprobaciones.
- (b) **Certum Open Source**: unos 70 €/año, a nombre propio, con CI más incómodo.
- (c) **Microsoft Store con MSIX**: gratis y sin SmartScreen, pero obliga a generar MSIX, que ninguna de las herramientas Rust revisadas produce de forma nativa.
- (d) **Crear una entidad jurídica** (asociación o sociedad) para usar Artifact Signing.

Las opciones (a), (b) y (c) se pueden combinar: Store para la mayoría de usuarios y un instalador descargable firmado para el resto.

### 2.4 Formatos de instalador

- **MSI (WiX)**: lo prefieren las empresas para despliegue con GPO o Intune y admite instalación silenciosa. Tauri y cargo-packager lo generan con WiX.
- **EXE con NSIS**: más ligero y permite instalar por usuario sin permisos de administrador. Tauri y cargo-packager lo generan. Es la opción que el updater de Tauri prefiere (`updaterJsonPreferNsis`).
- **MSIX**: es el formato que recomienda Microsoft para la Store, y la Store lo firma y lo actualiza. Ninguna herramienta Rust revisada lo produce; habría que usar `MakeAppx` y `signtool` del Windows SDK (no se ha verificado en este ticket).
- **Específico de Tauri:** también hay que decidir cómo se instala **WebView2** (bootstrapper descargado, instalador incluido o runtime fijo). Los stacks nativos (egui, Iced, Slint, gpui) no necesitan esta decisión.

## 3. Comparativa de herramientas de empaquetado

| | **Bundler de Tauri** (`tauri build`) | **cargo-packager** (CrabNebula) | **cargo-dist / dist** (axo) | **cargo-bundle** |
|---|---|---|---|---|
| Para qué stack | Solo apps Tauri | **Agnóstico**: tiene ejemplos con egui, Slint, wry y Tauri, y no hay ejemplo con Iced en la lista | Agnóstico, pero orientado a CLIs y binarios | Agnóstico |
| Windows | MSI (WiX) y NSIS | MSI (WiX) y NSIS | MSI, más instaladores shell y PowerShell | MSI (experimental) |
| macOS | .app, .dmg y universal (`universal-apple-darwin`) | .app y .dmg | Tarballs y `.pkg`; no genera `.app` ni `.dmg` para GUI (según lo revisado) | .app y .dmg |
| Firma Windows | `certificateThumbprint` o `signCommand` libre (Artifact Signing con `artifact-signing-cli`, Azure Key Vault con relic…) | `certificate_thumbprint` y `sign_command` con `%1` (permite osslsigncode para firmar en cruzado) | **Solo SSL.com eSigner**, a propósito ([docs](https://axodotdev.github.io/cargo-dist/book/supplychain-security/signing/windows.html)) | Feature `windows-signing`, con licencia **GPL-3.0** |
| Firma y notarización macOS | Sí, las dos (variables `APPLE_*`, API key o Apple ID) | Sí: `signing_identity`, certificado `.p12` y `notarization_credentials` | `codesign`; no se ha podido verificar la notarización | Firma con `apple-codesign`; **no notariza** |
| Auto-update | Plugin `tauri-plugin-updater` | Crate `cargo-packager-updater` | Instalador y actualizador propio, orientado a CLI | No |
| CI | `tauri-action` (compila, sube a la release y genera `latest.json`) | Sin acción oficial; se invoca desde un workflow propio | Genera su propio workflow de release | Sin acción oficial |
| Madurez | Alta: es la ruta oficial de Tauri v2 | Media: v0.11.8 (noviembre de 2025), ~500 estrellas | Alta para CLIs | **Alfa**: "Very early alpha" según su README |

Fuentes: [Tauri distribute](https://v2.tauri.app/distribute/), [Tauri Windows signing](https://v2.tauri.app/distribute/sign/windows/), [Tauri macOS signing](https://v2.tauri.app/distribute/sign/macos/), [cargo-packager en docs.rs](https://docs.rs/crate/cargo-packager/latest), [MacOsConfig](https://docs.rs/cargo-packager/latest/cargo_packager/config/struct.MacOsConfig.html), [WindowsConfig](https://docs.rs/cargo-packager/latest/cargo_packager/config/struct.WindowsConfig.html), [repo de cargo-packager](https://github.com/crabnebula-dev/cargo-packager), [cargo-dist: firma en Windows](https://axodotdev.github.io/cargo-dist/book/supplychain-security/signing/windows.html), [cargo-bundle](https://github.com/burtonageo/cargo-bundle), [tauri-action](https://github.com/tauri-apps/tauri-action).

**Recomendación:**

- **Si el stack es Tauri:** bundler de Tauri con `tauri-action`.
- **Con cualquier otro stack:** cargo-packager, que da casi la misma configuración (no en vano tiene el mismo origen).
- **Descartados:** cargo-dist (no genera `.app`/`.dmg`, y en Windows solo firma con SSL.com) y cargo-bundle (alfa, sin notarización y con firma GPL).

## 4. Automatización en GitHub Actions

Esquema que vale para cualquier stack, con un workflow disparado al publicar un tag `v*`:

1. **Job macOS** (`macos-latest`, arm64):
   - `rustup target add aarch64-apple-darwin x86_64-apple-darwin`
   - Compilar el binario universal (Tauri: `--target universal-apple-darwin`; con cargo-packager: compilar los dos targets y hacer `lipo` antes de empaquetar).
   - Importar el `.p12` en un keychain temporal. Va en secretos: `APPLE_CERTIFICATE` en base64, `APPLE_CERTIFICATE_PASSWORD` y `KEYCHAIN_PASSWORD`.
   - Firmar con Hardened Runtime, notarizar con la API key (`APPLE_API_ISSUER`, `APPLE_API_KEY` y el `.p8`) y grapar el ticket.
2. **Job Windows** (`windows-latest`):
   - Compilar y empaquetar MSI y/o NSIS.
   - Firmar con el método elegido:
     - **Artifact Signing**: acción oficial de Azure o `artifact-signing-cli` como `signCommand`, autenticando con OIDC federado o con `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET` y `AZURE_TENANT_ID`.
     - **SignPath**: subir el artefacto sin firmar, la acción de SignPath crea la petición de firma, alguien la aprueba a mano y se descarga el artefacto firmado.
     - **eSigner o SimplySign**: con su CLI.
   - Firmar **tanto el `.exe` de la app como el instalador**.
3. **Job de release**: subir los artefactos (y el manifiesto del updater, cuando llegue esa fase) a una GitHub Release en borrador y publicarla a mano.

Con Tauri, `tauri-action` resuelve los pasos 1 y 3 y buena parte del 2 ([tauri-action](https://github.com/tauri-apps/tauri-action), [Tauri macOS signing: ejemplo de CI](https://v2.tauri.app/distribute/sign/macos/), [Tauri Windows signing: ejemplo de CI](https://v2.tauri.app/distribute/sign/windows/)). Con otro stack hay que escribir esos pasos a mano con cargo-packager. Son unas 100–150 líneas de YAML, de complejidad baja o media.

Los runners de macOS en GitHub son gratis para repos públicos. Ramal es hoy un repo privado, así que mientras lo siga siendo los minutos de macOS consumen cuota con un multiplicador (no se ha verificado la cifra en este ticket).

## 5. Auto-update (fase posterior, solo un apunte)

| Opción | Stack | Cómo funciona | Notas |
|---|---|---|---|
| **tauri-plugin-updater** | Solo Tauri | Firma obligatoria con un par de claves propio (`tauri signer generate`); **si se pierde la clave privada, los usuarios instalados dejan de recibir actualizaciones**. Admite un JSON estático (por ejemplo `latest.json` en GitHub Releases, que genera `tauri-action`) o un servidor dinámico. En macOS usa `.app.tar.gz` y en Windows NSIS o MSI. | [Tauri updater](https://v2.tauri.app/plugin/updater/) |
| **cargo-packager-updater** | Agnóstico | Es la contrapartida del anterior para cargo-packager | [docs.rs](https://docs.rs/crate/cargo-packager/latest) |
| **Velopack** | Agnóstico (está escrito en Rust y tiene SDK para Rust) | Windows, macOS y Linux, con **actualizaciones delta**, se puede alojar en GitHub Releases y tiene licencia MIT. Trae su propio instalador, que sustituiría al MSI/NSIS. | [Velopack docs](https://docs.velopack.io/), [repo](https://github.com/velopack/velopack) |
| Sparkle / WinSparkle | Nativo por plataforma | Clásicos, pero son dos sistemas distintos para mantener | No revisado en detalle |
| Microsoft Store (MSIX) | — | La Store actualiza la app sola en Windows | Solo para la parte de usuarios que instale desde la Store |

Tauri y Velopack firman las actualizaciones con una clave propia, aparte de la firma de código. Esa clave también es un secreto que hay que custodiar.

## 6. Qué depende del stack de UI

| Aspecto | Tauri | egui / Iced / Slint / gpui |
|---|---|---|
| Herramienta de empaquetado | Bundler integrado más `tauri-action` | cargo-packager con un workflow propio |
| Binario universal macOS | Un flag | Hay que hacer `lipo` a mano antes de empaquetar |
| Updater | Plugin oficial | cargo-packager-updater o Velopack |
| Dependencia en Windows | **WebView2** (hay que decidir el modo de instalación; el runtime fijo añade más de 100 MB) | Ninguna, aparte de GPU/DirectX según el renderer |
| Entitlements en macOS | WebKit (WKWebView) funciona con Hardened Runtime sin entitlements especiales en el caso típico (no verificado en este ticket) | Depende del renderer: **gpui** usa Metal y **egui/wgpu** también; normalmente no requieren entitlements |
| Tamaño del instalador | Pequeño (usa el WebView del sistema) | Pequeño o medio (lleva el renderer dentro del binario) |

La firma en sí (certificados, notarización, SmartScreen) **no depende del stack**: es la misma para cualquier binario.

## 7. Lo que tiene que hacer una persona (no se puede automatizar)

1. **Darse de alta en el Apple Developer Program** (99 USD/año) como particular u organización, decidir con qué nombre aparecerá Ramal y **crear el certificado Developer ID Application** (solo puede hacerlo el Account Holder), además de una API key de App Store Connect para CI. Se necesita un Mac o, como mínimo, generar el CSR en uno.
2. **Elegir y contratar la vía de firma en Windows** (ver 2.3): solicitar el alta en SignPath Foundation, comprar Certum Open Source o crear una entidad jurídica para Artifact Signing. Cualquiera de ellas lleva días o semanas de validación de identidad o de revisión del proyecto.
3. Si se opta por la Store: **registrarse en Partner Center** (gratis para particulares) y reservar el nombre "Ramal".
4. Cargar los secretos en GitHub (certificados, claves de API y, más adelante, la clave del updater) y custodiar copias offline.
5. SignPath exige que **el repo sea público** y tenga una política de firma publicada. Ramal es privado hoy.

## Preguntas abiertas para el mapa

- **Identidad del editor:** ¿Ramal se publica a nombre personal, a nombre de "SignPath Foundation" o a nombre de una entidad creada para ello? De esto dependen tanto la opción de Windows como el nombre que aparece en el Developer ID de Apple.
- **Microsoft Store y MSIX:** ¿se quiere distribuir por la Store? Es la única vía gratuita y sin SmartScreen para un particular en la UE, pero exige generar MSIX, cosa que ninguna herramienta Rust revisada hace de forma nativa. Habría que investigarlo.
- **Formato de instalador en Windows:** MSI, NSIS o los dos. Influye en si se puede instalar por usuario sin permisos de administrador y en qué admite el updater.
- **Mínimos soportados:** versión mínima de macOS (y si se mantiene el slice x86_64 más allá de macOS 27) y de Windows (10 y/o 11, y si se incluye ARM64).
- **Visibilidad del repo:** ¿cuándo pasa a ser público? Es requisito de SignPath Foundation y hace gratis los runners de macOS.
- **Auto-update:** el mecanismo depende del stack (plugin de Tauri frente a cargo-packager-updater o Velopack). Hay que dejarlo ligado al ADR del stack.
