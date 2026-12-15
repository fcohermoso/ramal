# Lista de prueba manual

Se pasa en Windows y en macOS (Apple Silicon) en cada actualización de GPUI Kit, antes de cerrar cada fase y, en la parte que le toque, en cada corte que cambie la UI o el rendimiento. Usa CPython (unos 175k commits) con commit-graph y un repo pequeño con merges, tags y cambios sin confirmar.

- [ ] **Abrir:** CPython abre y pinta la primera pantalla en menos de 1 s (`ramal-bench` en local).
- [ ] **Scroll:** arrastrar y rueda rápida de arriba abajo sin tirones; la carga automática no mueve filas ya vistas.
- [ ] **Grafo:** colores, curvas, flechas de líneas cortadas, padres no cargados y nitidez del texto en pantalla normal y HiDPI/Retina.
- [ ] **Detalle:** abrir y cerrar (clic, ✕, Esc), redimensionar con el asa (ratón y ↑ ↓), árbol de ficheros, cambios sin confirmar.
- [ ] **Vista de diff:** lado a lado y unificado, palabras/caracteres/líneas, resaltado, fichero grande plegado, binarios y renombrados, "Open in <tool>" con y sin difftool, volver con Esc.
- [ ] **Menús y diálogos:** clic derecho en rama local, remota y tag; doble clic en etiqueta (local directo, remota con diálogo); Rename con nombre no válido, Enter y Esc; Delete sin forzar muestra el error de git con la orden, y "Force Delete" se recuerda al reabrir Ramal; Merge con `--no-ff` marcado; Push Tag con un remoto y con varios (casillas, `origin` marcado; sin remotos, desactivado); Copy Name; indicador mientras corre una acción.
- [ ] **Menú de commit:** clic derecho en una fila (y en una etiqueta de esa fila, que abre el de la etiqueta); Add Tag anotado con mensaje y ligero; Create Branch; Checkout deja HEAD desenganchado; Cherry Pick y Revert piden el padre solo en merges; Merge con `--no-ff` marcado; Reset en Soft, Mixed (por defecto) y Hard; Copy Commit Hash y Copy Commit Subject.
- [ ] **Tema:** claro, oscuro y seguir al sistema al cambiarlo en caliente.
- [ ] **Pestañas y sesión:** "Open folder…" (Ctrl/Cmd+O), arrastrar una carpeta a la ventana y al icono, una carpeta con varios repos (abrir uno y todos), recientes (fijar y quitar), abrir tres repos, cerrar y reabrir Ramal (pestañas, ventana, anchos de columna, altura del detalle y modo del diff), `ramal ruta` con Ramal abierto.
- [ ] **Refresco:** un commit desde la terminal aparece solo y sin mover el scroll; editar un fichero solo cambia la fila de cambios sin confirmar; con el detalle abierto, un commit nuevo lo deja abierto y un reset que borra su commit lo cierra; pestaña en segundo plano marcada y refrescada al activarla; botón Refresh y Ctrl/Cmd+R; cambios hechos con la ventana sin foco se ven al volver.
- [ ] **Idioma:** español completo, sin claves sueltas ni textos cortados.
