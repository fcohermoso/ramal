# ramal
Visor de historial git (grafo de commits) de escritorio en Rust para Windows y macOS

## Documentación

- **Spec:** [PRD del MVP](docs/prd/00-mvp.md) y PRDs de las fases [1](docs/prd/01-sincronizar-y-stash.md), [2](docs/prd/02-historial-avanzado.md), [3](docs/prd/03-revision-de-codigo.md) y [4](docs/prd/04-configuracion-e-integraciones.md).
- **Decisiones:** [ADRs](docs/adr/) y [glosario](GLOSSARY.md).
- **Investigaciones:** [docs/research/](docs/research/), con el [catálogo de funciones](docs/research/catalogo-funciones.md) como referencia de paridad.
- **Pruebas:** [lista de prueba manual](docs/prueba-manual.md).
- **Planificación:** [mapa en GitHub Issues](https://github.com/fcohermoso/ramal/issues/1).

## Instalar

Los instaladores no están firmados. Se descargan de los artefactos del workflow [Instaladores](https://github.com/fcohermoso/ramal/actions/workflows/instaladores.yml). Ramal necesita git ≥ 2.31 instalado.

- **Windows 10 22H2 u 11 (x64):** `ramal_…_x64-setup.exe`, sin permisos de administrador. Si SmartScreen avisa: "Más información" y "Ejecutar de todas formas".
- **macOS 13 o posterior (Apple Silicon):** abre el `.dmg` y arrastra Ramal a Aplicaciones. Como no está notarizada, macOS bloquea la primera apertura: `xattr -dr com.apple.quarantine /Applications/Ramal.app`, o Ajustes del Sistema > Privacidad y seguridad > "Abrir igualmente".

## Desarrollo

Workspace de Rust (versión fijada en `rust-toolchain.toml`); hace falta git ≥ 2.31 en el `PATH` para los tests.

- `crates/ramal-git`: localiza git, lanza sus órdenes y parsea su salida.
- `crates/ramal-graph`: layout del grafo fila a fila ([ADR 0001](docs/adr/0001-layout-del-grafo-por-filas-estables.md)); el port de neo-git-graph solo vive en sus tests, como oráculo.
- `crates/ramal-core`: sesión de cada repo e historial por columnas ([ADR 0004](docs/adr/0004-nucleo-sin-gpui-e-historial-por-columnas.md)).
- `crates/ramal-ui`: ventanas y vistas con GPUI Kit, y los textos en inglés y en español (`locales/`).
- `crates/ramal`: el ejecutable, su icono y la configuración de los instaladores.
- `crates/ramal-test-support`: `TestRepo` y el generador de historiales con `git fast-import`.
- `crates/ramal-bench`: tiempos y memoria del modelo sobre un repo generado.

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
cargo run --release -p ramal-bench                      # 100k commits generados
cargo run --release -p ramal-bench -- --repo <ruta>     # un repo propio
```

Los instaladores se generan con [cargo-packager](https://github.com/crabnebula-dev/cargo-packager), cada uno en su sistema, y quedan en `target/packager`:

```sh
cargo install cargo-packager --version 0.11.8 --locked
cargo packager --release -p ramal
```

Los snapshots de `insta` se revisan a mano: `INSTA_UPDATE=always cargo test` reescribe los `.snap` y `git diff` muestra los cambios.
