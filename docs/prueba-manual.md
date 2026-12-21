# Lista de prueba manual

Se pasa en Windows y en macOS (Apple Silicon) en cada actualización de GPUI Kit, antes de cerrar cada fase y, en la parte que le toque, en cada corte que cambie la UI o el rendimiento. Usa CPython (unos 175k commits) con commit-graph y un repo pequeño con merges, tags y cambios sin confirmar.

- [ ] **Abrir:** CPython abre y pinta la primera pantalla en menos de 1 s (`ramal-bench` en local).
- [ ] **Scroll:** arrastrar y rueda rápida de arriba abajo sin tirones; la carga automática no mueve filas ya vistas.
- [ ] **Grafo:** colores, curvas, flechas de líneas cortadas, padres no cargados y nitidez del texto en pantalla normal y HiDPI/Retina.
- [ ] **Detalle:** abrir y cerrar (clic, ✕, Esc), redimensionar con el asa (ratón y ↑ ↓), árbol de ficheros, cambios sin confirmar.
- [ ] **Vista de diff:** lado a lado y unificado, palabras/caracteres/líneas, resaltado, fichero grande plegado, binarios y renombrados, "Open in <tool>" con y sin difftool, volver con Esc.
- [ ] **Menús y diálogos:** clic derecho en rama local, remota y tag; doble clic en etiqueta (local directo, remota con diálogo); Rename con nombre no válido, Enter y Esc; Delete sin forzar muestra el error de git con la orden, y "Force Delete" empieza siempre desmarcada (PRD 01, historia 47); Merge con `--no-ff` marcado; Push Tag con un remoto y con varios (casillas, `origin` marcado; sin remotos, desactivado); Copy Name; indicador mientras corre una acción.
- [ ] **Menú de commit:** clic derecho en una fila (y en una etiqueta de esa fila, que abre el de la etiqueta); Add Tag anotado con mensaje y ligero; Create Branch; Checkout deja HEAD desenganchado; Cherry Pick y Revert piden el padre solo en merges; Merge con `--no-ff` marcado; Reset en Soft, Mixed (por defecto) y Hard; Copy Commit Hash y Copy Commit Subject.
- [ ] **Filtros:** elegir una rama (escribiendo parte del nombre) y volver a "Show All"; borrar desde la terminal la rama elegida vuelve a todas; "Show Remote Branches" marcada la primera vez y recordada por repo al reabrir Ramal; ocultar y mostrar Fecha, Autor y Commit con clic derecho en la cabecera, y mover los separadores que quedan.
- [ ] **Preferencias:** Ctrl/Cmd+, abre una sola ventana y Esc la cierra; cada cambio se ve al momento en todas las pestañas (fechas, colores y estilo del grafo, columnas, cambios sin confirmar); un número o un color no válido avisa y no se guarda; "Show only the current branch" al abrir otro repo; cerrar la ventana principal cierra también la de Preferencias; un error en `settings.toml` avisa al arrancar y guardar conserva los comentarios.
- [ ] **Menús:** File, View, Repository y Help (barra del sistema en macOS, en la ventana en Windows), con sus atajos a la vista; About y Ramal on GitHub.
- [ ] **Tema:** claro, oscuro y seguir al sistema al cambiarlo en caliente.
- [ ] **Pestañas y sesión:** "Open folder…" (Ctrl/Cmd+O), arrastrar una carpeta a la ventana y al icono, una carpeta con varios repos (abrir uno y todos), recientes (fijar y quitar), abrir tres repos, cerrar y reabrir Ramal (pestañas, ventana, anchos de columna, altura del detalle y modo del diff), `ramal ruta` con Ramal abierto.
- [ ] **Refresco:** un commit desde la terminal aparece solo y sin mover el scroll; editar un fichero solo cambia la fila de cambios sin confirmar; con el detalle abierto, un commit nuevo lo deja abierto y un reset que borra su commit lo cierra; pestaña en segundo plano marcada y refrescada al activarla; botón Refresh y Ctrl/Cmd+R; cambios hechos con la ventana sin foco se ven al volver.
- [ ] **Idioma:** con el sistema en español, español completo, sin claves sueltas ni textos cortados (menús, diálogos, Preferencias, avisos, búsqueda de ramas); fechas con meses en español, relativas incluidas; elegir otro idioma en Preferencias pide reiniciar y se aplica al reabrir Ramal; los errores de git, en inglés.
- [ ] **Instalador:** en Windows, instalar sin permisos de administrador, abrir desde el menú Inicio (sin ventana de consola y con su icono), actualizar con Ramal abierto, y desinstalar con y sin borrar las preferencias; en macOS, arrastrar desde el `.dmg`, abrir, soltar una carpeta en el icono del Dock y `/Applications/Ramal.app/Contents/MacOS/ramal ruta` desde la terminal.

## Fase 1 (v0.2), solo Windows

- [ ] **Vía de red:** fetch de un repo grande con progreso (fase traducida, porcentaje, barra); Cancelar a mitad sin procesos `git`/`ssh` vivos en el Administrador de tareas; push cancelado deja el aviso ámbar; cerrar la pestaña con un push en marcha pide confirmación; Push Tag con progreso y Cancelar.
- [ ] **Fetch:**
  - [ ] El botón Fetch de la barra de la pestaña trae todos los remotos sin diálogo (`git fetch --atomic <remoto>` por remoto, en la franja con su progreso y Cancelar); sin remotos está desactivado con su tooltip.
  - [ ] El desplegable lista "Fetch de <remoto>" por remoto y solo trae ese.
  - [ ] Prune y Prune tags empiezan desmarcadas en un repo nuevo; marcadas, se recuerdan al cerrar y abrir Ramal solo en ese repo; Prune tags está desactivada sin Prune. Con Prune desaparece una rama borrada en el remoto; con Prune tags, un tag borrado.
  - [ ] Fetch periódico: con la ventana enfocada, a los 5 min trae los cambios de otro clon sin franja, solo con el icono junto a Fetch mientras corre; con la ventana en segundo plano o en otra pestaña no corre; desmarcado en el desplegable, no corre en ese repo y se recuerda.
  - [ ] Cede: con un remoto lento (p. ej. `git daemon` con un hook que espera), lanzar un checkout mientras corre el fetch periódico lo cancela, el checkout se hace al momento y no queda ningún `git` vivo en el Administrador de tareas.
  - [ ] Tras un fallo (remoto inaccesible), el icono ámbar dice el motivo en su tooltip y no hay más intentos; un fetch manual que falla lo deja así y uno correcto lo quita y el periódico vuelve a correr.
- [ ] **Pull y Push:**
  - [ ] Contadores: con commits propios sin subir, Push dice ↑n; tras un fetch desde la terminal con commits nuevos en el remoto, Pull dice ↓n; sin diferencias, solo "Pull" y "Push".
  - [ ] Pull fast-forward: avanza la rama, la franja muestra el progreso del fetch con Cancelar y luego "Fusionando…" con Cancelar desactivado; los contadores vuelven a cero.
  - [ ] Pull con ramas divergentes y `pull.ff` sin configurar crea un commit de merge; con `pull.ff=false` lo crea siempre; con `pull.ff=only` falla y la rama no se mueve; `pull.rebase=true` no cambia nada. El tooltip de Pull explica cada caso.
  - [ ] Pull con conflictos deja la franja ámbar del merge; mientras dura, Pull está desactivado con "Hay un merge en curso" y Push sigue disponible.
  - [ ] Cancelar el fetch de un pull no deja procesos `git` vivos y no fusiona nada.
  - [ ] HEAD desenganchado: Pull y Push desactivados con su tooltip.
  - [ ] Rama sin upstream: Pull desactivado ("La rama no sigue ninguna remota"); Push abre "Push de la rama…" con Set Upstream marcada y `origin` (o el único remoto) elegido; tras el push la rama sigue a la remota y Pull se activa.
  - [ ] "Push de la rama…" desde el menú de una rama local: varios remotos con casillas (preseleccionado el del upstream u `origin`), modo Normal al abrir siempre, también tras haber usado Force; no sube tags aunque `push.followTags=true`.
  - [ ] Force With Lease: con otro clon que sube a la misma rama sin que Ramal haga fetch, falla con "stale info" y el remoto conserva el commit del otro clon; tras un fetch (desde la terminal, o con el botón Fetch cuando exista) y el refresco, pasa.
  - [ ] Force sobrescribe la rama remota.
  - [ ] Delete Branch empieza con "Forzar la eliminación" desmarcada aunque la última vez se marcara, también al reabrir Ramal.
- [ ] **Ramas remotas:**
  - [ ] Menú de una rama remota: "Eliminar rama remota…" y "Pull en la rama actual…" siempre; "Fetch en la rama local…" solo si hay una rama local con el mismo nombre que no es la actual (en `origin/main` con `main` actual no sale).
  - [ ] "Eliminar rama remota…" pide confirmación; Cancelar no borra nada; al confirmar, la franja muestra el progreso con Cancelar, la rama desaparece del remoto (`git ls-remote`) y su etiqueta del grafo, y la local sigue ahí.
  - [ ] "Eliminar rama…" de una rama con upstream muestra "Borrar también `origin/<rama>` en el remoto" desmarcada, también si la última vez se marcó y al reabrir Ramal; marcada, borra la local y la remota; sin marcar, la remota sigue. En una rama sin upstream (o cuyo upstream ya no existe) la casilla no sale. Si borrar la local falla (sin fusionar y sin forzar), la remota no se toca.
  - [ ] "Fetch en la rama local…": "Forzar el fetch" empieza desmarcada siempre; con la remota por delante, la local avanza sin hacer checkout; con ramas divergentes falla ("non-fast-forward") y la local no se mueve; marcada, la local queda donde la remota.
  - [ ] "Pull en la rama actual…" de otra rama remota: trae y fusiona en la rama actual (avanza si puede); con "Crear un commit nuevo aunque el fast-forward sea posible" marcada crea siempre un commit de merge; la casilla empieza desmarcada en un Ramal nuevo y se recuerda (también al reabrir). Con HEAD desenganchado está desactivada; con un merge parado, desactivada con "Hay un merge en curso" (eliminar la rama remota y el fetch en la local siguen disponibles).
  - [ ] Checkout (menú o doble clic) de `origin/<rama>` con una local `<rama>`: el diálogo ofrece "Checkout de la rama existente y pull (solo fast-forward)", elegida al abrir, u "otro nombre", que enseña el campo con el foco y avisa si el nombre ya existe. Con la remota por delante, hace checkout y avanza; con ramas divergentes, hace el checkout, no fusiona nada y avisa con el mensaje sobre la salida de git.
  - [ ] Textos en español completos en el menú, los diálogos y el aviso.
- [ ] **Credenciales:**
  - [ ] HTTPS con GCM y sin credencial guardada: la ventana de Git Credential Manager sale encima de Ramal, no detrás (`GCM_MODAL_PARENTHWND`).
  - [ ] HTTPS sin GCM (`git config credential.helper ""` en el repo): Ramal pregunta el usuario (visible) y la contraseña (oculta, con puntos) en un diálogo dentro de la pestaña; con datos buenos el fetch termina; Ramal no guarda nada (el siguiente fetch vuelve a preguntar si el helper no guarda).
  - [ ] SSH con la OpenSSH de Windows (`core.sshCommand=C:/Windows/System32/OpenSSH/ssh.exe`) y una clave con passphrase fuera del agente: el diálogo pide la passphrase oculta y el fetch sigue, sin cuelgue; lo mismo con la ssh de Git for Windows.
  - [ ] Host desconocido (quitar la línea de `known_hosts`): el diálogo enseña el host y su huella con Aceptar y Cancelar; Aceptar continúa y ssh lo añade a `known_hosts`.
  - [ ] Cancelar (botón o Esc) en cualquiera de esos diálogos: la acción termina con la franja neutra "Cancelado", sin franja roja ni procesos `git`/`ssh` vivos en el Administrador de tareas; en un push tampoco sale el aviso ámbar.
  - [ ] Lanzar un fetch en una pestaña y pasar a otra antes de que pregunte: la primera se marca con el triángulo "Necesita atención", la ventana parpadea en la barra de tareas si no tiene el foco y Ramal no cambia de pestaña; al volver, el diálogo está allí y la marca se va al responder.
  - [ ] Con un `GIT_ASKPASS` o `core.askPass` propio (p. ej. un script que escribe en un fichero), git usa el del usuario y no el diálogo de Ramal; con un `SSH_ASKPASS` propio, ssh también.
  - [ ] El fetch periódico de un remoto que necesita credenciales no abre ningún diálogo ni la ventana de GCM; el icono ámbar dice "El fetch periódico necesita credenciales: haz un fetch manual" y no vuelve a intentarlo hasta un fetch manual correcto.
  - [ ] `ramal.exe --askpass "Password for 'x': "` desde una terminal sin Ramal abierto sale con código 1 y sin escribir nada.
- [ ] **Errores:** cada caso enseña su mensaje y su botón en la franja roja, con la salida de git plegada en "Detalles" (que la despliega y la vuelve a plegar):
  - [ ] Sin conexión (cable o Wi-Fi fuera, o un host inventado): "No hay conexión con <host>" y Reintentar, que repite la acción.
  - [ ] Repo inexistente o credenciales malas por HTTPS: "No se pudo autenticar en <host>, o el repositorio no existe" y Reintentar, que vuelve a preguntar.
  - [ ] SSH con una clave que el servidor no acepta: "<host> rechazó la clave SSH" con la pista de `ssh-add`, sin botón.
  - [ ] Host cambiado (cambiar la clave de `known_hosts`): "¡La identidad de <host> ha cambiado!" sin botón y sin ofrecer aceptarla.
  - [ ] Certificado no válido (p. ej. `https://self-signed.badssl.com/`): "Certificado no válido de <host>", sin botón.
  - [ ] Push rechazado porque otro clon subió antes: "El remoto tiene commits que no tienes" y Pull, que lo trae y fusiona.
  - [ ] Lease caducado (Force With Lease tras un push de otro clon): "El remoto cambió desde lo que ves" y Fetch.
  - [ ] Hook que rechaza el push (`pre-receive` con `exit 1` en un remoto local) o rama protegida de GitHub: las líneas `remote:` tal cual.
  - [ ] Upstream borrado en el remoto: Pull dice "La rama remota ya no existe" y Push… abre el diálogo de Push de la rama.
  - [ ] Cambios locales que chocan con el pull: "Tus cambios locales chocan con lo que llega" y Stash…, que abre el diálogo de Stash.
  - [ ] Un error que Ramal no conoce sale como antes: la orden y la salida de git, sin botón.
- [ ] **Operación en curso:** merge, cherry-pick (y secuencia de varios desde la terminal) y revert con conflictos; Abrir, mergetool, Marcar resuelto con marcas pendientes; Continuar, Saltar y Abortar; acciones bloqueadas con su tooltip.
- [ ] **Stashes:** vértice y carril, base lejano sin cargar, rama filtrada, detalle con no seguidos, Apply/Pop con y sin Reinstate Index, Pop con conflicto, Drop, Create Branch, Ctrl+S y Ctrl+Shift+S.
- [ ] **Cambios sin confirmar:** clic derecho en la fila: Stash… con mensaje y sin él, con y sin "Include Untracked" (marcada la primera vez y recordada al reabrir Ramal; sin marcar y solo con no seguidos, el botón se desactiva con su aviso); Reset… empieza en Mixed cada vez (quita lo preparado y deja los ficheros) y Hard pide otra confirmación antes de descartar; Clean Untracked… dice cuántos ficheros o carpetas borrará (una carpeta cuenta una vez) y deja los ignorados; sin cambios con seguimiento Reset está desactivado y sin no seguidos Clean también; con un merge parado, Stash y Reset desactivados con su tooltip y Clean disponible; textos en español completos.

## Fase 2 (v0.3), solo Windows

- [ ] **Registro de acciones (corte 1):**
  - [ ] "Menús y diálogos" y "Menú de commit" de arriba siguen pasando igual: mismas entradas, en el mismo orden, con los mismos diálogos.
  - [ ] Menús de stash, de cambios sin confirmar y de rama remota: mismas entradas que en la v0.2, también "Fetch en la rama local…" solo cuando hay una rama local con ese nombre que no es la actual.
  - [ ] Con un merge parado, las entradas bloqueadas de los menús de commit, rama, rama remota, stash y cambios sin confirmar dicen "Hay un merge en curso" en su tooltip, y Pull, en el suyo.
  - [ ] Con una acción en marcha (un fetch lento), las entradas de escritura de los menús salen desactivadas con "Espera a que termine la acción en marcha" en su tooltip; las de copiar siguen activas.
  - [ ] Durante un merge, doble clic en una rama: no hace checkout y sale un aviso con "Hay un merge en curso".
  - [ ] Atajos: Ctrl+R, Ctrl+O, Ctrl+W, Ctrl+, , Ctrl+S y Ctrl+Shift+S, y las entradas de File, View, Repository y Help, siguen funcionando con el foco en la lista, en el detalle y en la vista de diff.
  - [ ] Botones Fetch, Pull y Push, y Continuar, Saltar y Abortar de la barra de operación en curso: igual que en la v0.2; Continuar con conflictos dice cuántos quedan.
  - [ ] Textos en español completos en los tooltips y en el aviso.

- [ ] **Paleta de comandos** (corte 2, [#100](https://github.com/fcohermoso/ramal/issues/100)):
  - [ ] Ctrl+Shift+P y Ver → "Paleta de comandos…" abren un diálogo centrado con el campo enfocado, con el foco en la lista, en el detalle, en la vista de diff y en la pantalla de bienvenida. Esc borra lo escrito y, con el campo vacío, cierra; clic fuera también cierra.
  - [ ] Sin pestañas: solo el grupo Global (Abrir carpeta, Preferencias, Acerca de, web, Salir); sin Cerrar pestaña ni cambiar de pestaña.
  - [ ] Con un repo: Global, Repositorio (Actualizar, Fetch, Pull, Push, mostrar u ocultar remotas, tags, stashes y `origin/HEAD`, órdenes, first parent, estilo del grafo, shortcodes, Markdown, "Ir a rama o tag…", stash siguiente y anterior). Fetch no sale sin remotos; Pull, sin upstream.
  - [ ] Abrir el detalle de un commit (o su menú) y abrir la paleta: sale "Commit seleccionado «asunto»" con las entradas de su menú; cada una abre el mismo diálogo que desde el menú. Con el detalle de un stash o de los cambios sin confirmar, ese grupo no sale.
  - [ ] Con un merge parado: grupo "Operación en curso" con Continuar y Abortar (sin Saltar); con conflictos, Continuar sale atenuado con "Resuelve primero…"; Checkout, Cherry Pick, Revert y Pull salen atenuados con "Hay un merge en curso". Las filas atenuadas no se pueden elegir ni con Enter ni con clic.
  - [ ] Con una acción en marcha (un fetch lento), las escrituras salen atenuadas con "Espera a que termine la acción en marcha".
  - [ ] Cada fila muestra su atajo a la derecha (Ctrl+R, Ctrl+O, Ctrl+W, Ctrl+, , Ctrl+S, Ctrl+Shift+S, Ctrl+Tab, Ctrl+Shift+Tab).
  - [ ] Filtro: "cherry-pick", "reset", "stash", "fetch" encuentran sus comandos; "pestana" encuentra "Cerrar pestaña" (sin tilde) y "close tab" también (en inglés); dos palabras ("copiar hash") tienen que estar las dos. Sin coincidencias: "Ningún comando coincide".
  - [ ] Recientes: tras lanzar 6 comandos distintos desde la paleta, salen arriba los 5 últimos, el más nuevo primero y sin repetirse en su grupo. Se recuerdan al cerrar y reabrir Ramal (`state.json`, `recent_commands`). Un reciente que ahora no aplica no sale.
  - [ ] Ctrl+Tab y Ctrl+Shift+Tab (y "Pestaña siguiente/anterior" en la paleta) cambian de pestaña dando la vuelta; con una sola pestaña no salen.
  - [ ] "Ir a rama o tag…": la lista pasa a Ramas (la actual primero), Ramas remotas y Tags, sin `origin/HEAD`; con las remotas o los tags ocultos no salen. Elegir una selecciona su commit y lo centra; abre su detalle solo si había un detalle abierto (corte 3).
  - [ ] Con un repo grande, una rama o tag muy antiguo (fuera de lo cargado) se encuentra tras cargar el resto; con el filtro en una sola rama, una rama que no alcanza dice "<rama> no está en el filtro actual".
  - [ ] Textos en español completos (grupos, placeholder, filas, avisos).

- [ ] **Buscador e ir a HEAD** (corte 3, [#101](https://github.com/fcohermoso/ramal/issues/101)). Usa un repo grande (CPython) y otro pequeño con ramas, tags, un stash, un autor con `.mailmap` y HEAD en una rama que no está arriba.
  - [ ] Ctrl+F y Ver → "Buscar…" abren la barra bajo la de filtros con el campo enfocado: campo, "n de m", ↑ ↓, Aa, .*, "Abrir detalle" y ✕. Con la barra abierta, Ctrl+F vuelve a enfocarla y selecciona su texto (también con el foco en la lista o en el detalle).
  - [ ] Busca mientras escribes (con una pausa corta, sin trabarse al teclear deprisa en CPython): asunto, nombre y correo del autor (el de `.mailmap`), fecha tal como se ve en la columna (prueba los formatos de Preferencias, también el relativo), nombres de rama, rama remota, tag y `stash@{0}`, y un prefijo de hash de 4 o más caracteres (3 no basta). El cuerpo del mensaje no cuenta.
  - [ ] Sin distinguir mayúsculas por defecto; Aa las distingue y .* busca por regex (`^fix|feat`). Una regex inválida (`fix(`) pone el campo y el contador en rojo con "Expresión regular no válida" y no marca nada. Aa, .* y "Abrir detalle" se recuerdan al cerrar la barra, en otras pestañas y al reabrir Ramal.
  - [ ] Las filas que coinciden tienen un fondo tenue y la actual uno más fuerte; el texto encontrado (asunto, fecha, autor, hash) sale resaltado, también en un asunto con emoji o Markdown. Con "Atenuar merges" o "Atenuar lo que no es de HEAD", la coincidencia actual se ve normal.
  - [ ] Enter va a la siguiente (más antigua) y Shift+Enter a la anterior, igual que ↓ y ↑ de la barra; cada salto selecciona la fila y la centra. Con todo cargado, al pasar de la última vuelve a la primera con "Vuelta al principio" (y con Shift+Enter, "Vuelta al final").
  - [ ] En CPython (sin todo cargado), al acabarse las coincidencias cargadas sale "No hay más coincidencias en lo cargado" con "Buscar en todo el historial", sin cargar nada por su cuenta (el scroll y la barra de desplazamiento no cambian). Pulsarlo carga el resto y salta a la siguiente coincidencia.
  - [ ] Con "Abrir detalle" marcada, cada salto abre el detalle de la coincidencia; sin marcar, solo la selecciona (sin detalle) y un detalle abierto se cierra. Con el detalle abajo, el panel sigue a la coincidencia.
  - [ ] Un refresco (Ctrl+R, o un commit desde la terminal) conserva el texto, las marcas y la coincidencia actual, aunque cambie de fila.
  - [ ] Esc con el foco en la barra la cierra (las marcas se van y la fila sigue seleccionada); ✕ también. Esc con el foco en la lista quita la selección.
  - [ ] Ctrl+H y Ver → "Ir a HEAD": selecciona HEAD y lo centra, sin detalle; con un detalle abierto, pasa al de HEAD. Con HEAD muy atrás (`git checkout` de un commit antiguo de CPython), carga hasta encontrarlo. Con el filtro en una rama que no contiene HEAD, avisa "HEAD no está en el filtro actual". Con el foco en el campo del buscador, Ctrl+H también va a HEAD y el foco se queda en el campo.
  - [ ] La paleta lista "Buscar…" e "Ir a HEAD" con sus atajos (Ctrl+F, Ctrl+H).
  - [ ] Textos en español completos (placeholder, contador, tooltips, avisos y menú Ver).

- [ ] **Qué se carga:**
  - [ ] El combobox de ramas marca varias a la vez: "Todas" desmarca las demás, y desmarcarlo todo vuelve a "Todas". El resumen dice p. ej. "main, release/* +2". El filtro se aplica al cerrar la lista.
  - [ ] "Rama actual" sigue a HEAD: tras un checkout desde la terminal, la historia es la de la rama nueva; con HEAD desenganchado, la de HEAD.
  - [ ] Escribir `release/*` enseña las ramas que casan y "Añadir patrón «release/*»"; añadido, una rama nueva que case sale al refrescar; la ✕ lo borra. Probar `**` y `?`.
  - [ ] Ver → mostrar u ocultar tags, stashes y ramas remotas quita lo que solo ellos alcanzan y recarga; mostrar u ocultar `origin/HEAD` quita la etiqueta sin recargar.
  - [ ] Ver → Order: Commit Date, Author Date (en un repo grande sin commit-graph sale el esqueleto la primera vez) y Topological; un error de git enseña la orden con el orden elegido.
  - [ ] First Parent: sin flechas ↓ huérfanas; el detalle de un merge enseña todos sus padres y Cherry Pick/Revert de un merge siguen pidiendo el padre.
  - [ ] Stashes con filtro (solo los de las ramas elegidas), con Author Date y con Topological (justo encima de su base).
  - [ ] Cambiar el filtro, el orden o first parent deja a la vista el commit abierto; sin commit abierto, HEAD.
  - [ ] Todo se recuerda por repo al reabrir Ramal; una rama borrada sale del filtro; "Show only the current branch" solo vale para un repo sin filtro guardado.

- [ ] **Mensajes** (corte 7, [#105](https://github.com/fcohermoso/ramal/issues/105)). Prepara un repo con commits firmados: GPG con la clave en el anillo, GPG con la clave borrada (`gpg --delete-keys`), con una clave caducada o revocada, un commit firmado y luego modificado con `git hash-object` (firma mala), y SSH (`gpg.format=ssh`) con y sin `gpg.ssh.allowedSignersFile`.
  - [ ] **Firma:** el detalle de un commit firmado enseña la fila "Firma" justo después de Committer, **un instante después** que el resto (autor, mensaje y ficheros no esperan a gpg). Verificada: "✔ Verificada: <firmante>" en verde; clave sin confianza o SSH fuera de `allowedSignersFile`: "✔ Válida, confianza desconocida" en verde atenuado; caducada: ámbar; revocada y firma mala: rojo.
  - [ ] Sin la clave: "Firmado, sin verificar: falta la clave" en gris. SSH sin `allowedSignersFile`: "…: falta gpg.ssh.allowedSignersFile". Con `git config gpg.program C:/no/existe.exe`: "…: no se puede lanzar C:/no/existe.exe"; con `gpg.ssh.program` inexistente, lo mismo y **nunca** "Firma no válida". En ningún caso dice "sin firma".
  - [ ] El tooltip de la fila da la huella, la clave y la confianza (— si git no la sabe).
  - [ ] Un commit sin firmar no tiene fila "Firma"; un stash tampoco.
  - [ ] Preferencias → "Mostrar la firma de un commit en su detalle" desmarcada: la fila desaparece del detalle abierto y no vuelve a pedirse (sin procesos `gpg` en el Administrador de tareas); al marcarla, aparece sin cerrar el detalle.
  - [ ] Con `git config --global log.showSignature true`, el detalle y la firma siguen funcionando.
  - [ ] **Mailmap:** con un `.mailmap` que reescribe un autor (`Nombre Bueno <bueno@x> <viejo@x>`), la columna Autor, el detalle (Autor y Committer, y su `mailto:`) usan el nombre canónico, también con `git config log.mailmap false`.
  - [ ] **gitmoji:** `:sparkles: Añadir`, `:bug::fire:` y `:t-rex:` se ven como ✨, 🐛🔥 y 🦖 en el grafo y en el detalle; `:no_existe:` y `10:30:00` se quedan tal cual; dentro de `` `código` `` y de una URL no se convierten.
  - [ ] Ver → "Mostrar los shortcodes de gitmoji como emoji" (marcada al empezar) los apaga y los enciende en todas las pestañas al momento; Preferencias refleja el cambio y se recuerda al reabrir Ramal.
  - [ ] **Markdown en línea:** en el asunto del grafo y en el detalle, `` `código` `` (fondo; en el detalle, además, letra de código), `**negrita**`, `*cursiva*`, `_cursiva_` y `~~tachado~~`. `# título`, `- lista`, `> cita`, `1. uno`, una línea con 4 espacios y `<b>html</b>` se ven tal cual; `snake_case_name` y `2 * 3 * 4` no cambian.
  - [ ] El cuerpo conserva los saltos de línea, las líneas vacías (también dos seguidas) y la sangría.
  - [ ] Ver → "Mostrar el Markdown de los mensajes" (marcada al empezar) enseña las marcas tal cual (`**x**`) y las vuelve a aplicar; los enlaces siguen funcionando.
  - [ ] **URLs:** en el detalle, `https://…` y `http://…` son enlaces (también entre paréntesis y con un punto final, que se queda fuera); clic abre el navegador. Clic derecho sobre un enlace: "Abrir enlace" y "Copiar enlace" (pegar da la URL exacta); clic derecho fuera de un enlace no abre ese menú. `www.ejemplo.com`, `correo@ejemplo.com` y `ftp://…` no son enlaces. En el grafo las URLs no se enlazan.
  - [ ] Seleccionar y copiar texto del mensaje sigue funcionando (Ctrl+C), con emoji y marcas.
  - [ ] Textos en español completos (fila Firma, motivos, tooltip, menú del enlace, menú Ver y Preferencias).

- [ ] **Presentación** (corte 5, [#103](https://github.com/fcohermoso/ramal/issues/103)). Usa un repo con merges, una rama que HEAD no alcanza, un stash, una rama local con upstream en el mismo commit (`main` y `origin/main`) y otra con upstream en otro commit.
  - [ ] **Ajustes globales:** Ver → "Atenuar merges", "Atenuar lo que no es de HEAD", "Combinar ramas locales y remotas" y Detalle → "En línea"/"Abajo" cambian todas las pestañas al momento, sin recargar (el scroll y la selección se quedan); Preferencias enseña lo mismo y también lo cambia; todo se recuerda al reabrir Ramal.
  - [ ] **Atenuar:** con "Atenuar merges", los merges salen con el texto y el vértice al 50 %, pero las líneas a color entero. Con "Atenuar lo que no es de HEAD", lo mismo con la rama que HEAD no alcanza y el stash; los ancestros de HEAD, normales. La fila seleccionada se ve siempre normal. Las dos desmarcadas al empezar.
  - [ ] **Tooltip de vértice:** con el ratón quieto ~0,5 s sobre el vértice de un commit: asunto completo (con emoji y sin marcas de Markdown), autor con correo, fecha absoluta, hash corto y refs (la etiqueta combinada como "main ⇅ origin"). Sobre un stash: su mensaje y "Base: <hash> <asunto>". La fila de cambios sin confirmar no tiene. Fuera del vértice (en el texto de la fila) no sale.
  - [ ] **Etiqueta combinada:** `main` y `origin/main` en el mismo commit salen como una etiqueta "main ⇅ origin" (en negrita si es la actual); con upstream en otro commit, dos etiquetas. Su menú tiene las entradas de la rama local y, al final, un submenú "origin/main" con las de la remota (Checkout, Delete Remote Branch, Pull into Current Branch…, Copy Branch Name), que actúan sobre `origin/main`. Doble clic hace checkout de la local. Desmarcar la casilla de Ver vuelve a las dos etiquetas.
  - [ ] **Detalle abajo:** con Ver → Detalle → Abajo, el panel está bajo el grafo y dice "Selecciona un commit" sin selección. Un clic en una fila la resalta y el panel la enseña (un segundo clic la deja seleccionada); Esc quita la selección. El divisor se arrastra (y con foco, ↑/↓ lo cambian) y la altura se recuerda al reabrir. Con un detalle abierto en línea, cambiar a Abajo lo pasa al panel, y al revés.
  - [ ] **Árbol | lista:** la cabecera de ficheros del detalle de un commit, de un stash y de los cambios sin confirmar tiene el conmutador Árbol | Lista. La lista enseña la ruta completa con la carpeta atenuada, ordenada por ruta; el árbol compacta las carpetas de hijo único (`crates/ramal-ui/src`), que se pliegan de una vez. La elección vale para todas las pestañas y se recuerda.
  - [ ] **Padres enlazados:** en el detalle, los padres son hashes cortos azules con su asunto en un tooltip; un clic selecciona el padre con su detalle. En un repo grande con un padre lejano (el de un merge antiguo), carga lo que haga falta hasta encontrarlo.
  - [ ] **Teclado con el detalle abierto:** ↑/↓ van a la fila anterior y siguiente sin cerrarlo (también a la fila de cambios sin confirmar); Ctrl+↓ va al primer padre y Ctrl+↑ al hijo por primer padre (desde HEAD, a los cambios sin confirmar); Ctrl+Shift+↓ va al segundo padre de un merge; Ctrl+Shift+↑, a otro hijo si hay varios. Con el foco en un campo de un diálogo o en el divisor, las flechas no mueven la selección.
  - [ ] Textos en español completos (menú Ver, Preferencias, panel, conmutador, tooltips).
- [ ] **Operación en curso con rebase** (corte 8, [#106](https://github.com/fcohermoso/ramal/issues/106)). Prepara un repo con `main` y `topic` (3 commits de otro autor) que chocan en el mismo fichero, `origin/main` = `main`, y lanza cada caso **desde la terminal**, con Ramal abierto.
  - [ ] `git rebase origin/main` en `topic`: la barra dice "Rebase de topic sobre origin/main · 1 de 3", con Continuar (desactivado mientras haya conflictos, con "Resuelve 1 conflicto para continuar"), "Continuar con otro mensaje…", Saltar y Abortar. Los conflictos salen en "En conflicto" como en la v0.2.
  - [ ] Resolver y Continuar: pasa a "2 de 3" sin abrir ningún editor ni ventana de consola. Saltar: pasa a "3 de 3". Abortar pide confirmación ("La rama vuelve a donde estaba antes del rebase") y deja `topic` como estaba.
  - [ ] Durante el rebase, checkout, merge, cherry-pick, reset, pull y stash están desactivados con "Hay un rebase en curso".
  - [ ] Resolver y "Continuar con otro mensaje…": el diálogo trae el mensaje del commit parado; Intro añade una línea y Ctrl+Intro continúa. El commit lleva el mensaje escrito (también una línea que empieza por `#`) y conserva el autor (`git log --format=%an`).
  - [ ] `git rebase -i HEAD~2` cambiando el primer `pick` por `edit`: la barra dice "Parado para editar «asunto»". "Continuar con otro mensaje…" cambia el mensaje de ese commit sin cambiar el autor y sigue con el rebase.
  - [ ] `git rebase --apply origin/main` (backend antiguo): la misma barra con "n de m", sin "Continuar con otro mensaje…".
  - [ ] `git format-patch` de `topic` y `git am -3 0*.patch` en `main`: "Aplicando parches (git am) · 1 de 3", con Continuar, Saltar y Abortar.
  - [ ] `git merge --squash topic`: "Squash sin confirmar", sin Saltar. Resolver y Continuar crea un commit de un padre, sin líneas `# Conflicts`. Abortar pide confirmación y deja el árbol limpio. Escribiendo a mano `Squash de topic en main` como primera línea de `.git/SQUASH_MSG`, la barra dice "Squash de topic en main".
  - [ ] `git cherry-pick -n topic~2`: "Cherry-pick de «topic 1» sin commit", sin Saltar; Continuar confirma con el mensaje del commit.
  - [ ] `git cherry-pick -n main..topic` (para en un conflicto): solo Abortar, con "Termínalo en la terminal".
  - [ ] "Continuar con otro mensaje…" también en un merge, un cherry-pick y un revert parados: el commit lleva el mensaje escrito; el del cherry-pick conserva el autor.
  - [ ] Con Ramal instalado en `C:\Program Files\Ramal` (ruta con espacio), "Continuar con otro mensaje…" funciona igual.
  - [ ] Textos en español completos (títulos, botones, diálogo, motivos y confirmaciones).
- [ ] **Rebase y Drop** (corte 10, [#108](https://github.com/fcohermoso/ramal/issues/108)). Prepara un repo con `base`; `main` con un commit más; `topic` (actual) con `a`, `b` y `c`, cada uno con su fichero y fechas antiguas; y `origin/main` = `main`.
  - [ ] Menú de commit: "Rebase de la rama actual sobre este commit…" y "Drop…" debajo de Reset. Menú de rama local y de rama remota: "Rebase de la rama actual sobre esta rama…".
  - [ ] El rebase no se ofrece (entrada desactivada) sobre la rama actual, sobre `base` ni sobre ningún antepasado de HEAD, ni con HEAD desenganchado.
  - [ ] "…sobre esta rama…" en `main`: el diálogo dice "¿Rebase de topic sobre main?", con "Ignore Date" desmarcada y la nota "Reescribe todos los commits del rango con la fecha de hoy", y "Launch Interactive Rebase" activa (desde el corte 11).
  - [ ] Rebase: `topic` queda sobre `main` sin abrir ningún editor ni ventana de consola, y `git log --format=%ad` conserva las fechas de autor. Repetir sobre `origin/main` (desde la etiqueta remota) y sobre un commit.
  - [ ] Con "Ignore Date" marcada, los commits de `topic` llevan la fecha de hoy. Al volver a abrir el diálogo en el mismo repo sale marcada; en otro repo, desmarcada. Se recuerda al reabrir Ramal.
  - [ ] Con un merge entre la base y HEAD: aviso en rojo con el hash y el asunto del merge, "Launch Interactive Rebase" desmarcada; el rebase se lanza y aplana el merge.
  - [ ] Con un fichero con seguimiento modificado: "Hay cambios sin confirmar: haz Stash o descártalos" y Rebase desactivado. Un fichero sin seguimiento no bloquea.
  - [ ] Un rebase con conflicto se queda en la barra de operación en curso ("Rebase de topic sobre main · n de m"), con Continuar, Saltar y Abortar.
  - [ ] Durante un merge o un rebase en curso, las tres entradas salen desactivadas con "Hay un … en curso".
  - [ ] **Drop…** de `b`: "Quitar «b» de la historia de topic; se reescribe 1 commit". Al confirmar, `b` desaparece del grafo y su fichero del árbol, sin editor ni consola; `c` conserva su fecha de autor. Drop de `c` (HEAD): "se reescriben 0 commits".
  - [ ] Drop de la raíz (`base`) con más commits detrás: funciona (`--root`).
  - [ ] Drop… desactivado, con el motivo en el tooltip: en un commit de `main` ("El commit no está en la historia de HEAD"), en un merge ("El commit es un merge"), en un commit con un merge después ("Hay merges después del commit"), con cambios sin confirmar ("Hay cambios sin confirmar"), en el único commit de un repo nuevo ("Es el único commit de la rama") y con HEAD desenganchado ("HEAD no está en ninguna rama").
  - [ ] Con Ramal instalado en una carpeta con espacio, tilde y apóstrofo (`C:\Prueba\O'Brien José\ramal.exe`), Drop funciona igual.
  - [ ] Textos en español completos (entradas, diálogos, notas, avisos y tooltips).
- [ ] **Rebase interactivo** (corte 11, [#109](https://github.com/fcohermoso/ramal/issues/109)). El mismo repo de "Rebase y Drop", con `d` además en `topic` y un mensaje con cuerpo en `a`.
  - [ ] "…sobre esta rama…" en `main` con "Launch Interactive Rebase" marcada: Rebase abre el editor en toda la pestaña, con el título "Rebase interactivo de topic sobre main" y la línea "Se aplica de arriba abajo, sobre main". Al volver a abrir el diálogo, la casilla sale marcada; tras un rebase normal, desmarcada.
  - [ ] Lista del más antiguo (`a`) arriba al más nuevo abajo. Cada fila: asa ⠿, la acción en un botón de color con su desplegable (pick, reword, edit, squash, fixup, drop), hash corto, asunto, autor y fecha.
  - [ ] Teclado: ↑/↓ cambian de fila; P, R, E, S, F y D cambian la acción; Alt+↑/↓ mueven la fila. El desplegable de la acción hace lo mismo con el ratón.
  - [ ] Arrastrar una fila por el asa: sale una línea encima de la fila sobre la que caerá, y al soltar queda ahí; debajo de la última fila, al final.
  - [ ] Squash y fixup salen sangrados con un conector bajo su commit; drop, tachado.
  - [ ] Panel derecho en un pick o edit: el mensaje de solo lectura y "Pulsa R para cambiar el mensaje" (en edit, también que el rebase se para ahí). En un drop: "Este commit se quitará". En un fixup: "fixup: se une a «…» y su mensaje se descarta", con "Ir al commit resultante", que selecciona la cabeza.
  - [ ] R lleva el foco al mensaje, editable; Intro enfoca el mensaje; Esc sale del mensaje y otro Esc cancela. Tras escribir, "· editado" y "Restablecer mensaje", que vuelve al mensaje de partida.
  - [ ] Un grupo con squash muestra "«a» + 1 squash" (y "+ n fixup" si los hay) y el mensaje combinado: el de `a` (o su reword), una línea en blanco y el de cada squash.
  - [ ] Pie: un squash o fixup en la primera fila marca ⛔ en la fila y "⛔ <hash>: no hay un commit anterior al que unirlo", y desactiva "Lanzar rebase"; borrar todo el mensaje de un reword lo desactiva con "el mensaje está vacío"; todo en drop avisa "⚠ topic quedará en main"; sin cambios, "ℹ Sin cambios".
  - [ ] Cancelar o Esc: vuelve al grafo y `git log` no ha cambiado.
  - [ ] Lanzar rebase (o Ctrl+Intro) con un reword de `a` cuyo mensaje tiene una línea que empieza por `#`, `b` como squash, `c` en drop y `d` arriba: sin editor ni consola, `git log` muestra `d`, el reword con su línea `#` y el cuerpo de `b`, y sin `c`. Autor y fecha de autor de los commits se conservan.
  - [ ] Con un `edit`: la barra dice "Parado para editar «…»"; Continuar termina. Con un orden que choca: la barra muestra el conflicto y, al resolverlo y continuar, el mensaje nuevo sigue ahí con su línea `#` y sin "# Conflicts". Lo mismo con un fixup que choca: el commit lleva el mensaje del grupo, sin "# This is a combination…".
  - [ ] Con el editor abierto, un commit hecho desde la terminal en `topic` y después Lanzar rebase: no se lanza y sale "La rama ha cambiado desde que se abrió el editor: vuelve a abrirlo."
  - [ ] Con Ramal en una carpeta con espacio, tilde y apóstrofo, el rebase interactivo funciona igual.
  - [ ] Textos en español completos (título, panel, pie y botones).

- [ ] **Comparación y menú de fichero** (corte 6, [#104](https://github.com/fcohermoso/ramal/issues/104)). Prepara un repo con `main` y `topic` divergentes (cada una con commits propios que tocan el mismo fichero), un fichero renombrado, uno borrado, un binario (`.png`), uno de más de 5 MB, un stash con un fichero sin seguimiento y, en el trabajo, un fichero modificado y otro sin seguimiento.
  - [ ] Con el detalle de un commit abierto, Ctrl+clic en otra fila: el detalle pasa a "Comparación" con "antiguo → nuevo" (hash de 8 y asunto de cada lado), ⇄, ✕ y el número de ficheros; las dos filas salen resaltadas. Da igual qué fila se pulsó primero: va del más antiguo al más nuevo.
  - [ ] Entre la punta de `main` y la de `topic` salen los cambios de árbol a árbol, también los de `main` que `topic` no tiene (sin merge-base). Coincide con `git diff main topic --stat`.
  - [ ] ⇄ invierte el sentido (añadidos pasan a borrados). Pulsar un fichero abre la vista de diff con todos los ficheros de la comparación y el título "a → b". Esc vuelve a la comparación.
  - [ ] Ctrl+clic en una tercera fila cambia la segunda; Ctrl+clic en una de las dos, Esc o ✕ vuelven al detalle normal de la primera. Un clic normal en otra fila abre su detalle sin comparación.
  - [ ] Con el detalle abajo (Preferencias), la comparación sale en el panel de abajo y funciona igual.
  - [ ] Menú de commit: "Comparar con el seleccionado" (desactivada sobre la propia fila seleccionada) y "Comparar con los cambios sin confirmar" (solo si se ve esa fila). También en el menú de stash y en la paleta.
  - [ ] Ctrl+clic en la fila de cambios sin confirmar (o desde el menú): sale el grupo "Sin seguimiento" aparte y ⇄ sale desactivado con su motivo. Al modificar o crear un fichero desde fuera, la comparación se actualiza sola.
  - [ ] Un stash se compara por su estado de trabajo guardado (como `git diff <commit> stash@{0}`).
  - [ ] Clic derecho en un fichero del detalle de commit, de stash, de la comparación y de la lista de la vista de diff: Ver el fichero en esta revisión, Diff con el fichero de trabajo, Abrir, Mostrar en la carpeta, Reset del fichero a esta revisión…, Copiar ruta relativa y Copiar ruta absoluta. En los cambios sin confirmar (y en una comparación hacia ellos), solo Abrir, Mostrar en la carpeta y copiar rutas.
  - [ ] "Esta revisión": en un commit, ese commit; en un stash, el stash (y los sin seguimiento del stash, también); en una comparación, el lado nuevo; en un renombrado, la ruta nueva.
  - [ ] Ver el fichero: ocupa la pestaña, con resaltado y números de línea, título "ruta en a1b2c3d4" y ←; Esc vuelve a donde estaba (detalle o vista de diff). El binario dice "Fichero binario (n KB)"; el de más de 5 MB avisa y no lo carga.
  - [ ] Diff con el fichero de trabajo: abre la vista de diff de ese fichero contra el trabajo, con título "ruta: a1b2c3d4 → trabajo"; el difftool también funciona.
  - [ ] Abrir lo abre con la aplicación del sistema; Mostrar en la carpeta abre el Explorador con el fichero seleccionado. Copiar ruta relativa y absoluta (con `\` en Windows) van al portapapeles.
  - [ ] Reset del fichero: pide confirmación ("Se perderán los cambios sin confirmar de <ruta>") y deja el fichero y el índice como en la revisión. Durante un merge parado sale desactivado con "Hay un merge en curso".
  - [ ] En un fichero borrado en esa revisión, Ver y Reset salen atenuados con "El fichero no existe en esta revisión"; Abrir, con "El fichero ya no existe en el directorio de trabajo" si tampoco está en el trabajo.
  - [ ] Textos en español completos (cabecera, tooltips, menú, diálogo y vista del fichero).

- [ ] **Squash, No Commit y Record Origin** (corte 9, [#107](https://github.com/fcohermoso/ramal/issues/107)). Prepara un repo con `main` y un commit propio, `topic` (dos commits que añaden `a.txt` y `b.txt`), `conf` (cambia una línea que `main` también cambia) y un `origin` con `topic` subida como `feature`.
  - [ ] Merge de `topic`: salen "Squash de los commits" y "No Commit" desmarcadas la primera vez, debajo de No fast-forward.
  - [ ] Al marcar Squash, No fast-forward sale desmarcada y desactivada, y aparece el mensaje con el foco: "Squash de topic en main", una línea en blanco y "* asunto" por commit, del más antiguo al más nuevo. Intro es salto de línea y Ctrl+Intro hace el merge. Con el mensaje vacío el botón se desactiva.
  - [ ] Squash limpio: un solo commit nuevo en `main`, con un padre (`git log --format=%P -1`) y el mensaje tal como se escribió. No queda barra ni `.git/SQUASH_MSG`.
  - [ ] Squash con `merge.ff=false` en la configuración: funciona igual (Ramal pasa `--ff`).
  - [ ] Squash con conflictos (rama `conf`): la barra dice "Squash de conf en main", con Continuar, "Continuar con otro mensaje…" y Abortar, sin Saltar. Al resolver y Continuar, el commit lleva el mensaje del diálogo, sin "# Conflicts". Abortar deja `main` como estaba.
  - [ ] Squash con No Commit: no se confirma; queda la barra Squash con Continuar activo desde el principio.
  - [ ] Más de 50 commits: el mensaje lista 50 y termina con "… y N más".
  - [ ] No Commit sin Squash en un merge que podría ser fast-forward (desde una rama detrás de `topic`): No fast-forward sale marcada y desactivada; la rama no avanza y queda la barra de merge con Continuar activo. Continuar crea un merge de dos padres.
  - [ ] "Pull into current branch…" de `origin/feature`: solo Squash (sin No Commit), desmarcada. Con Squash, trae y confirma un solo commit "Squash de origin/feature en main". El botón Pull de la barra de herramientas no cambia.
  - [ ] Cherry Pick…: "No Commit" y "Record Origin" desmarcadas la primera vez. Con No Commit, los cambios quedan preparados y la barra dice "Cherry-pick de «asunto» sin commit"; Continuar confirma con el mensaje del commit (el autor pasa a ser el tuyo).
  - [ ] Record Origin: el commit acaba en "(cherry picked from commit <hash completo>)". También con No Commit (al continuar), con conflictos (tras resolver y continuar) y en un merge con la elección de padre.
  - [ ] Las cinco casillas se recuerdan al volver a abrir cada diálogo, también tras cerrar y abrir Ramal.
  - [ ] Textos en español completos (casillas y mensaje del Squash).

## Fase 3 (v0.4), solo Windows

Cada corte del [PRD 03](prd/03-revision-de-codigo.md) añade aquí su parte.

- [ ] **Revisión en el detalle** (corte 1, [#129](https://github.com/fcohermoso/ramal/issues/129)). Prepara un repo con un commit que cambie varios ficheros en carpetas (`src/a.rs`, `src/ui/b.rs`, `c.txt`), otro que renombre uno, un stash con un fichero sin seguimiento y algún cambio sin confirmar.
  - [ ] En el detalle del commit sale "Empezar revisión" encima de "Ficheros". Al pulsarlo pasa a "Revisión: 0 de 3 · Terminar" y todos los ficheros y sus carpetas salen en negrita, en árbol y en lista.
  - [ ] Pulsar `src/a.rs` abre la vista de diff con él a la vista. Al volver (Esc), `src/a.rs` ya no está en negrita, tiene el ojo detrás (tooltip "Último visto") y el contador dice "1 de 3". La carpeta `src` sigue en negrita mientras quede `src/ui/b.rs`.
  - [ ] Menú de fichero con la revisión en curso: arriba "Marcar como revisado" o "Marcar como no revisado", según el fichero. Sin revisión no sale ninguno de los dos.
  - [ ] "Ver el fichero en esta revisión" y "Abrir" lo marcan. "Diff con el fichero de trabajo" solo le pone el ojo, sin quitar la negrita.
  - [ ] Al marcar el último pendiente: la revisión termina sola, vuelve "Empezar revisión" y sale el aviso "Revisión terminada: 3 ficheros" con "Deshacer". Deshacer la deja como antes de ese marcado. Sin pulsarlo, el aviso se va solo a los 8 s.
  - [ ] "Terminar" la acaba sin preguntar: sin negritas ni ojo.
  - [ ] La revisión sigue ahí al cerrar el detalle, al ir a otro commit y volver, al cerrar la pestaña y abrirla, y al cerrar Ramal y abrirlo.
  - [ ] Stash: el detalle tiene el botón, y la revisión incluye los ficheros sin seguimiento del grupo aparte.
  - [ ] Comparación (Ctrl+clic en otra fila): el botón sale sobre la lista de ficheros de la comparación. Tras marcar el fichero renombrado, ⇄ muestra la misma revisión con el mismo contador, y el renombrado sigue revisado con su otro nombre. Comparar las mismas dos filas empezando por la otra también la encuentra.
  - [ ] Con la fila de cambios sin confirmar, sola o en una comparación, no sale el botón.
  - [ ] En `%APPDATA%\Ramal\state.json` hay `reviews` dentro del repo; cambiando a mano el `last_active` de una a hace más de 90 días, desaparece al abrir Ramal.
  - [ ] Textos en español completos (botón, contador, tooltip, menú y aviso).
- [ ] **Revisión en la vista de diff** (corte 2, [#130](https://github.com/fcohermoso/ramal/issues/130)). El mismo repo; al commit de varios ficheros añádele dos más para tener al menos cinco.
  - [ ] Pulsar un fichero del detalle sin revisión abre la vista de diff con "Empezar revisión" en la barra, entre el título y los botones de modo. Al pulsarlo pasa a "Revisión: 0 de 5 · Terminar", los ficheros de la lista salen en negrita y cada cabecera tiene la casilla "Revisado".
  - [ ] Pulsar un fichero de la lista lo lleva arriba, le quita la negrita, le pone el ojo (tooltip "Último visto") y lo resalta como seleccionado. No se pliega.
  - [ ] Marcar la casilla lo pliega y sube el contador; desmarcarla lo despliega y lo baja. La casilla funciona igual en la cabecera fija de arriba (con el fichero a medias por el scroll).
  - [ ] Alt+↓ y Alt+↑ mueven el ojo y la selección al pendiente siguiente o anterior sin marcar nada, y dan la vuelta al llegar al final. Hacer scroll no marca nada.
  - [ ] Alt+R marca el fichero seleccionado, lo pliega y salta al siguiente pendiente. Sobre uno ya revisado lo desmarca, lo despliega y se queda en él. Con el último pendiente, la revisión termina con el aviso "Revisión terminada: 5 ficheros" y vuelve "Empezar revisión".
  - [ ] Al volver al detalle (Esc) se ve lo marcado en la vista de diff: negritas, ojo y contador. Y al revés: lo marcado en el detalle sale marcado en la vista de diff, y los revisados empiezan plegados, salvo el fichero que se pulsó para abrirla.
  - [ ] Paleta (Ctrl+Shift+P) con la vista de diff abierta: grupo "Revisión" con "Empezar revisión"; con la revisión en curso, "Terminar revisión", "Marcar o desmarcar revisado e ir al siguiente pendiente", "Siguiente fichero pendiente" y "Fichero pendiente anterior", con sus atajos.
  - [ ] "Terminar" en la barra la acaba sin preguntar: sin negritas, ojo ni casillas.
  - [ ] Stash y comparación (también tras ⇄): la barra sale igual en su vista de diff.
  - [ ] Sin barra ni casillas en la vista de diff de los cambios sin confirmar, de una comparación con ellos ni de "Diff con el fichero de trabajo" (aunque el commit tenga una revisión en curso). Alt+R y Alt+↑/↓ no hacen nada.
  - [ ] En el editor del rebase interactivo, Alt+↑ y Alt+↓ siguen moviendo las líneas.
  - [ ] Textos en español completos (barra, casilla, tooltip y paleta).
- [ ] **Varias revisiones** (corte 3, [#131](https://github.com/fcohermoso/ramal/issues/131)). En el mismo repo, empieza revisiones en dos commits (marca algún fichero en uno), en el stash y en una comparación, y crea un commit fuera de cualquier rama (`git commit` y luego `git reset --hard HEAD~1`) con una revisión empezada antes del reset.
  - [ ] En el grafo, el commit y el stash con revisión llevan un ojo detrás de sus etiquetas, con el tooltip "Revisión: n de m" igual que el contador de su detalle. Los extremos de la comparación no llevan ninguno.
  - [ ] Paleta (Ctrl+Shift+P): el grupo "Revisión" tiene "Retomar una revisión…", "Terminar una revisión…" y "Terminar todas las revisiones". Escribir "revision" o "review" los encuentra.
  - [ ] "Retomar una revisión…" pasa a la lista de revisiones del repo: hash corto (o "a1b2c3d4 ↔ e5f6a7b8" en la comparación), asunto (o los dos), "n de m" y "hace …", la de actividad más reciente arriba. El filtro encuentra por hash y por asunto, sin mirar mayúsculas ni acentos.
  - [ ] Al elegir la de un commit del grafo se abre su vista de diff con el primer pendiente a la vista; Esc vuelve a su detalle con la revisión.
  - [ ] Al elegir la del commit fuera de las ramas (o uno que oculte el filtro de ramas), se abre igual su vista de diff en el primer pendiente; Esc vuelve al grafo sin detalle.
  - [ ] La del stash abre su vista de diff con su fichero sin seguimiento; la de la comparación, la vista de diff "a → b".
  - [ ] Con una revisión de un commit que ya no existe (borra la rama del commit perdido y haz `git reflog expire --expire=now --all` y `git gc --prune=now`): sale "La revisión de a1b2c3d4 ya no se puede abrir: el commit no existe" con "Terminarla" y "Cancelar". Cancelar la deja en la lista; Terminarla la quita.
  - [ ] "Terminar una revisión…" muestra la misma lista y termina la elegida sin preguntar: su ojo del grafo desaparece al momento, y si su detalle está abierto vuelve "Empezar revisión".
  - [ ] "Terminar todas las revisiones" pregunta "Se terminarán n revisiones de este repo"; Cancelar no toca nada y "Terminarlas" las quita todas (detalle, grafo y `state.json`). Las de otro repo abierto en otra pestaña siguen.
  - [ ] Sin revisiones en el repo, los tres comandos salen atenuados en la paleta con "No hay revisiones en curso".
  - [ ] Textos en español completos (paleta, lista, tooltip y diálogos).
- [ ] **Regresiones** (corte 4, [#132](https://github.com/fcohermoso/ramal/issues/132)). Repasa, sin ninguna revisión en curso y luego con una, las partes de antes que la revisión toca:
  - [ ] Detalle: **Detalle** y **Vista de diff** del principio de la lista, **Stashes** y **Cambios sin confirmar** de la Fase 1, y **Presentación** de la Fase 2 (detalle anclado, árbol de ficheros, teclado con el detalle abierto).
  - [ ] Comparación y menú de fichero: **Comparación y menú de fichero** de la Fase 2 (⇄, Ver, Abrir y Diff con el fichero de trabajo, que ahora conviven con "Marcar como revisado").
  - [ ] Paleta: **Paleta de comandos** de la Fase 2 (atajos, recientes y "Ir a rama o tag…", que comparte el segundo paso con Retomar), y que Alt+↑/↓ siguen moviendo líneas en **Rebase interactivo**.
  - [ ] `state.json`: **Pestañas y sesión** del principio de la lista y **Filtros** ("Show Remote Branches" recordada por repo); con un `state.json` de la v0.3.1, sin `reviews`, Ramal arranca y conserva pestañas, anchos y filtros.

## Fase 4 (v0.5), solo Windows

Cada corte del [PRD 04](prd/04-configuracion-e-integraciones.md) rellena aquí su parte.

- [ ] **Panel, General y Usuario** (corte 1, [#140](https://github.com/fcohermoso/ramal/issues/140)). Un repo con ramas remotas, tags y un stash, en español.
  - [ ] El menú Repositorio tiene "Ajustes del repo…" debajo de "Actualizar", tras un separador. La paleta lo encuentra al escribir "ajustes", "settings", "email" o "remote".
  - [ ] Se abre un diálogo "Ajustes del repo" sobre la pestaña, con la barra General, Usuario, Remotos, Issues, Pull requests y Compartir, y General a la vista. Las cuatro últimas dicen "Todavía no hay nada aquí.". Esc y la ✕ lo cierran.
  - [ ] General marca lo mismo que el menú Ver: "Ramas remotas", "Tags", "Stashes", "origin/HEAD", el orden y "Solo el primer padre de los merges". Al cambiar una, el grafo se recarga detrás. Al cerrar el diálogo, el menú Ver la tiene igual; y lo que se cambia en Ver sale así al abrir otra vez el diálogo.
  - [ ] "Nombre visible" muestra en gris el nombre de la carpeta. Al escribir "Mi repo", la pestaña y el título de la ventana ("Mi repo — Ramal") cambian con cada tecla. Al cerrar la pestaña, los recientes de la pantalla de inicio muestran "Mi repo" con la ruta debajo. Sigue igual al cerrar y abrir Ramal. Al vaciar el campo vuelve el nombre de la carpeta.
  - [ ] Usuario dice "Cargando…" un momento y luego muestra `user.name` y `user.email`, cada uno con "Este repo" y "Global" ("Sin valor" en gris si no hay) y la línea "Se aplica: …, de este repo" o "…, el global".
  - [ ] Cambiar el nombre de este repo y pulsar "Guardar" (o Intro): `git config --local user.name` lo da, y la línea pasa a "…, de este repo". El global no cambia. "Guardar" está atenuado mientras el texto es el de git, y durante un fetch, con el tooltip "Espera a que termine la acción en marcha".
  - [ ] Vaciar el correo de este repo y guardar lo quita del `.git/config` (`git config --local --list` ya no lo tiene) y se aplica el global. Lo mismo con el global: vaciarlo lo quita de `~/.gitconfig` sin tocar el del repo.
  - [ ] Con `[includeIf "gitdir:C:/ruta/del/repo/"]` y `path = C:/otro.gitconfig` (con un `[user] email = …`) al final de `.git/config`, el correo dice "Se aplica: …, de C:\otro.gitconfig" y sale el aviso de que lo de este repo no se aplica. Guardar otro correo en este repo lo guarda pero el aviso sigue.
  - [ ] Textos en español completos (menú, paleta, secciones, campos, botones y avisos), y en inglés con el idioma en inglés.
- [ ] **Remotos** (corte 2, [#141](https://github.com/fcohermoso/ramal/issues/141)). Un clon de un repo de GitHub con `origin` (HTTPS), ramas remotas y una rama local que sigue a `origin`, en español; para el prune, una rama de prueba en el remoto.
  - [ ] Ajustes del repo › Remotos dice "Cargando…" un momento y luego muestra `origin` con su URL de fetch, "Push: La de fetch" y los botones ojo, "Fetch…", "Prune", "Editar" y "Borrar". Debajo, "Añadir remoto…".
  - [ ] En un repo sin remotos (`git init` con un commit) dice "Este repo no tiene remotos." y solo ofrece "Añadir remoto…".
  - [ ] "Añadir remoto…" abre un diálogo encima con Nombre, Fetch, Push ("Vacía = la de fetch" en gris) y "Hacer fetch ahora" marcada. "Guardar" con todo vacío avisa en rojo "Falta el nombre" y "Falta la URL de fetch". El nombre `a b` dice "Git no acepta ese nombre para un remoto" y `origin`, "Ya hay un remoto con ese nombre"; el aviso se va al corregirlo. Esc cierra solo el formulario.
  - [ ] Añadir `fork` con la URL de un fork y la casilla marcada: el diálogo se cierra, la barra de la pestaña muestra el progreso del fetch con Cancelar, y al terminar `fork` sale en la lista y sus ramas en el grafo. Sin la casilla no hace fetch. Con una URL de push, la fila la muestra y `git remote -v` la da.
  - [ ] "Editar" de `fork` abre el mismo formulario sin la casilla y con la nota del renombrado. Cambiar el nombre a `mio` y guardar: la lista y el grafo pasan a `mio/…`, y una rama local que seguía a `fork` sigue a `mio` (`git branch -vv`). Vaciar la URL de push vuelve a "La de fetch".
  - [ ] Con `git config --add remote.mio.fetch +refs/heads/main:refs/remotes/otro/main`, renombrar `mio` muestra en la sección "Git avisa:" con el texto de git sobre el refspec, en amarillo, sin aviso de error.
  - [ ] El ojo de `origin` (tooltip "Ocultar las ramas de este remoto") se tacha, la fila se atenúa y las ramas `origin/…` desaparecen del grafo y del filtro de ramas, que se recarga; el tooltip pasa a "Mostrar las ramas de este remoto". Sigue oculto al cerrar y abrir Ramal. Con "Mostrar ramas remotas" desmarcado en Ver no sale ninguna rama remota, tengan el ojo como lo tengan. Al renombrar un remoto oculto sigue oculto con el nombre nuevo.
  - [ ] "Fetch…" pregunta con "Prune" y "Prune tags" como estén en el menú del botón Fetch; "Prune tags" está atenuada sin "Prune". Marcarlas aquí no las cambia en ese menú. Aceptar hace el fetch con progreso.
  - [ ] Borrar la rama de prueba en GitHub y pulsar "Prune": pregunta "Se borrarán las ramas remotas de origin que ya no existen en el remoto"; al aceptar, `origin/<rama de prueba>` desaparece del grafo sin traer nada nuevo. Con un remoto que pide credenciales, sale el diálogo de credenciales de Ramal y no una consola; Cancelar lo para.
  - [ ] "Borrar" de un remoto que sigue `main` pregunta "¿Seguro que quieres borrar el remoto mio? La rama main dejará de seguir a mio." (con dos o más, "Las ramas a y b dejarán…"); sin ramas que lo sigan, la pregunta es simple. Cancelar no borra nada. Aceptar lo quita de la lista, sus ramas del grafo y su ojo.
  - [ ] Mientras corre un fetch, "Fetch…", "Prune", "Editar", "Borrar", "Añadir remoto…" y "Guardar" del formulario están atenuados con el tooltip "Espera a que termine la acción en marcha"; el ojo sigue activo. Un fallo de git (por ejemplo, un fetch a una URL que no existe) sale en el aviso de error de siempre, con la orden.
  - [ ] Textos en español completos (sección, filas, formulario, preguntas y avisos), y en inglés con el idioma en inglés.

- [ ] **Enlazado de issues** (corte 3, [#142](https://github.com/fcohermoso/ramal/issues/142)). Por rellenar en el corte.
- [ ] **Creación de PRs** (corte 4, [#143](https://github.com/fcohermoso/ramal/issues/143)). Por rellenar en el corte.
- [ ] **Configuración compartida** (corte 5, [#144](https://github.com/fcohermoso/ramal/issues/144)). Por rellenar en el corte.
- [ ] **Regresiones** (corte 6, [#145](https://github.com/fcohermoso/ramal/issues/145)). Por rellenar en el corte.

## macOS, pendiente

No se pasa hasta que se retome macOS. Sale de las investigaciones [credenciales-sin-terminal](research/credenciales-sin-terminal.md#qué-probar-a-mano-cuando-haya-un-mac) y [progreso-y-cancelacion](research/progreso-y-cancelacion.md#qué-probar-en-un-mac): con Ramal lanzado desde Finder, pasar las 9 pruebas de cada una (entorno y `PATH` de los hijos, osxkeychain, GCM, SSH con y sin agente, askpass, *shim* de `/usr/bin/git`, grupo de procesos y `killpg`, SIGTERM frente a SIGKILL, mantenimiento separado, Ramal muerto, formato de progreso).
