//! gpui / GPUI Kit views of Ramal (ADR 0002). The logic that does not need
//! gpui lives in plain modules, tested without a window.

pub mod columns;
pub mod detail_layout;
pub mod diff_options;
mod diff_view;
pub mod file_tree;
mod graph_paint;
pub mod graph_shapes;
pub mod labels;
pub mod pager;
mod repo_view;
mod workspace;

use std::path::PathBuf;

use gpui_kit::component::Theme;
use gpui_kit::*;
use ramal_core::state::StateFile;

pub use diff_view::{DiffSource, DiffView, DiffViewEvent};
pub use repo_view::{DetailTarget, Remembered, RepoView, RepoViewEvent, ViewConfig};
pub use workspace::{CloseTab, OpenFolder, Workspace, WorkspaceConfig, window_bounds};

actions!(ramal, [Quit, ToggleGraphStyle, Refresh]);

/// The key bindings of Ramal. Called once at startup (and by tests).
pub fn init(cx: &mut App) {
    let mac = cfg!(target_os = "macos");
    let key = |mac_key: &'static str, other: &'static str| if mac { mac_key } else { other };
    cx.bind_keys([
        KeyBinding::new(key("cmd-q", "ctrl-q"), Quit, None),
        KeyBinding::new(key("cmd-o", "ctrl-o"), OpenFolder, None),
        KeyBinding::new(key("cmd-w", "ctrl-w"), CloseTab, None),
        KeyBinding::new(key("cmd-r", "ctrl-r"), Refresh, None),
    ]);
}

/// Opens the Ramal window: the tabs of the last session, plus `paths`.
/// `incoming` brings the paths that other `ramal` launches hand over
/// (single instance, story 4).
pub fn run(paths: Vec<PathBuf>, incoming: async_channel::Receiver<Vec<PathBuf>>) {
    let store = ramal_core::state::StateFile::default_location();
    let app = gpui_kit::application().with_assets(gpui_kit::assets::Assets);
    // macOS: folders dropped on the Dock icon arrive as file URLs.
    let (url_tx, url_rx) = async_channel::unbounded::<Vec<PathBuf>>();
    app.on_open_urls(move |urls| {
        let paths: Vec<PathBuf> = urls
            .iter()
            .filter_map(|u| u.strip_prefix("file://"))
            .map(|p| PathBuf::from(percent_decode(p)))
            .collect();
        if !paths.is_empty() {
            let _ = url_tx.send_blocking(paths);
        }
    });
    app.run(move |cx| {
        gpui_kit::init(cx);
        Theme::sync_system_appearance(None, cx);
        cx.activate(true);
        cx.on_action(|_: &Quit, cx| cx.quit());
        init(cx);
        cx.set_menus([
            Menu::new("Ramal").items([MenuItem::action("Quit", Quit)]),
            Menu::new("File").items([
                MenuItem::action("Open folder…", OpenFolder),
                MenuItem::action("Close tab", CloseTab),
            ]),
            Menu::new("View").items([
                MenuItem::action("Refresh", Refresh),
                MenuItem::action("Graph style: rounded / angular", ToggleGraphStyle),
            ]),
        ]);
        // Without a configuration folder nothing is remembered: the state
        // goes to a file that is thrown away.
        let store =
            store.unwrap_or_else(|| StateFile::at(std::env::temp_dir().join("ramal-state.json")));
        let saved = store.load().window;
        let options = WindowOptions {
            window_bounds: Some(window_bounds(saved, cx)),
            ..Default::default()
        };
        let window = gpui_kit::open_window(options, cx, move |window, cx| {
            let ws = cx.new(|cx| {
                let mut ws = Workspace::new(store, WorkspaceConfig::default(), window, cx);
                if !paths.is_empty() {
                    ws.open_paths(paths, window, cx);
                }
                ws
            });
            for rx in [incoming, url_rx] {
                let ws = ws.downgrade();
                window
                    .spawn(cx, async move |cx| {
                        while let Ok(paths) = rx.recv().await {
                            let alive = cx.update(|window, cx| {
                                window.activate_window();
                                ws.update(cx, |ws, cx| ws.open_paths(paths, window, cx))
                                    .is_ok()
                            });
                            if !matches!(alive, Ok(true)) {
                                break;
                            }
                        }
                    })
                    .detach();
            }
            ws
        });
        window.detach();
    });
}

/// `%20` and friends in a file URL.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(b) = s
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(b);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
