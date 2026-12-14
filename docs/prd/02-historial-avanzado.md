# PRD 02 — Fase 2: historial avanzado

> PRD corto: alcance y decisiones ya tomadas. Se detalla al empezar la fase.

## Problema

En repos grandes hace falta encontrar commits, comparar puntos del historial, reescribirlo y ajustar qué se ve.

## Alcance

- **Find Widget** (Ctrl/Cmd+F): mensaje, fecha, autor, hash, ramas y tags; Enter / Shift+Enter; modo que abre el detalle de cada coincidencia. Ctrl/Cmd+H ir a HEAD.
- **Paleta de comandos** ([#9](https://github.com/fcohermoso/ramal/issues/9)).
- **Filtro de ramas múltiple** y patrones glob propios.
- **Comparación** de dos commits (Ctrl/Cmd+clic con el detalle abierto) y con los cambios sin confirmar, reutilizando la vista de diff ([ADR 0003](../adr/0003-visor-de-diff-con-el-componente-de-gpui-kit.md)).
- **Menú de fichero:** ver el fichero en esa revisión, diff con el fichero de trabajo, abrir, reset del fichero a esa revisión, copiar ruta absoluta/relativa.
- **Rebase** normal e interactivo y **Drop** ([#15](https://github.com/fcohermoso/ramal/issues/15)):
  - editor propio de la *lista del rebase* (pick, reword, squash, fixup, drop, edit, reordenar), con mensajes escritos antes de lanzar;
  - git guiado por el modo auxiliar `ramal --rebase-todo` como `GIT_SEQUENCE_EDITOR` / `GIT_EDITOR`;
  - rebase interactivo desactivado si el rango tiene merges; sin `exec`, `break`, `label`;
  - diálogo con Ignore Date (marcada) y Launch Interactive Rebase.
- **Operación en curso** (rebase, merge, cherry-pick, revert): barra con tipo, progreso, Continuar / Saltar / Abortar; detectada por el estado de `.git`; conflictos en la fila de cambios sin confirmar con Abrir en el editor, Abrir mergetool y Marcar resuelto; Continuar usa el mensaje original salvo "Editar mensaje". Merge y cherry-pick añaden Squash / No Commit / Record Origin.
- **Vista:** orden configurable (date, author-date, topo); ocultar tags, stashes, remotas y `origin/HEAD`; first parent; atenuar merges y no ancestros de HEAD; detalle anclado abajo como opción; lista además de árbol y carpetas compactadas; padres como enlaces; ↑/↓ y Ctrl/Cmd(+Shift)+↑/↓ en el detalle; tooltip de vértice; etiquetas local/remota combinadas.
- **Mensajes:** estado de firmas GPG/X.509, `.mailmap`, shortcodes gitmoji estándar, Markdown en línea, URLs clicables.

## Fuera de alcance

Editor de conflictos propio de 3 vías; `--rebase-merges`.
