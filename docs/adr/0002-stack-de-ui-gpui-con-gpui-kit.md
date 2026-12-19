# La UI de Ramal se hace con gpui a través de GPUI Kit, no con Tauri

Los dos finalistas (gpui + GPUI Kit y Tauri 2 + Preact) se prototiparon con el mismo núcleo y el mismo caso: CPython, 175.008 commits, grafo con filas estables y detalle de commit. Los dos cumplen el presupuesto de abrir en menos de 1 s si el repo tiene commit-graph (≈ 450 ms gpui, ≈ 620 ms Tauri), y ninguno perdió frames en el scroll scriptado. Al probarlos a mano en Windows, **gpui dio más sensación de fluidez**, y eso decide. Además todo queda en Rust, sin un protocolo IPC entre núcleo y UI, con la mitad de memoria (325 MB frente a 670 MB, de los que ≈ 360 MB son de WebView2) y un único proceso.

Se usa **GPUI Kit** (crate `gpui-kit`, versión fijada exacta) y no `gpui` a secas, por sus componentes: paneles redimensionables, botones, temas claro/oscuro, menús y listas virtualizadas. GPUI Kit va en la 1.0.x desde el 14-12-2026; el prototipo usó la 0.13. Desde la 1.0.0, su motor por defecto es el `gpui` 0.3.0 oficial de crates.io. La feature conserva el nombre `gpui-pre`, pero ya no trae instantáneas de Zed publicadas por Longbridge ([componentes-gpui-kit](../research/componentes-gpui-kit.md)). Se descarta `gpui-fast`, la bifurcación de Longbridge, salvo que una medición lo justifique. Ramal queda atado al ritmo de publicación de GPUI Kit; por eso las versiones se fijan y se actualizan solo a propósito.

## Considered Options

- **Tauri 2 + Preact:** binario más pequeño (8,8 MB frente a 22 MB), bundler, firma y auto-update integrados, y el ecosistema web para i18n y accesibilidad. Pesa a su favor, pero no compensa la menor fluidez percibida, el doble de memoria, dos toolchains y un protocolo IPC que diseñar.
- **gpui sin GPUI Kit:** menos dependencia de un tercero, pero obliga a construir a mano todos los controles.

## Consequences

- **macOS es condición de revisión:** el prototipo no se ha probado aún en macOS. Si allí gpui va peor que Tauri en fluidez o nitidez, esta decisión se reabre.
- Lo que Tauri daba hecho hay que resolverlo aparte: empaquetado y firma con `cargo-packager` (ya previsto en [Empaquetado y firma](https://github.com/fcohermoso/ramal/issues/6)), auto-update (fase posterior), i18n con crates de Rust (GPUI Kit ya usa `rust-i18n`) y accesibilidad con AccessKit.
- No hay IPC: el núcleo git y el layout del grafo comparten tipos con la UI.
- **Política de versiones** ([Política de versiones de gpui y GPUI Kit](https://github.com/fcohermoso/ramal/issues/17)): versión exacta de GPUI Kit, `Cargo.lock` y `rust-toolchain.toml` en el repo; se actualiza al empezar cada fase, por una corrección necesaria o si se queda más de 3 meses atrás, en una rama propia que pasa CI en Windows y macOS, `ramal-bench` y una prueba manual. El núcleo (git, modelo, layout, ajustes, refresco) no depende de gpui. Si Longbridge deja de publicar 3 meses o rompe algo sin arreglo: seguir con la última versión, luego bifurcar GPUI Kit y, en último caso, componentes propios sobre `gpui`.

Ver [Prototipo del stack de UI](https://github.com/fcohermoso/ramal/issues/7) y la rama `prototype/stack-ui`.
