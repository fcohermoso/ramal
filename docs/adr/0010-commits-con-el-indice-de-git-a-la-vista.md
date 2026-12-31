# Ramal crea commits, con el índice de git a la vista

Hasta la v0.6, Ramal es un visor y gestor del historial: actúa sobre commits que ya existen, pero para crear uno hay que ir a la terminal o al editor. En la Fase 6 pasa a ser también la herramienta con la que se hace commit, desde un *panel de cambios* a la izquierda del grafo. Es una ampliación deliberada del producto, no una función más del grafo.

El panel enseña el índice de git tal como es: los grupos **Staged**, **Changes** y **Untracked**, además de los ficheros en conflicto. Un fichero cambiado después de su stage sale en Staged y en Changes a la vez. Lo que entra en el commit es siempre lo que está staged, sin excepciones implícitas. Ramal no guarda ninguna selección propia.

## Considered Options

- **Solo ver los cambios:** es lo que se pidió al principio y lo que entrega el primer corte. Se descartó como final porque obliga a salir de Ramal justo después de revisar los cambios.
- **Una lista con casillas, como GitHub Desktop:** es más simple de entender, pero esconde el índice. Ramal convive con la terminal y con editores que hacen stage por su cuenta: tendría que ignorar ese stage o pisarlo.
- **Stage por bloques y líneas en esta fase:** el visor de diff es de solo lectura ([ADR 0003](0003-visor-de-diff-con-el-componente-de-gpui-kit.md)), y haría falta selección de líneas y construir parches parciales. Se deja para otra fase. Los grupos por índice ya lo admiten, y las casillas por fichero no.
- **Hacer commit de todo cuando no hay nada staged, como puede hacer VS Code:** mete en el commit cambios que nadie eligió. Ramal pregunta, y ofrece el commit vacío o hacer stage de todo de forma explícita.

## Consequences

- El usuario tiene que conocer el índice. A cambio, lo que ve en Ramal coincide siempre con `git status`.
- La interfaz en español usa los términos de git en inglés (*commit*, *staged*, *untracked*, *discard*, *amend*), también en los textos anteriores a esta fase.
- El diff contra HEAD de la fila de cambios sin commit ya no basta: hacen falta otros dos, el de HEAD con el índice y el del índice con el disco.
- Ramal puede ahora perder trabajo que git no guarda en ningún sitio. Por eso discard siempre pide confirmación y manda los untracked a la papelera.
- Hacer amend de un commit publicado se permite con aviso, pero Ramal no fuerza un push por su cuenta.
