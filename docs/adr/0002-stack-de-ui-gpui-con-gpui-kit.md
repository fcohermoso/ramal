# La UI de Ramal se hace con gpui a través de GPUI Kit, no con Tauri

Los dos finalistas (gpui + GPUI Kit y Tauri 2 + Preact) se prototiparon con el mismo núcleo y el mismo caso: CPython, 175.008 commits, grafo con filas estables y detalle de commit. Los dos cumplen el presupuesto de abrir en menos de 1 s si el repo tiene commit-graph (≈ 450 ms gpui, ≈ 620 ms Tauri), y ninguno perdió frames en el scroll scriptado. Al probarlos a mano en Windows, **gpui dio más sensación de fluidez**, y eso decide. Además todo queda en Rust, sin un protocolo IPC entre núcleo y UI, con la mitad de memoria (325 MB frente a 670 MB, de los que ≈ 360 MB son de WebView2) y un único proceso.

Se usa **GPUI Kit** (crate `gpui-kit`, versión fijada exacta) y no `gpui` a secas, por sus componentes: paneles redimensionables, botones, temas claro/oscuro, menús y listas virtualizadas. Se acepta que GPUI Kit 0.13 no depende de `gpui` 0.3.0 de crates.io, sino de instantáneas de Zed publicadas por Longbridge (`gpui-pre`). Ramal queda atado a su ritmo de publicación; por eso las versiones se fijan y se actualizan solo a propósito.

## Considered Options

- **Tauri 2 + Preact:** binario más pequeño (8,8 MB frente a 22 MB), bundler, firma y auto-update integrados, y el ecosistema web para i18n y accesibilidad. Pesa a su favor, pero no compensa la menor fluidez percibida, el doble de memoria, dos toolchains y un protocolo IPC que diseñar.
- **gpui sin GPUI Kit:** menos dependencia de un tercero, pero obliga a construir a mano todos los controles.

## Consequences

- **macOS es condición de revisión:** el prototipo no se ha probado aún en macOS. Si allí gpui va peor que Tauri en fluidez o nitidez, esta decisión se reabre.
- Lo que Tauri daba hecho hay que resolverlo aparte: empaquetado y firma con `cargo-packager` (ya previsto en [Empaquetado y firma](https://github.com/fcohermoso/ramal/issues/6)), auto-update (fase posterior), i18n con crates de Rust (GPUI Kit ya usa `rust-i18n`) y accesibilidad con AccessKit.
- No hay IPC: el núcleo git y el layout del grafo comparten tipos con la UI.

Ver [Prototipo del stack de UI](https://github.com/fcohermoso/ramal/issues/7) y la rama `prototype/stack-ui`.
