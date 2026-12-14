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

use std::path::Path;

use gpui_kit::component::Theme;
use gpui_kit::*;
use ramal_git::{Git, Repo};

pub use diff_view::{DiffSource, DiffView, DiffViewEvent};
pub use repo_view::{DetailTarget, RepoView, ViewConfig};

actions!(ramal, [Quit, ToggleGraphStyle]);

/// Opens a window with the graph of the repo that contains `path`.
pub fn run(path: &Path) {
    let repo = Git::locate(None).and_then(|git| Repo::open(&git, path));
    let title = match &repo {
        Ok(r) => format!(
            "{} — Ramal",
            r.root().file_name().map_or_else(
                || r.root().display().to_string(),
                |n| n.to_string_lossy().into_owned()
            )
        ),
        Err(_) => "Ramal".to_string(),
    };
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            Theme::sync_system_appearance(None, cx);
            cx.activate(true);
            cx.on_action(|_: &Quit, cx| cx.quit());
            let quit = if cfg!(target_os = "macos") {
                "cmd-q"
            } else {
                "ctrl-q"
            };
            cx.bind_keys([KeyBinding::new(quit, Quit, None)]);
            cx.set_menus([
                Menu::new("Ramal").items([MenuItem::action("Quit", Quit)]),
                Menu::new("View").items([MenuItem::action(
                    "Graph style: rounded / angular",
                    ToggleGraphStyle,
                )]),
            ]);
            let bounds = Bounds::centered(None, size(px(1200.), px(800.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, move |window, cx| {
                window.set_window_title(&title);
                cx.new(|cx| RepoView::new(repo, ViewConfig::default(), window, cx))
            })
            .detach();
        });
}
