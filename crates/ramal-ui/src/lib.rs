//! gpui / GPUI Kit views of Ramal (ADR 0002). The logic that does not need
//! gpui lives in plain modules, tested without a window.

pub mod columns;
pub mod commands;
pub mod detail_layout;
pub mod diff_options;
mod diff_view;
pub mod file_tree;
mod file_view;
mod graph_paint;
pub mod graph_shapes;
pub mod i18n;
mod issue_linking;
pub mod labels;
mod menus;
pub mod message_text;
pub mod pager;
pub mod palette;
mod preferences;
mod rebase_editor;
mod repo_settings;
mod repo_view;
mod workspace;

rust_i18n::i18n!("locales", fallback = "en");

use std::path::PathBuf;

use gpui_kit::*;
use ramal_core::settings::SettingsFile;
use ramal_core::state::StateFile;

pub use diff_view::{DiffReview, DiffSource, DiffView, DiffViewEvent, ReviewShown};
pub use file_view::{FileTarget, FileView, FileViewEvent};
pub use rebase_editor::{RebaseEditor, RebaseEditorEvent};
pub use repo_settings::{RepoSettings, Section as RepoSettingsSection};
pub use repo_view::{DetailTarget, Remembered, RepoView, RepoViewEvent, ViewConfig};
pub use workspace::{UpdateChecker, UpdateInstaller, Workspace, WorkspaceConfig, window_bounds};

pub use commands::{
    About, CheckForUpdates, CloseTab, InstallUpdate, NextStash, NextTab, OpenCommandPalette,
    OpenFolder, OpenPreferences, OpenRepoSettings, OpenWebsite, OrderByAuthorDate,
    OrderByCommitDate, OrderTopologically, PreviousStash, PreviousTab, Quit, Refresh,
    ToggleFirstParent, ToggleGraphStyle, ToggleMarkdown, ToggleRemoteHead, ToggleRemotes,
    ToggleShortcodes, ToggleStashes, ToggleTags,
};
pub use menus::menus;

/// The shortcuts and menus of Ramal. Called once at startup (and by tests).
pub fn init(cx: &mut App) {
    menus::init(cx);
    rebase_editor::init(cx);
}

/// Opens the Ramal window: the tabs of the last session, plus `paths`.
/// `incoming` brings the paths that other `ramal` launches hand over
/// (single instance, story 4). `askpass` answers the questions of git
/// in the tab that started the action (PRD 01, "Credenciales").
pub fn run(
    paths: Vec<PathBuf>,
    incoming: async_channel::Receiver<Vec<PathBuf>>,
    askpass: Option<ramal_core::askpass::Askpass>,
) {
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
        if let Some(a) = askpass {
            use_askpass(a, cx);
        }

        cx.activate(true);
        cx.on_action(|_: &Quit, cx| cx.quit());
        // Without a configuration folder nothing is remembered: the state
        // goes to a file that is thrown away.
        let store =
            store.unwrap_or_else(|| StateFile::at(std::env::temp_dir().join("ramal-state.json")));
        // Before the first text, the menus included.
        let settings = SettingsFile::at(store.path().with_file_name("settings.toml"));
        i18n::set_language(settings.load().0.language);
        init(cx);
        let saved = store.load().window;
        let options = WindowOptions {
            window_bounds: Some(window_bounds(saved, cx)),
            ..Default::default()
        };
        let config = WorkspaceConfig {
            channel: ramal_core::channel::Channel::current(),
            // The releases only have an installer for Windows.
            updates: cfg!(windows).then(UpdateChecker::github),
            installer: cfg!(windows).then(UpdateInstaller::github).flatten(),
            ..Default::default()
        };
        let window = gpui_kit::open_window(options, cx, move |window, cx| {
            let ws = cx.new(|cx| {
                let mut ws = Workspace::new(store, config, window, cx);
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

/// Sends the questions of git to the tabs through `askpass`. Without it,
/// git asks with GCM's window or not at all.
pub fn use_askpass(askpass: ramal_core::askpass::Askpass, cx: &mut App) {
    cx.set_global(repo_view::AskpassGlobal(askpass));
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

/// The program git runs as its sequence editor, in place of Ramal itself
/// (`ramal --rebase-todo`, PRD 02 "Rebase y Drop"). For tests, whose own
/// binary is not Ramal.
pub fn use_rebase_todo_program(program: std::path::PathBuf, cx: &mut App) {
    cx.set_global(repo_view::RebaseTodoProgram(program));
}
