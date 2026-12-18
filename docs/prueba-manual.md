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
- [ ] **Ramas remotas:** Delete Remote Branch, "Borrar también en el remoto", Fetch into local branch con y sin Force, Pull into current branch, checkout y pull con ramas divergentes.
- [ ] **Credenciales:** HTTPS con GCM (ventana encima de Ramal); SSH con la OpenSSH de Windows y clave con passphrase (diálogo en Ramal, sin cuelgue); host desconocido con huella; cancelar el diálogo; pestaña de fondo marcada "necesita atención"; el fetch periódico no pregunta.
- [ ] **Errores:** sin conexión, repo inexistente, push rechazado, lease caducado, upstream borrado y cambios locales que chocan: mensaje, botón y "Detalles".
- [ ] **Operación en curso:** merge, cherry-pick (y secuencia de varios desde la terminal) y revert con conflictos; Abrir, mergetool, Marcar resuelto con marcas pendientes; Continuar, Saltar y Abortar; acciones bloqueadas con su tooltip.
- [ ] **Stashes:** vértice y carril, base lejano sin cargar, rama filtrada, detalle con no seguidos, Apply/Pop con y sin Reinstate Index, Pop con conflicto, Drop, Create Branch, Ctrl+S y Ctrl+Shift+S.
- [ ] **Cambios sin confirmar:** clic derecho en la fila: Stash… con mensaje y sin él, con y sin "Include Untracked" (marcada la primera vez y recordada al reabrir Ramal; sin marcar y solo con no seguidos, el botón se desactiva con su aviso); Reset… empieza en Mixed cada vez (quita lo preparado y deja los ficheros) y Hard pide otra confirmación antes de descartar; Clean Untracked… dice cuántos ficheros o carpetas borrará (una carpeta cuenta una vez) y deja los ignorados; sin cambios con seguimiento Reset está desactivado y sin no seguidos Clean también; con un merge parado, Stash y Reset desactivados con su tooltip y Clean disponible; textos en español completos.

## macOS, pendiente

No se pasa hasta que se retome macOS. Sale de las investigaciones [credenciales-sin-terminal](research/credenciales-sin-terminal.md#qué-probar-a-mano-cuando-haya-un-mac) y [progreso-y-cancelacion](research/progreso-y-cancelacion.md#qué-probar-en-un-mac): con Ramal lanzado desde Finder, pasar las 9 pruebas de cada una (entorno y `PATH` de los hijos, osxkeychain, GCM, SSH con y sin agente, askpass, *shim* de `/usr/bin/git`, grupo de procesos y `killpg`, SIGTERM frente a SIGKILL, mantenimiento separado, Ramal muerto, formato de progreso).
