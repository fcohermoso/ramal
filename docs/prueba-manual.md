# Lista de prueba manual

Se pasa en Windows y en macOS (Apple Silicon) en cada actualización de GPUI Kit, antes de cerrar cada fase y, en la parte que le toque, en cada corte que cambie la UI o el rendimiento. Usa CPython (unos 175k commits) con commit-graph y un repo pequeño con merges, tags y cambios sin confirmar.

- [ ] **Abrir:** CPython abre y pinta la primera pantalla en menos de 1 s (`ramal-bench` en local).
- [ ] **Scroll:** arrastrar y rueda rápida de arriba abajo sin tirones; la carga automática no mueve filas ya vistas.
- [ ] **Grafo:** colores, curvas, flechas de líneas cortadas, padres no cargados y nitidez del texto en pantalla normal y HiDPI/Retina.
- [ ] **Detalle:** abrir y cerrar (clic, ✕, Esc), redimensionar con el asa (ratón y ↑ ↓), árbol de ficheros, cambios sin confirmar.
- [ ] **Vista de diff:** lado a lado y unificado, palabras/caracteres/líneas, resaltado, fichero grande plegado, binarios y renombrados, "Open in <tool>" con y sin difftool, volver con Esc.
- [ ] **Menús y diálogos:** un menú de cada tipo; un diálogo con validación de nombre, Enter y Esc; error de git visible.
- [ ] **Tema:** claro, oscuro y seguir al sistema al cambiarlo en caliente.
- [ ] **Pestañas y sesión:** "Open folder…" (Ctrl/Cmd+O), arrastrar una carpeta a la ventana y al icono, una carpeta con varios repos (abrir uno y todos), recientes (fijar y quitar), abrir tres repos, cerrar y reabrir Ramal (pestañas, ventana, anchos de columna, altura del detalle y modo del diff), `ramal ruta` con Ramal abierto.
- [ ] **Refresco:** un commit desde la terminal aparece solo y sin mover el scroll.
- [ ] **Idioma:** español completo, sin claves sueltas ni textos cortados.
