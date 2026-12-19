//! Fetch (PRD 01, stories 10-14): the Fetch button of the tab's bar with
//! its menu (one remote, Prune, Prune tags, the periodic fetch), and the
//! *fetch periódico*, which never uses the action strip: only an icon
//! next to the button says that it runs or why it stopped.

use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::DropdownButton;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::{Icon, IconName};
use ramal_core::state::FetchChoices;
use ramal_git::{Action, ActionError, CancelToken};

use super::*;
use crate::i18n::tr;

/// How often the periodic fetch runs (story 12).
pub const PERIODIC_FETCH_EVERY: Duration = Duration::from_secs(5 * 60);

/// How often the view looks whether the periodic fetch is due.
const PERIODIC_CHECK: Duration = Duration::from_secs(10);

/// The periodic fetch of a tab.
#[derive(Default)]
pub(super) struct Periodic {
    /// When the remotes were last fetched, or a turn skipped, on the clock
    /// of the executor. `None` until the first check.
    last: Option<Instant>,
    /// The fetch that runs.
    running: Option<CancelToken>,
    /// Why the last one failed: none runs until a manual fetch succeeds
    /// (story 14).
    failed: Option<SharedString>,
    /// It failed for want of credentials, which it may not ask for.
    needs_credentials: bool,
}

impl RepoView {
    /// Prune, Prune tags and the periodic fetch of this repo.
    pub fn fetch_choices(&self) -> FetchChoices {
        self.fetch
    }

    /// Whether the window has the focus: the periodic fetch only runs then.
    pub fn set_window_focused(&mut self, focused: bool) {
        self.window_focused = focused;
    }

    /// Whether a periodic fetch runs.
    pub fn is_fetching_periodically(&self) -> bool {
        self.periodic.running.is_some()
    }

    /// Why the periodic fetch stopped, until a manual fetch succeeds.
    pub fn periodic_fetch_failure(&self) -> Option<&SharedString> {
        self.periodic.failed.as_ref()
    }

    /// Whether the periodic fetch stopped for want of credentials, which
    /// it may not ask for (story 14).
    pub fn periodic_fetch_needs_credentials(&self) -> bool {
        self.periodic.failed.is_some() && self.periodic.needs_credentials
    }

    /// One `fetch --atomic` per remote, in order: git refuses `--atomic`
    /// with `--all` as soon as there are two.
    fn fetch_actions(&self, remotes: &[String], prune: bool) -> Vec<Action> {
        remotes
            .iter()
            .map(|remote| Action::Fetch {
                remote: remote.clone(),
                prune,
                prune_tags: prune && self.fetch.prune_tags,
            })
            .collect()
    }

    /// The Fetch button: every remote, without a dialog (story 10).
    pub fn fetch_all(&mut self, cx: &mut Context<Self>) {
        if self.is_busy() || self.remotes.is_empty() {
            return;
        }
        let actions = self.fetch_actions(&self.remotes, self.fetch.prune);
        self.run_all(actions, cx);
    }

    /// "Fetch from <remote>" of the menu (story 11).
    pub fn fetch_from(&mut self, remote: String, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        let actions = self.fetch_actions(&[remote], self.fetch.prune);
        self.run_all(actions, cx);
    }

    /// Changes the fetch options of this repo, which are remembered.
    pub fn set_fetch_choices(&mut self, f: impl FnOnce(&mut FetchChoices), cx: &mut Context<Self>) {
        let before = self.fetch;
        f(&mut self.fetch);
        if self.fetch != before {
            cx.emit(RepoViewEvent::Fetch(self.fetch));
            cx.notify();
        }
    }

    /// Looks every little while whether the periodic fetch is due.
    pub(super) fn start_periodic_fetch(&mut self, cx: &mut Context<Self>) {
        self.periodic.last = Some(cx.background_executor().now());
        self._tasks.push(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(PERIODIC_CHECK).await;
                if this.update(cx, |v, cx| v.periodic_tick(cx)).is_err() {
                    break;
                }
            }
        }));
    }

    /// Starts the periodic fetch if it is due: in the tab on screen with
    /// the window focused, on for this repo and not stopped by a failure.
    /// If another action runs, this turn is skipped (story 13).
    fn periodic_tick(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let last = *self.periodic.last.get_or_insert(now);
        let due = now.saturating_duration_since(last) >= PERIODIC_FETCH_EVERY;
        if !due
            || !self.fetch.periodic
            || !self.active
            || !self.window_focused
            || self.periodic.failed.is_some()
            || self.periodic.running.is_some()
            || self.remotes.is_empty()
        {
            return;
        }
        self.periodic.last = Some(now);
        if self.is_busy() {
            return;
        }
        let Some(q) = &self.actions else { return };
        // It never prunes: what goes away is the user's to decide.
        let actions = self.fetch_actions(&self.remotes, false);
        let (tx, rx) = async_channel::bounded(1);
        let Ok(token) = q.start_background(actions, move |r| {
            let _ = tx.send_blocking(r);
        }) else {
            return;
        };
        self.periodic.running = Some(token);
        self._tasks.push(cx.spawn(async move |this, cx| {
            if let Ok(r) = rx.recv().await {
                let _ = this.update(cx, |v, cx| v.periodic_done(r, cx));
            }
        }));
        cx.notify();
    }

    fn periodic_done(&mut self, result: Result<String, ActionError>, cx: &mut Context<Self>) {
        self.periodic.running = None;
        match result {
            // The watcher was muted: refresh if the refs changed.
            Ok(_) => self.check_for_changes(cx),
            // It yielded to the user, whose action refreshes.
            Err(e) if e.cancelled => {}
            // Its askpass cancels every question (story 14).
            Err(e) => {
                self.periodic.needs_credentials =
                    ramal_git::NetworkFailure::needs_credentials(&e.output);
                self.periodic.failed = Some(failure_reason(&e.output));
            }
        }
        cx.notify();
    }

    /// A write of the user ended well: if it fetched, the periodic fetch
    /// starts counting again, and resumes if a failure had stopped it.
    pub(super) fn fetched(&mut self, actions: &[Action], cx: &mut Context<Self>) {
        if actions.iter().any(|a| matches!(a, Action::Fetch { .. })) {
            self.periodic.failed = None;
            self.periodic.last = Some(cx.background_executor().now());
        }
    }

    /// Stops the periodic fetch that runs, if any.
    pub(super) fn cancel_periodic_fetch(&self) {
        if let Some(t) = &self.periodic.running {
            t.cancel();
        }
    }

    /// The Fetch button with its menu, and the icon of the periodic fetch.
    pub(super) fn render_fetch(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let no_remotes = self.remotes.is_empty();
        let hint = if no_remotes {
            tr!("fetch.no_remotes")
        } else {
            tr!("fetch.hint")
        };
        let view = cx.entity().downgrade();
        let icon = if let Some(reason) = &self.periodic.failed {
            let text = if self.periodic.needs_credentials {
                tr!("credentials.periodic")
            } else {
                tr!("fetch.periodic_failed", reason = reason)
            };
            Some(
                div()
                    .id("periodic-fetch-failed")
                    .test_support()
                    .tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
                    .child(
                        Icon::new(IconName::TriangleAlert)
                            .small()
                            .text_color(theme.warning),
                    ),
            )
        } else if self.periodic.running.is_some() {
            Some(
                div()
                    .id("periodic-fetch-running")
                    .test_support()
                    .tooltip(|window, cx| {
                        Tooltip::new(tr!("fetch.periodic_running")).build(window, cx)
                    })
                    .child(
                        Icon::new(IconName::RefreshCw)
                            .small()
                            .text_color(theme.muted_foreground),
                    ),
            )
        } else {
            None
        };
        h_flex()
            .flex_none()
            .gap_2()
            .children(icon)
            .child(
                div().id("fetch").test_support().child(
                    DropdownButton::new("fetch-split")
                        .small()
                        .button(
                            Button::new("fetch-all")
                                .small()
                                .label(tr!("fetch.button"))
                                .tooltip(hint)
                                .disabled(self.is_busy() || no_remotes)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.command(crate::commands::Command::Fetch, window, cx)
                                })),
                        )
                        .menu_accessibility_label(tr!("fetch.menu"))
                        .dropdown_menu(move |menu, _, cx| {
                            let Some(v) = view.upgrade() else { return menu };
                            let v = v.read(cx);
                            let state = (v.remotes.clone(), v.fetch, v.is_busy());
                            fetch_menu(menu, state, view.clone())
                        }),
                ),
            )
            .into_any_element()
    }
}

/// The menu next to Fetch (story 11).
fn fetch_menu(
    menu: PopupMenu,
    (remotes, choices, busy): (Vec<String>, FetchChoices, bool),
    view: WeakEntity<RepoView>,
) -> PopupMenu {
    let set = |f: fn(&mut FetchChoices)| {
        let view = view.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            let _ = view.update(cx, |v, cx| v.set_fetch_choices(f, cx));
        }
    };
    let menu = remotes.into_iter().fold(menu, |menu, remote| {
        let view = view.clone();
        menu.item(
            PopupMenuItem::new(tr!("fetch.remote", remote = remote))
                .disabled(busy)
                .on_click(move |_, _, cx| {
                    let remote = remote.clone();
                    let _ = view.update(cx, |v, cx| v.fetch_from(remote, cx));
                }),
        )
    });
    menu.separator()
        .item(
            PopupMenuItem::new(tr!("fetch.prune"))
                .checked(choices.prune)
                .on_click(set(|c| c.prune = !c.prune)),
        )
        .item(
            // Git only prunes tags along with Prune.
            PopupMenuItem::new(tr!("fetch.prune_tags"))
                .checked(choices.prune_tags)
                .disabled(!choices.prune)
                .on_click(set(|c| c.prune_tags = !c.prune_tags)),
        )
        .separator()
        .item(
            PopupMenuItem::new(tr!("fetch.periodic"))
                .checked(choices.periodic)
                .on_click(set(|c| c.periodic = !c.periodic)),
        )
}

/// What the icon says of a failed periodic fetch: the first error of git,
/// or else its last line.
fn failure_reason(output: &str) -> SharedString {
    let lines = || output.lines().map(str::trim).filter(|l| !l.is_empty());
    lines()
        .find(|l| l.starts_with("fatal:") || l.starts_with("error:"))
        .or_else(|| lines().next_back())
        .unwrap_or_default()
        .to_string()
        .into()
}

#[cfg(test)]
mod tests {
    use super::failure_reason;

    #[test]
    fn the_reason_of_a_failure_is_the_first_error_of_git() {
        let out = "From x\nremote: hi\nfatal: could not read from remote\nerror: other\n";
        assert_eq!(failure_reason(out), "fatal: could not read from remote");
        assert_eq!(failure_reason("something odd\n\n"), "something odd");
        assert_eq!(failure_reason(""), "");
    }
}
