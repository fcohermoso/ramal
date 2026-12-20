# El rebase interactivo lleva los mensajes ya escritos con `commit-tree`

El rebase interactivo de Ramal se edita en su propio editor de la *lista del rebase*, y los mensajes nuevos (reword, squash) se escriben ahí antes de lanzar. La [#15](https://github.com/fcohermoso/ramal/issues/15) preveía entregárselos a git cuando los pidiera, con `ramal` como `GIT_EDITOR`. La [investigación](../research/rebase-guiado.md) mostró que esa vía es frágil:
- El número de veces que git abre el editor depende de los conflictos. Tras cada parada vuelve a pedir un mensaje, y dos veces si la parada cae a mitad de un grupo con squash.
- La única forma de saber para qué commit es cada mensaje es leer `rebase-merge/done`.
- Si el editor falla, el reword se pierde sin aviso.
- Las líneas que empiezan por `#` se pierden por el `strip`.

Por eso, **antes de lanzar, Ramal crea con `git commit-tree` un commit con el mensaje nuevo** (mismo árbol, padre, autor y fecha de autor) para cada reword y para la cabeza de cada grupo con squash. **La lista que recibe git solo lleva `pick`, `fixup`, `edit` y `drop`**: el reword pasa a ser `pick <nuevo>`, y el grupo pasa a ser `pick <nuevo>` seguido de `fixup` para el resto. `ramal --rebase-todo` solo actúa como `GIT_SEQUENCE_EDITOR`, y todas las órdenes del rebase llevan `GIT_EDITOR=:`, así que git nunca pide un mensaje durante el rebase.

## Considered Options

- **Mensajes por `GIT_EDITOR`** (#15): sin objetos extra, pero con los problemas de arriba.
- **`fixup -C`** (git ≥ 2.32): resolvería los grupos, pero no los reword, y sube la versión mínima de 2.31.
- **`git rebase --onto` para Drop:** no necesita editor, pero aplana los merges sin avisar. Drop usa la misma vía interactiva, con un solo `drop`.

## Consequences

- El mensaje se conserva literal, también con líneas `#`, y el autor y la fecha originales se mantienen. Funciona con git 2.31.
- Si se aborta, quedan objetos sueltos que `gc` borra a su plazo. `rewritten-list` y `post-rewrite` apuntan de cada commit a su copia intermedia.
- "Continuar con otro mensaje…" sigue necesitando `GIT_EDITOR`, con el modo `ramal --rebase-todo --message <fichero>`, porque el commit lo hace git al continuar. Es la única llamada a `GIT_EDITOR` de todo el rebase.
- La ruta de `ramal.exe` va entre comillas simples de shell (`'\''` para el apóstrofo), porque git la ejecuta con `sh -c` y una `\` sin comillas se pierde.
