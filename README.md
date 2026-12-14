# ramal
Visor de historial git (grafo de commits) de escritorio en Rust para Windows y macOS

## Documentación

- **Spec:** [PRD del MVP](docs/prd/00-mvp.md) y PRDs de las fases [1](docs/prd/01-sincronizar-y-stash.md), [2](docs/prd/02-historial-avanzado.md), [3](docs/prd/03-revision-de-codigo.md) y [4](docs/prd/04-configuracion-e-integraciones.md).
- **Decisiones:** [ADRs](docs/adr/) y [glosario](GLOSSARY.md).
- **Investigaciones:** [docs/research/](docs/research/), con el [catálogo de funciones](docs/research/catalogo-funciones.md) como referencia de paridad.
- **Pruebas:** [lista de prueba manual](docs/prueba-manual.md).
- **Planificación:** [mapa en GitHub Issues](https://github.com/fcohermoso/ramal/issues/1).

## Desarrollo

Workspace de Rust (versión fijada en `rust-toolchain.toml`); hace falta git ≥ 2.31 en el `PATH` para los tests.

- `crates/ramal-git`: localiza git, lanza sus órdenes y parsea su salida.
- `crates/ramal-graph`: layout del grafo fila a fila ([ADR 0001](docs/adr/0001-layout-del-grafo-por-filas-estables.md)); el port de neo-git-graph solo vive en sus tests, como oráculo.
- `crates/ramal-core`: sesión de cada repo e historial por columnas ([ADR 0004](docs/adr/0004-nucleo-sin-gpui-e-historial-por-columnas.md)).
- `crates/ramal-ui` y `crates/ramal`: esqueletos hasta el corte 2.
- `crates/ramal-test-support`: `TestRepo` y el generador de historiales con `git fast-import`.
- `crates/ramal-bench`: tiempos y memoria del modelo sobre un repo generado.

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
cargo run --release -p ramal-bench                      # 100k commits generados
cargo run --release -p ramal-bench -- --repo <ruta>     # un repo propio
```

Los snapshots de `insta` se revisan a mano: `INSTA_UPDATE=always cargo test` reescribe los `.snap` y `git diff` muestra los cambios.
