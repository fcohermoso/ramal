//! The red strip of a failed action (story 40 of the MVP; PRD 01, story
//! 30): a network failure that Ramal recognises starts with a clear
//! message and a button that does what helps (Retry, Pull, Fetch, Push…,
//! Stash…), with git's output folded under "Details". A changed host is
//! never offered to accept. Anything else shows git's output, as in the
//! MVP.

use ramal_git::{Action, ActionError, NetworkFailure};

use super::actions::Ask;
use super::*;
use crate::i18n::tr;

/// The action that failed, and what Ramal makes of it.
pub(super) struct Failed {
    actions: Vec<Action>,
    failure: Option<NetworkFailure>,
    /// The remote, when git's output names no host.
    remote: String,
    /// "Details" is unfolded.
    details: bool,
}

/// What the button of the strip does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Remedy {
    Retry,
    Pull,
    Fetch,
    Push,
    Stash,
}

impl Remedy {
    fn of(f: &NetworkFailure) -> Option<Self> {
        match f {
            NetworkFailure::Auth { .. } | NetworkFailure::Offline { .. } => Some(Self::Retry),
            NetworkFailure::NonFastForward => Some(Self::Pull),
            NetworkFailure::StaleLease => Some(Self::Fetch),
            NetworkFailure::UpstreamGone => Some(Self::Push),
            NetworkFailure::LocalChanges => Some(Self::Stash),
            NetworkFailure::SshKey { .. }
            | NetworkFailure::HostChanged { .. }
            | NetworkFailure::Tls { .. }
            | NetworkFailure::RemoteRejected { .. } => None,
        }
    }

    fn label(self) -> SharedString {
        match self {
            Self::Retry => tr!("net_error.retry"),
            Self::Pull => tr!("sync.pull"),
            Self::Fetch => tr!("fetch.button"),
            Self::Push => tr!("net_error.push"),
            Self::Stash => tr!("net_error.stash"),
        }
    }
}

impl RepoView {
    /// Notes the actions that failed, to explain them and to retry them.
    /// Only a write that talked to a remote is explained (a pull included).
    pub(super) fn note_failure(&mut self, actions: Vec<Action>, e: &ActionError) {
        let remote = actions
            .iter()
            .find_map(Action::remote)
            .unwrap_or_default()
            .to_string();
        let failure = actions
            .iter()
            .any(|a| a.network().is_some())
            .then(|| NetworkFailure::classify(&e.output))
            .flatten();
        self.failed = Some(Failed {
            actions,
            failure,
            remote,
            details: false,
        });
    }

    /// What Ramal made of the last failure, if it recognised it.
    pub fn network_failure(&self) -> Option<&NetworkFailure> {
        self.failed.as_ref()?.failure.as_ref()
    }

    fn remedy(&mut self, remedy: Remedy, window: &mut Window, cx: &mut Context<Self>) {
        match remedy {
            Remedy::Retry => {
                if let Some(f) = &self.failed {
                    let actions = f.actions.clone();
                    self.run_all(actions, cx);
                }
            }
            Remedy::Pull => self.pull(cx),
            Remedy::Fetch => self.fetch_all(cx),
            Remedy::Push => {
                if let Some(branch) = self.current_branch() {
                    self.open_dialog(Ask::PushBranch { branch }, window, cx);
                }
            }
            Remedy::Stash => self.open_dialog(Ask::StashChanges, window, cx),
        }
    }

    /// The message Ramal gives for `f`, and a hint under it.
    fn failure_text(&self, f: &NetworkFailure) -> (SharedString, Option<SharedString>) {
        let remote = self.failed.as_ref().map_or("", |f| f.remote.as_str());
        let host = f.host().unwrap_or(remote);
        match f {
            NetworkFailure::Auth { .. } => (tr!("net_error.auth", host = host), None),
            NetworkFailure::SshKey { .. } => (
                tr!("net_error.ssh_key", host = host),
                Some(tr!("net_error.ssh_key_hint")),
            ),
            NetworkFailure::HostChanged { .. } => (
                tr!("net_error.host_changed", host = host),
                Some(tr!("net_error.host_changed_hint")),
            ),
            NetworkFailure::Offline { .. } => (tr!("net_error.offline", host = host), None),
            NetworkFailure::Tls { .. } => (tr!("net_error.tls", host = host), None),
            NetworkFailure::NonFastForward => (tr!("net_error.non_fast_forward"), None),
            NetworkFailure::StaleLease => (tr!("net_error.stale_lease"), None),
            NetworkFailure::RemoteRejected { lines } => (lines.join("\n").into(), None),
            NetworkFailure::UpstreamGone => (tr!("net_error.upstream_gone"), None),
            NetworkFailure::LocalChanges => (tr!("net_error.local_changes"), None),
        }
    }

    /// The red strip of the action that failed.
    pub(super) fn render_action_error(
        &self,
        e: &ActionError,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let failure = self.network_failure();
        let details = failure.is_none() || self.failed.as_ref().is_some_and(|f| f.details);
        let close = Button::new("action-error-close")
            .xsmall()
            .ghost()
            .label("×")
            .on_click(cx.listener(|this, _, _, cx| {
                this.action_error = None;
                this.action_note = None;
                this.failed = None;
                cx.notify();
            }));
        let head = match failure {
            // As in the MVP: the command, and git's output under it.
            None => h_flex()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .font_family("monospace")
                        .text_color(theme.danger)
                        .child(e.command.clone()),
                )
                .child(close),
            Some(f) => {
                let (message, hint) = self.failure_text(f);
                let remedy = Remedy::of(f);
                let unfolded = self.failed.as_ref().is_some_and(|f| f.details);
                v_flex()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                div()
                                    .id("action-error-message")
                                    .test_support()
                                    .flex_1()
                                    .whitespace_normal()
                                    .text_color(theme.danger)
                                    .child(message),
                            )
                            .children(remedy.map(|r| {
                                Button::new("action-error-remedy")
                                    .xsmall()
                                    .primary()
                                    .label(r.label())
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.remedy(r, window, cx)
                                    }))
                            }))
                            .child(
                                Button::new("action-error-details")
                                    .xsmall()
                                    .ghost()
                                    .label(if unfolded {
                                        tr!("net_error.hide_details")
                                    } else {
                                        tr!("net_error.details")
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(f) = &mut this.failed {
                                            f.details = !f.details;
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(close),
                    )
                    .children(hint.map(|h| {
                        div()
                            .id("action-error-hint")
                            .test_support()
                            .text_sm()
                            .child(h)
                    }))
            }
        };
        v_flex()
            .id("action-error")
            .test_support()
            .w_full()
            .max_h(px(240.))
            .px_4()
            .py_2()
            .gap_1()
            .bg(theme.danger.opacity(0.12))
            .border_b_1()
            .border_color(theme.danger)
            .child(head)
            .when(details && failure.is_some(), |d| {
                d.child(
                    div()
                        .font_family("monospace")
                        .text_sm()
                        .text_color(theme.danger)
                        .child(e.command.clone()),
                )
            })
            .children(
                self.action_note
                    .clone()
                    .map(|note| div().id("action-note").test_support().text_sm().child(note)),
            )
            .when(details, |d| {
                d.child(
                    div()
                        .id("action-error-output")
                        .test_support()
                        .overflow_y_scroll()
                        .font_family("monospace")
                        .text_xs()
                        .whitespace_normal()
                        .child(e.output.clone()),
                )
            })
            .into_any_element()
    }
}
