//! The application menus and the shortcuts (PRD story 53). macOS shows the
//! menus in its own bar; elsewhere the window has one over the tabs.

use gpui_kit::base::GlobalState;
use gpui_kit::*;

use ramal_core::settings::{DetailPosition, MessageSettings, Presentation};

use crate::commands::{
    DetailBottom, DetailInline, Find, GoToChild, GoToHead, GoToOtherChild, GoToParent,
    GoToSecondParent, NextPendingFile, PreviousPendingFile, SelectNextRow, SelectPreviousRow,
    ToggleCombineLabels, ToggleDimMerges, ToggleDimNotHead, ToggleReviewedAndNext,
};
use crate::i18n::tr;
use crate::{
    About, CheckForUpdates, CloseTab, NextStash, NextTab, OpenCommandPalette, OpenFolder,
    OpenPreferences, OpenRepoSettings, OpenWebsite, OrderByAuthorDate, OrderByCommitDate,
    OrderTopologically, PreviousStash, PreviousTab, Quit, Refresh, ToggleFirstParent,
    ToggleGraphStyle, ToggleMarkdown, ToggleRemoteHead, ToggleRemotes, ToggleShortcodes,
    ToggleStashes, ToggleTags,
};
use ramal_core::LogOrder;

pub(crate) const WEBSITE: &str = "https://github.com/fcohermoso/ramal";

/// Whether the system shows the menus, so the window must not.
pub(crate) const SYSTEM_BAR: bool = cfg!(target_os = "macos");

/// The key context of a tab with its graph: where the arrows move the
/// selection (PRD 02, story 34).
pub(crate) const GRAPH: &str = "RepoGraph";

/// The key context of the diff view: where the keys of the code review
/// move (PRD 03, story 10). The editor of the rebase list has its own, so
/// its Alt+↑ and Alt+↓ move its lines.
pub(crate) const DIFF: &str = "DiffView";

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

/// The menus of this platform, with the default ticks.
pub fn menus() -> Vec<Menu> {
    menus_with(
        ViewChecks::default(),
        MessageSettings::default(),
        Presentation::default(),
        false,
    )
}

/// The menus of this platform: on macOS the preferences, "About" and "Quit"
/// go in the menu of the app. View ticks what the active tab loads (`v`)
/// and how messages and the graph show (PRD 02, stories 27-32, 46 and 47).
/// "Check for Updates" is only in a copy that updates itself (PRD 05).
pub fn menus_with(
    v: ViewChecks,
    messages: MessageSettings,
    p: Presentation,
    updates: bool,
) -> Vec<Menu> {
    let preferences = || MenuItem::action(tr!("menu.preferences"), OpenPreferences);
    let about = || MenuItem::action(tr!("menu.about"), About);
    let quit = |label: SharedString| MenuItem::action(label, Quit);

    let mut file = vec![
        MenuItem::action(tr!("menu.open_folder"), OpenFolder),
        MenuItem::action(tr!("menu.close_tab"), CloseTab),
    ];
    let mut help = vec![MenuItem::action(tr!("menu.website"), OpenWebsite)];
    if updates {
        help.push(MenuItem::action(tr!("updates.check"), CheckForUpdates));
    }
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
            MenuItem::action(tr!("palette.open"), OpenCommandPalette),
            MenuItem::action(tr!("find.open"), Find),
            MenuItem::action(tr!("find.go_to_head"), GoToHead),
            MenuItem::separator(),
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
            MenuItem::action(tr!("menu.dim_merges"), ToggleDimMerges).checked(p.dim_merges),
            MenuItem::action(tr!("menu.dim_not_head"), ToggleDimNotHead).checked(p.dim_not_head),
            MenuItem::action(tr!("menu.combine_labels"), ToggleCombineLabels)
                .checked(p.combine_labels),
            MenuItem::submenu(
                Menu::new(tr!("menu.detail")).items([
                    MenuItem::action(tr!("menu.detail_inline"), DetailInline)
                        .checked(p.detail == DetailPosition::Inline),
                    MenuItem::action(tr!("menu.detail_bottom"), DetailBottom)
                        .checked(p.detail == DetailPosition::Bottom),
                ]),
            ),
            MenuItem::separator(),
            MenuItem::action(tr!("menu.toggle_shortcodes"), ToggleShortcodes)
                .checked(messages.shortcodes),
            MenuItem::action(tr!("menu.toggle_markdown"), ToggleMarkdown)
                .checked(messages.markdown),
        ]),
        Menu::new(tr!("menu.repository")).items([
            MenuItem::action(tr!("menu.refresh"), Refresh),
            MenuItem::separator(),
            MenuItem::action(tr!("menu.repo_settings"), OpenRepoSettings),
        ]),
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
        // With the detail open (PRD 02, story 34); only in a tab, so the
        // fields of a dialog keep their arrows.
        KeyBinding::new("up", SelectPreviousRow, Some(GRAPH)),
        KeyBinding::new("down", SelectNextRow, Some(GRAPH)),
        KeyBinding::new(key("cmd-up", "ctrl-up"), GoToChild, Some(GRAPH)),
        KeyBinding::new(key("cmd-down", "ctrl-down"), GoToParent, Some(GRAPH)),
        KeyBinding::new(
            key("cmd-shift-up", "ctrl-shift-up"),
            GoToOtherChild,
            Some(GRAPH),
        ),
        KeyBinding::new(
            key("cmd-shift-down", "ctrl-shift-down"),
            GoToSecondParent,
            Some(GRAPH),
        ),
        // PRD 02, stories 1 and 8. On macOS Cmd+H is the system's.
        KeyBinding::new(key("cmd-f", "ctrl-f"), Find, None),
        KeyBinding::new(key("cmd-shift-h", "ctrl-h"), GoToHead, None),
        // PRD 02, stories 9 and 10.
        KeyBinding::new(key("cmd-shift-p", "ctrl-shift-p"), OpenCommandPalette, None),
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, None),
        // The code review in the diff view (PRD 03, story 10).
        KeyBinding::new("alt-r", ToggleReviewedAndNext, Some(DIFF)),
        KeyBinding::new("alt-down", NextPendingFile, Some(DIFF)),
        KeyBinding::new("alt-up", PreviousPendingFile, Some(DIFF)),
    ]);
    tick(MessageSettings::default(), Presentation::default(), cx);
}

/// What View shows ticked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Ticks {
    view: ViewChecks,
    messages: MessageSettings,
    presentation: Presentation,
    updates: bool,
}

impl Global for Ticks {}

/// Sets the menus again with these ticks, only when they changed.
fn set_ticks(t: Ticks, cx: &mut App) {
    if cx.try_global::<Ticks>() == Some(&t) {
        return;
    }
    cx.set_global(t);
    cx.set_menus(menus_with(t.view, t.messages, t.presentation, t.updates));
    let owned = menus_with(t.view, t.messages, t.presentation, t.updates)
        .into_iter()
        .map(Menu::owned)
        .collect();
    GlobalState::global_mut(cx).set_app_menus(owned);
}

fn ticks(cx: &App) -> Ticks {
    cx.try_global::<Ticks>().copied().unwrap_or_default()
}

/// Ticks how messages and the graph show, from the settings.
pub(crate) fn tick(messages: MessageSettings, presentation: Presentation, cx: &mut App) {
    set_ticks(
        Ticks {
            messages,
            presentation,
            ..ticks(cx)
        },
        cx,
    );
}

/// Ticks View for the active tab.
pub(crate) fn set_view_checks(view: ViewChecks, cx: &mut App) {
    set_ticks(Ticks { view, ..ticks(cx) }, cx);
}

/// Whether Help offers "Check for Updates" (PRD 05, story 15).
pub(crate) fn set_updates(updates: bool, cx: &mut App) {
    set_ticks(
        Ticks {
            updates,
            ..ticks(cx)
        },
        cx,
    );
}
