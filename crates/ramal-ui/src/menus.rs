//! The application menus and the shortcuts (PRD story 53). macOS shows the
//! menus in its own bar; elsewhere the window has one over the tabs.

use gpui_kit::base::GlobalState;
use gpui_kit::*;

use ramal_core::settings::MessageSettings;

use crate::i18n::tr;
use crate::{
    About, CloseTab, NextStash, OpenFolder, OpenPreferences, OpenWebsite, PreviousStash, Quit,
    Refresh, ToggleGraphStyle, ToggleMarkdown, ToggleRemotes, ToggleShortcodes,
};

pub(crate) const WEBSITE: &str = "https://github.com/fcohermoso/ramal";

/// Whether the system shows the menus, so the window must not.
pub(crate) const SYSTEM_BAR: bool = cfg!(target_os = "macos");

/// The menus of this platform, with the default ticks.
pub fn menus() -> Vec<Menu> {
    menus_ticked(MessageSettings::default())
}

/// The menus of this platform: on macOS the preferences, "About" and "Quit"
/// go in the menu of the app. View ticks how messages show (PRD 02, stories
/// 46 and 47).
fn menus_ticked(messages: MessageSettings) -> Vec<Menu> {
    let preferences = || MenuItem::action(tr!("menu.preferences"), OpenPreferences);
    let about = || MenuItem::action(tr!("menu.about"), About);
    let quit = |label: SharedString| MenuItem::action(label, Quit);

    let mut file = vec![
        MenuItem::action(tr!("menu.open_folder"), OpenFolder),
        MenuItem::action(tr!("menu.close_tab"), CloseTab),
    ];
    let mut help = vec![MenuItem::action(tr!("menu.website"), OpenWebsite)];
    let mut all = Vec::new();
    if SYSTEM_BAR {
        all.push(Menu::new("Ramal").items([
            about(),
            MenuItem::separator(),
            preferences(),
            MenuItem::separator(),
            quit(tr!("menu.quit")),
        ]));
    } else {
        file.extend([
            MenuItem::separator(),
            preferences(),
            MenuItem::separator(),
            quit(tr!("menu.exit")),
        ]);
        help.push(about());
    }
    all.extend([
        Menu::new(tr!("menu.file")).items(file),
        Menu::new(tr!("menu.view")).items([
            MenuItem::action(tr!("menu.toggle_remotes"), ToggleRemotes),
            MenuItem::action(tr!("menu.toggle_graph_style"), ToggleGraphStyle),
            MenuItem::separator(),
            MenuItem::action(tr!("menu.toggle_shortcodes"), ToggleShortcodes)
                .checked(messages.shortcodes),
            MenuItem::action(tr!("menu.toggle_markdown"), ToggleMarkdown)
                .checked(messages.markdown),
        ]),
        Menu::new(tr!("menu.repository")).items([MenuItem::action(tr!("menu.refresh"), Refresh)]),
        Menu::new(tr!("menu.help")).items(help),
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
        // PRD 01, story 42.
        KeyBinding::new(key("cmd-s", "ctrl-s"), NextStash, None),
        KeyBinding::new(key("cmd-shift-s", "ctrl-shift-s"), PreviousStash, None),
    ]);
    tick(MessageSettings::default(), cx);
}

/// Sets the menus again with these ticks.
pub(crate) fn tick(messages: MessageSettings, cx: &mut App) {
    cx.set_menus(menus_ticked(messages));
    let owned = menus_ticked(messages)
        .into_iter()
        .map(Menu::owned)
        .collect();
    GlobalState::global_mut(cx).set_app_menus(owned);
}
