# PRD 04 — Fase 4: configuración del repo e integraciones

> PRD corto: alcance y decisiones ya tomadas. Se detalla al empezar la fase.

## Problema

Configurar remotos e identidad, y saltar de un commit o una rama a su issue o a crear un PR, obliga hoy a salir de Ramal.

## Alcance

- **Panel de ajustes del repo:** nombre visible, ramas al cargar, casillas de remotas, stashes, tags, reflogs y first parent; `user.name`/`user.email` (local o global); remotos (añadir con fetch/push URL y fetch inmediato, editar, borrar, fetch con prune, prune).
- **Enlazado de issues:** regex con grupos + URL con `$1..$n`, por repo o global; propuesta automática a partir de los mensajes cargados; enlaces en el detalle (Open / Copy URL) y "View Issue" en el menú de rama.
- **Creación de PRs:** asistente (proveedor GitHub, GitLab, Bitbucket o propio; remotos origen/destino; host, owner/repo, project id de GitLab, rama destino) que abre en el navegador la URL de *nuevo PR* con plantillas `$1..$8`.
- **Configuración compartida:** `.ramal.toml` en la raíz del repo, commiteable; se lee siempre y se escribe solo con "Exportar configuración del repo"; si no existe, se lee `.vscode/vscode-git-graph.json` por compatibilidad (solo el formato de datos). Prioridad: ajuste local del repo > `.ramal.toml` > global ([#14](https://github.com/fcohermoso/ramal/issues/14)).

## Decisiones ya tomadas

- Las integraciones solo construyen URLs: sin API, sin tokens, sin autenticación ([#2](https://github.com/fcohermoso/ramal/issues/2), [#14](https://github.com/fcohermoso/ramal/issues/14)).
