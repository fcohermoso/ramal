//! The action strip of a tab while a write runs (PRD 01, stories 1-9): for
//! a network action, its phase, percent, bar and Cancel; the warning of a
//! cancelled push; and what the window asks before closing a tab.

use gpui_kit::base::Disableable as _;
use gpui_kit::component::progress::Progress as ProgressBar;
use ramal_core::ActionEvent;
use ramal_git::{Action, CancelToken, Network, Progress};

use super::*;
use crate::i18n::tr;

/// Before git reports anything, how long until the strip says that a
/// credentials window may be waiting (story 2).
pub(super) const CREDENTIALS_HINT_AFTER: Duration = Duration::from_secs(5);

/// The write that runs in this tab.
pub(super) struct Running {
    pub actions: Vec<Action>,
    /// The index of the action that runs.
    pub current: usize,
    /// The last update of the network action that runs.
    pub progress: Option<Progress>,
    /// When the current action started.
    pub started: Instant,
    pub cancel: CancelToken,
}

impl Running {
    pub fn new(actions: Vec<Action>, cancel: CancelToken) -> Self {
        Self {
            actions,
            current: 0,
            progress: None,
            started: Instant::now(),
            cancel,
        }
    }

    pub fn action(&self) -> Option<&Action> {
        self.actions.get(self.current)
    }

    /// The command line of the action that runs.
    pub fn command(&self) -> String {
        self.action().map(Action::command_line).unwrap_or_default()
    }

    /// Takes an event of the queue; true when the strip changes.
    pub fn apply(&mut self, e: ActionEvent) -> bool {
        match e {
            ActionEvent::Started(i) => {
                self.current = i;
                self.progress = None;
                self.started = Instant::now();
                true
            }
            ActionEvent::Progress(p) => {
                let changed = self.progress.as_ref() != Some(&p);
                self.progress = Some(p);
                changed
            }
        }
    }

    /// Whether the action that runs can be cancelled (only network ones).
    pub fn cancellable(&self) -> bool {
        self.action().and_then(Action::network).is_some() && !self.cancel.is_cancelled()
    }

    /// Closing the tab asks first while a push or a pull runs; a fetch is
    /// simply cancelled (story 7).
    pub fn close_needs_confirmation(&self) -> bool {
        let rest = &self.actions[self.current.min(self.actions.len())..];
        let push = rest.iter().any(|a| a.network() == Some(Network::Push));
        // A pull is a fetch and then a merge.
        let pull = rest.iter().any(|a| a.network() == Some(Network::Fetch))
            && rest.iter().any(|a| a.network().is_none());
        // Also once the fetch of a pull is done: its merge still runs.
        push || pull || self.merging()
    }

    /// Whether it has a push or a fetch still to end.
    pub fn on_the_network(&self) -> bool {
        let rest = &self.actions[self.current.min(self.actions.len())..];
        rest.iter().any(|a| a.network().is_some())
    }

    /// The merge of a pull, once its fetch is done: it cannot be cancelled
    /// and the strip says "Merging…" (story 3).
    pub fn merging(&self) -> bool {
        self.action().is_some_and(|a| a.network().is_none())
            && self.actions[..self.current.min(self.actions.len())]
                .iter()
                .any(|a| a.network() == Some(Network::Fetch))
    }

    /// Whether the action that runs is a push: cancelled, its result is
    /// unknown (story 4).
    pub fn is_push(&self) -> bool {
        self.action().and_then(Action::network) == Some(Network::Push)
    }
}

/// The phase as the user reads it: translated when Ramal knows it, as git
/// says it otherwise (story 1).
pub fn phase_text(p: &Progress) -> SharedString {
    let key = match p.phase.as_str() {
        "Enumerating objects" => Some("network.phase.enumerating"),
        "Counting objects" => Some("network.phase.counting"),
        "Compressing objects" => Some("network.phase.compressing"),
        "Writing objects" => Some("network.phase.writing"),
        "Receiving objects" => Some("network.phase.receiving"),
        "Resolving deltas" => Some("network.phase.resolving"),
        "Unpacking objects" => Some("network.phase.unpacking"),
        "Checking objects" => Some("network.phase.checking_objects"),
        "Checking connectivity" => Some("network.phase.checking_connectivity"),
        "Updating files" => Some("network.phase.updating_files"),
        _ => None,
    };
    let phase: SharedString = key.map_or_else(|| p.phase.clone().into(), |k| tr!(k));
    if p.remote {
        tr!("network.remote_phase", phase = phase)
    } else {
        phase
    }
}

impl RepoView {
    /// Whether closing this tab must ask first (story 7).
    pub fn close_needs_confirmation(&self) -> bool {
        self.running
            .as_ref()
            .is_some_and(Running::close_needs_confirmation)
    }

    /// Whether a push, a pull or a fetch of the user runs; the periodic
    /// fetch does not count.
    pub fn runs_network_action(&self) -> bool {
        let running = self.running.as_ref();
        running.is_some_and(|r| r.on_the_network() || r.merging())
    }

    /// Cancels the network action that runs, if any, and the periodic
    /// fetch.
    pub fn cancel_action(&mut self, cx: &mut Context<Self>) {
        self.cancel_periodic_fetch();
        if let Some(r) = &self.running {
            r.cancel.cancel();
            cx.notify();
        }
    }

    /// The warning that a push was cancelled, shown until closed (story 4).
    pub fn push_cancelled(&self) -> bool {
        self.push_cancelled
    }

    /// Redraws once the credentials hint is due.
    pub(super) fn schedule_credentials_hint(&mut self, cx: &mut Context<Self>) {
        self._tasks.push(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(CREDENTIALS_HINT_AFTER).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        }));
    }

    /// The strip of a network action that runs.
    pub(super) fn render_network(&self, r: &Running, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let remote = r
            .action()
            .and_then(Action::remote)
            .unwrap_or_default()
            .to_string();
        let (text, percent) = match &r.progress {
            _ if r.merging() => (tr!("network.merging"), None),
            Some(p) => (phase_text(p), p.percent),
            None => (tr!("network.connecting", remote = remote), None),
        };
        let hint =
            !r.merging() && r.progress.is_none() && r.started.elapsed() >= CREDENTIALS_HINT_AFTER;
        let command: SharedString = r.command().into();
        let cancelling = r.cancel.is_cancelled();
        h_flex()
            .id("action-running")
            .test_support()
            .w_full()
            .px_4()
            .py_1()
            .gap_3()
            .bg(theme.secondary)
            .text_sm()
            .tooltip(move |window, cx| Tooltip::new(command.clone()).build(window, cx))
            .child(
                div()
                    .id("action-phase")
                    .test_support()
                    .flex_none()
                    .child(text),
            )
            .children(percent.map(|n| {
                div()
                    .id("action-percent")
                    .test_support()
                    .flex_none()
                    .child(format!("{n} %"))
            }))
            .child(
                div().w(px(220.)).flex_none().child(
                    ProgressBar::new("action-progress")
                        .loading(percent.is_none())
                        .value(f32::from(percent.unwrap_or(0))),
                ),
            )
            .when(hint, |d| {
                d.child(
                    div()
                        .id("action-credentials-hint")
                        .test_support()
                        .text_color(theme.muted_foreground)
                        .child(tr!("network.credentials_hint")),
                )
            })
            .child(div().flex_1())
            .child(
                Button::new("action-cancel")
                    .xsmall()
                    .label(tr!("common.cancel"))
                    .disabled(cancelling || !r.cancellable())
                    .on_click(cx.listener(|this, _, _, cx| this.cancel_action(cx))),
            )
            .into_any_element()
    }

    /// The amber warning of a cancelled push (story 4).
    pub(super) fn render_push_cancelled(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.push_cancelled {
            return None;
        }
        let theme = cx.theme().clone();
        Some(
            h_flex()
                .id("push-cancelled")
                .test_support()
                .w_full()
                .px_4()
                .py_1()
                .gap_2()
                .text_sm()
                .bg(theme.warning.opacity(0.15))
                .border_b_1()
                .border_color(theme.warning)
                .child(div().flex_1().child(tr!("network.push_cancelled")))
                .child(
                    Button::new("push-cancelled-close")
                        .xsmall()
                        .ghost()
                        .label("×")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.push_cancelled = false;
                            cx.notify();
                        })),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, ActionEvent, CancelToken, Progress, Running, phase_text};
    use crate::i18n::tr;
    use ramal_git::PullFf;

    fn progress(phase: &str, remote: bool) -> Progress {
        Progress {
            remote,
            phase: phase.into(),
            percent: Some(50),
            current: 1,
            total: Some(2),
            done: false,
        }
    }

    #[test]
    fn known_phases_are_translated_and_the_others_shown_as_git_says() {
        assert_eq!(
            phase_text(&progress("Receiving objects", false)),
            tr!("network.phase.receiving")
        );
        let resolving = tr!("network.phase.resolving");
        assert_eq!(
            phase_text(&progress("Resolving deltas", true)),
            tr!("network.remote_phase", phase = resolving)
        );
        assert_eq!(phase_text(&progress("Frobnicating", false)), "Frobnicating");
    }

    #[test]
    fn the_merge_of_a_pull_cannot_be_cancelled_and_closing_asks_first() {
        let pull = vec![
            Action::FetchUpstream {
                remote: "origin".into(),
                branch: "main".into(),
                tracking: "refs/remotes/origin/main".into(),
            },
            Action::MergeUpstream {
                upstream: "origin/main".into(),
                ff: PullFf::Default,
            },
        ];
        let mut r = Running::new(pull, CancelToken::new());
        assert!(r.cancellable() && !r.merging() && !r.is_push());
        assert!(r.close_needs_confirmation());
        r.apply(ActionEvent::Started(1));
        assert!(r.merging());
        assert!(!r.cancellable(), "the merge is not cancelled half-way");
        assert!(r.close_needs_confirmation());

        // A merge on its own is not a pull.
        let merge = vec![Action::Merge {
            rev: "topic".into(),
            no_ff: false,
            no_commit: false,
        }];
        assert!(!Running::new(merge, CancelToken::new()).merging());
    }
}
