//! The application menus and the shortcuts (PRD story 53). macOS shows the
//! menus in its own bar; elsewhere the window has one over the tabs.

use gpui_kit::base::GlobalState;
use gpui_kit::*;

use crate::i18n::tr;
use crate::{
    About, CloseTab, NextStash, OpenFolder, OpenPreferences, OpenWebsite, OrderByAuthorDate,
    OrderByCommitDate, OrderTopologically, PreviousStash, Quit, Refresh, ToggleFirstParent,
    ToggleGraphStyle, ToggleRemoteHead, ToggleRemotes, ToggleStashes, ToggleTags,
};
use ramal_core::LogOrder;

pub(crate) const WEBSITE: &str = "https://github.com/fcohermoso/ramal";

/// Whether the system shows the menus, so the window must not.
pub(crate) const SYSTEM_BAR: bool = cfg!(target_os = "macos");

/// What View shows ticked: the options of what the active tab loads
/// (PRD 02, stories 18-23).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewChecks {
    pub remotes: bool,
    pub tags: bool,
    pub stashes: bool,
    pub remote_head: bool,
    pub order: LogOrder,
    pub first_parent: bool,
}

impl Default for ViewChecks {
    fn default() -> Self {
        Self {
            remotes: true,
            tags: true,
            stashes: true,
            remote_head: true,
            order: LogOrder::Date,
            first_parent: false,
        }
    }
}

/// The menus of this platform: on macOS the preferences, "About" and "Quit"
/// go in the menu of the app.
pub fn menus() -> Vec<Menu> {
    menus_with(ViewChecks::default())
}

/// The menus, with View ticked as `v` says.
pub fn menus_with(v: ViewChecks) -> Vec<Menu> {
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
            MenuItem::action(tr!("menu.toggle_remotes"), ToggleRemotes).checked(v.remotes),
            MenuItem::action(tr!("menu.toggle_tags"), ToggleTags).checked(v.tags),
            MenuItem::action(tr!("menu.toggle_stashes"), ToggleStashes).checked(v.stashes),
            MenuItem::action(tr!("menu.toggle_remote_head"), ToggleRemoteHead)
                .checked(v.remote_head),
            MenuItem::separator(),
            MenuItem::submenu(
                Menu::new(tr!("menu.order")).items([
                    MenuItem::action(tr!("menu.order_date"), OrderByCommitDate)
                        .checked(v.order == LogOrder::Date),
                    MenuItem::action(tr!("menu.order_author_date"), OrderByAuthorDate)
                        .checked(v.order == LogOrder::AuthorDate),
                    MenuItem::action(tr!("menu.order_topo"), OrderTopologically)
                        .checked(v.order == LogOrder::Topo),
                ]),
            ),
            MenuItem::action(tr!("menu.first_parent"), ToggleFirstParent).checked(v.first_parent),
            MenuItem::separator(),
            MenuItem::action(tr!("menu.toggle_graph_style"), ToggleGraphStyle),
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
    cx.set_menus(menus());
    GlobalState::global_mut(cx).set_app_menus(menus().into_iter().map(Menu::owned).collect());
}

/// Ticks View for the active tab. The menus are built again only when
/// what they tick changed.
pub(crate) fn set_view_checks(v: ViewChecks, cx: &mut App) {
    if cx.try_global::<Checked>().is_some_and(|c| c.0 == v) {
        return;
    }
    cx.set_global(Checked(v));
    cx.set_menus(menus_with(v));
    GlobalState::global_mut(cx).set_app_menus(menus_with(v).into_iter().map(Menu::owned).collect());
}

struct Checked(ViewChecks);

impl Global for Checked {}
