//! The application menus and the shortcuts (PRD story 53). macOS shows the
//! menus in its own bar; elsewhere the window has one over the tabs.

use gpui_kit::base::GlobalState;
use gpui_kit::*;

use crate::{
    About, CloseTab, OpenFolder, OpenPreferences, OpenWebsite, Quit, Refresh, ToggleGraphStyle,
    ToggleRemotes,
};

pub(crate) const WEBSITE: &str = "https://github.com/fcohermoso/ramal";

/// Whether the system shows the menus, so the window must not.
pub(crate) const SYSTEM_BAR: bool = cfg!(target_os = "macos");

/// The menus of this platform: on macOS the preferences, "About" and "Quit"
/// go in the menu of the app.
pub fn menus() -> Vec<Menu> {
    let preferences = || MenuItem::action("Preferences…", OpenPreferences);
    let about = || MenuItem::action("About Ramal", About);
    let quit = |label: &'static str| MenuItem::action(label, Quit);

    let mut file = vec![
        MenuItem::action("Open Folder…", OpenFolder),
        MenuItem::action("Close Tab", CloseTab),
    ];
    let mut help = vec![MenuItem::action("Ramal on GitHub", OpenWebsite)];
    let mut all = Vec::new();
    if SYSTEM_BAR {
        all.push(Menu::new("Ramal").items([
            about(),
            MenuItem::separator(),
            preferences(),
            MenuItem::separator(),
            quit("Quit Ramal"),
        ]));
    } else {
        file.extend([
            MenuItem::separator(),
            preferences(),
            MenuItem::separator(),
            quit("Exit"),
        ]);
        help.push(about());
    }
    all.extend([
        Menu::new("File").items(file),
        Menu::new("View").items([
            MenuItem::action("Show or Hide Remote Branches", ToggleRemotes),
            MenuItem::action("Graph Style: Rounded or Angular", ToggleGraphStyle),
        ]),
        Menu::new("Repository").items([MenuItem::action("Refresh", Refresh)]),
        Menu::new("Help").items(help),
    ]);
    all
}

/// The shortcuts and the menus, which show them.
pub(crate) fn init(cx: &mut App) {
    let key = |mac: &'static str, other: &'static str| if SYSTEM_BAR { mac } else { other };
    cx.bind_keys([
        KeyBinding::new(key("cmd-q", "ctrl-q"), Quit, None),
        KeyBinding::new(key("cmd-o", "ctrl-o"), OpenFolder, None),
        KeyBinding::new(key("cmd-w", "ctrl-w"), CloseTab, None),
        KeyBinding::new(key("cmd-r", "ctrl-r"), Refresh, None),
        KeyBinding::new(key("cmd-,", "ctrl-,"), OpenPreferences, None),
    ]);
    cx.set_menus(menus());
    GlobalState::global_mut(cx).set_app_menus(menus().into_iter().map(Menu::owned).collect());
}
