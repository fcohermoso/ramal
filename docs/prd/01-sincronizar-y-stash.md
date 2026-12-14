# PRD 01 — Fase 1: sincronizar y stash

> PRD corto: alcance y decisiones ya tomadas. Se detalla (historias exhaustivas y cortes) al empezar la fase. Parte del [PRD del MVP](00-mvp.md).

## Problema

Con el MVP, Ramal solo trabaja en local: para traer o publicar cambios y para guardar trabajo a medias hay que salir a la terminal.

## Alcance

- **Fetch** desde la barra de la pestaña, con prune y prune tags opcionales.
- **Fetch periódico** ([#13](https://github.com/fcohermoso/ramal/issues/13)): solo con la ventana enfocada y en la pestaña activa; cada 5 min por defecto, desactivable por repo; `git fetch --all` (prune si está activado para el manual); nunca pide credenciales (`GIT_TERMINAL_PROMPT=0`); si falla, icono discreto y pausa hasta un fetch manual correcto.
- **Pull** into current branch (`--no-ff`, squash).
- **Push** de rama (varios remotos, Set Upstream, Normal / Force With Lease / Force) y de tag eligiendo remoto(s).
- **Borrar rama remota** (y desde Delete Branch, "también en el remoto"); **Fetch into local branch** (Force Fetch); checkout de remota con nombre existente ("checkout y pull").
- **Stashes en el grafo** ([#11](https://github.com/fcohermoso/ramal/issues/11)): vértice cuadrado en un carril corto propio desde su commit base, solo la arista al base, etiqueta `stash@{n}` con su mensaje, fila por la fecha del stash. Menú: Apply / Pop (Reinstate Index), Drop, Create Branch from Stash, Copy Name / Hash.
- **Menú de cambios sin confirmar:** Stash… (mensaje, Include Untracked marcado), Reset (Mixed / Hard), Clean untracked (con directorios).
- **Operación en curso** para pull con conflictos (misma barra que en la fase 2).

## Decisiones ya tomadas

- Credenciales: solo los credential helpers de git; Ramal no guarda nada ([#14](https://github.com/fcohermoso/ramal/issues/14)).
- Cada diálogo recuerda su última elección; atajos fijos.

## Pendiente al detallar

- Cómo se muestra el progreso de push/fetch largos y su cancelación.
- Atajos Ctrl/Cmd+S / Shift+S para navegar stashes (catálogo §5).
