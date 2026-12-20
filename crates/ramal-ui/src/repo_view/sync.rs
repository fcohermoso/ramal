//! Pull and Push in the tab bar (PRD 01, stories 15-19): the buttons with
//! their counters ↓n ↑n, why they are disabled, and the pushes that Push
//! Branch… makes.

use gpui_kit::base::Disableable as _;
use ramal_git::{Action, PullFf, PushMode, SyncState};

use super::actions::Ask;
use super::*;
use crate::i18n::tr;

/// The modes of Push Branch…, in the order the dialog lists them, and the
/// keys of their texts. The first, Normal, is where it always starts
/// (story 47).
pub(super) const PUSH_MODES: [&str; 3] = [
    "dialog.push_branch.normal",
    "dialog.push_branch.lease",
    "dialog.push_branch.force",
];

/// Whether a button can be pressed, and what its tooltip says.
struct ButtonState {
    enabled: bool,
    tooltip: SharedString,
}

impl RepoView {
    /// The upstreams, counters and `pull.ff`, as last read.
    pub fn sync_state(&self) -> Option<&SyncState> {
        self.sync.as_ref()
    }

    /// Pull of the current branch: fetch of its upstream, which can be
    /// cancelled, and then merge (story 16). Waits for the operation in
    /// progress (story 35).
    pub fn pull(&mut self, cx: &mut Context<Self>) {
        if !self.pull_state().enabled {
            return;
        }
        if let Some(actions) = self.sync.as_ref().and_then(SyncState::pull) {
            self.run_all(actions, cx);
        }
    }

    /// Push of the current branch to its upstream; without one, the dialog
    /// asks where (story 17).
    pub fn push(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.push_state().enabled {
            return;
        }
        let Some(sync) = &self.sync else { return };
        match (sync.push(), sync.branch.clone()) {
            (Some(action), _) => self.run(action, cx),
            (None, Some(branch)) => self.open_dialog(Ask::PushBranch { branch }, window, cx),
            (None, None) => {}
        }
    }

    fn pull_state(&self) -> ButtonState {
        let off = |tooltip| ButtonState {
            enabled: false,
            tooltip,
        };
        let Some(sync) = &self.sync else {
            return off(tr!("common.loading"));
        };
        let Some(branch) = sync.branch.as_deref() else {
            return off(tr!("sync.detached"));
        };
        let Some(up) = sync.upstream() else {
            return off(tr!("sync.no_upstream"));
        };
        if let Some(kind) = self.blocked() {
            return off(crate::commands::Blocked::Operation(kind).reason());
        }
        let upstream = up.name();
        let tooltip = match sync.pull_ff {
            PullFf::Default | PullFf::FastForward => {
                tr!(
                    "sync.pull_hint.default",
                    upstream = upstream,
                    branch = branch
                )
            }
            PullFf::Only => tr!("sync.pull_hint.only", upstream = upstream, branch = branch),
            PullFf::NoFf => tr!("sync.pull_hint.no_ff", upstream = upstream, branch = branch),
        };
        ButtonState {
            enabled: !self.is_busy(),
            tooltip,
        }
    }

    fn push_state(&self) -> ButtonState {
        let off = |tooltip| ButtonState {
            enabled: false,
            tooltip,
        };
        let Some(sync) = &self.sync else {
            return off(tr!("common.loading"));
        };
        let Some(branch) = sync.branch.as_deref() else {
            return off(tr!("sync.detached"));
        };
        let tooltip = match sync.upstream() {
            Some(up) => tr!("sync.push_hint", branch = branch, upstream = up.name()),
            None if self.remotes.is_empty() => return off(tr!("sync.no_remotes")),
            None => tr!("sync.push_choose", branch = branch),
        };
        ButtonState {
            enabled: !self.is_busy(),
            tooltip,
        }
    }

    /// The pushes of Push Branch…: one per remote ticked, in order. Set
    /// Upstream goes with the first only, so the branch ends up following
    /// that one.
    pub(super) fn push_branch_actions(
        &self,
        branch: &str,
        remotes: &[String],
        set_upstream: bool,
        mode: usize,
    ) -> Vec<Action> {
        let sync = self.sync.clone().unwrap_or_default();
        remotes
            .iter()
            .enumerate()
            .map(|(i, remote)| {
                // To its upstream's branch on that remote, or the same name.
                let dst = sync
                    .upstreams
                    .get(branch)
                    .filter(|up| &up.remote == remote)
                    .map_or_else(|| branch.to_string(), |up| up.branch.clone());
                let mode = match mode {
                    1 => PushMode::ForceWithLease {
                        expected: sync.remote_heads.get(&format!("{remote}/{dst}")).copied(),
                    },
                    2 => PushMode::Force,
                    _ => PushMode::Normal,
                };
                Action::Push {
                    remote: remote.clone(),
                    branch: branch.to_string(),
                    dst,
                    set_upstream: set_upstream && i == 0,
                    mode,
                }
            })
            .collect()
    }

    /// Pull ↓n and Push ↑n, at the end of the tab bar.
    pub(super) fn render_sync(&self, cx: &mut Context<Self>) -> AnyElement {
        let (ahead, behind) = self
            .sync
            .as_ref()
            .and_then(|s| s.ahead_behind)
            .unwrap_or((0, 0));
        let count = |text: SharedString, arrow: &str, n: usize| -> SharedString {
            if n == 0 {
                text
            } else {
                format!("{text} {arrow}{n}").into()
            }
        };
        let pull = self.pull_state();
        let push = self.push_state();
        h_flex()
            .id("sync")
            .flex_none()
            .gap_1()
            .child(
                Button::new("pull")
                    .small()
                    .outline()
                    .label(count(tr!("sync.pull"), "↓", behind))
                    .disabled(!pull.enabled)
                    .tooltip(pull.tooltip)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.command(crate::commands::Command::Pull, window, cx)
                    })),
            )
            .child(
                Button::new("push")
                    .small()
                    .outline()
                    .label(count(tr!("sync.push"), "↑", ahead))
                    .disabled(!push.enabled)
                    .tooltip(push.tooltip)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.command(crate::commands::Command::Push, window, cx)
                    })),
            )
            .into_any_element()
    }
}
