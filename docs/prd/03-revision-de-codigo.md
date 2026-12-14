# PRD 03 — Fase 3: revisión de código

> PRD corto: alcance y decisiones ya tomadas. Se detalla al empezar la fase.

## Problema

Al revisar un commit o una comparación con muchos ficheros es fácil perder la cuenta de qué se ha mirado ya.

## Alcance

- *Revisión de código* local sobre un commit o una comparación (no sobre cambios sin confirmar): botón para empezar/terminar; los ficheros pendientes en negrita; se marcan al ver su diff o con "Mark as Reviewed / Not Reviewed"; indicador del último fichero visto.
- Comandos para terminar todas, terminar una o retomar una revisión.
- Las anotaciones por fichero se apoyan en el componente `Diff` de la vista de diff ([ADR 0003](../adr/0003-visor-de-diff-con-el-componente-de-gpui-kit.md)).

## Decisiones ya tomadas

- 100 % local, sin red. Se guarda en `state.json` por repo (clave: ruta canónica) y por id de revisión (commit o par de commits); caduca a los 90 días sin actividad ([#14](https://github.com/fcohermoso/ramal/issues/14)).
