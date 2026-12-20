# La revisión de código guarda los ficheros revisados y no marca nada al hacer scroll

La *revisión de código* del Git Graph original ([investigación](../research/revision-en-git-graph.md)) guarda solo los ficheros pendientes y da un fichero por revisado cuando se abre su diff. Ramal no puede copiarlo tal cual, por dos motivos:
- su *vista de diff* enseña todos los ficheros en un solo scroll (ADR 0003), así que no hay un momento en que se abra el diff de un solo fichero;
- el `Diff` de GPUI Kit 1.0.0 solo dice cuál es el fichero de arriba del todo, y nunca informa de los binarios, de los plegados ni de los últimos ficheros cortos ([investigación](../research/diff-para-revision.md)).

Por eso:
- **Lo que marca un fichero como revisado son actos explícitos:** la casilla "Revisado" de su cabecera en la vista de diff, que además lo pliega; pulsarlo en el detalle o en la lista de la vista de diff; "Ver el fichero en esta revisión"; "Abrir"; y "Marcar como revisado". **Hacer scroll no marca nada.**
- **El modelo vive en `ramal-core::review`, sin gpui.** Se guarda en `state.json`, dentro del `RepoState` de cada repo.
- **Se guardan los ficheros revisados, no los pendientes.** Los pendientes se calculan como los ficheros del diff menos los revisados, y el total se guarda para poder decir "3 de 12" sin leer git.
- **Cada revisión se identifica así:**
  - un commit o un stash, por su hash completo;
  - una comparación, por el par de hashes sin orden, de modo que A→B, B→A y ⇄ son la misma revisión.

  Cada fichero se identifica por su ruta en el lado nuevo de cuando se empezó la revisión.

## Considered Options

- **Guardar los pendientes, como el original:** empezar escribe la lista entera, que en un commit con miles de ficheros es un `state.json` grande en cada escritura. Con los revisados, el estado crece solo a medida que se revisa.
- **Marcar el fichero que queda arriba al hacer scroll:** es aproximado. Dejaría ficheros sin marcar que sí se han visto, y marcaría otros que solo han pasado por pantalla.
- **Un id con sentido, en el que ⇄ es otra revisión:** dos revisiones para el mismo cambio, y una lista de pendientes que se pierde al invertir la comparación.

## Consequences

- Una revisión sobrevive a cambios en la lista de ficheros: lo revisado que ya no está en el diff se ignora y lo nuevo sale como pendiente. Un commit no cambia, así que esto solo importa si cambia la detección de renombrados.
- Al invertir una comparación, la ruta de cada fichero renombrado se busca en el lado que era el nuevo al empezar, no en el que se ve ahora.
- Las revisiones de un stash borrado o de un commit que ya no existe se quedan hasta que se terminan a mano o caducan a los 90 días.
