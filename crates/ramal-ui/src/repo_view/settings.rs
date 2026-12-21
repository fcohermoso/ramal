//! What the repository settings (PRD 04) need of the tab: their dialog,
//! the display name and the writes in git, which go through the queue of
//! the tab like any other action.

use std::collections::BTreeSet;

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use ramal_core::remotes::{forget_gone, rename_hidden};
use ramal_core::state::folder_name;
use ramal_git::{Action, Repo};

use super::{RepoView, RepoViewEvent};
use crate::repo_settings::{Opened, RepoSettings};

impl RepoView {
    /// "Repository Settings…" (story 1): a dialog over the tab. Esc or its
    /// ✕ close it. Only one dialog at a time.
    pub(super) fn open_repo_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(repo) = self.repo() else { return };
        if window.has_active_dialog(cx) {
            return;
        }
        let opened = Opened {
            repo,
            folder: self.folder_name(),
            display_name: self.display_name.clone(),
            issue_linking: self.applied_issue_linking().0.cloned(),
            subjects: self.loaded_subjects(),
        };
        let view = cx.entity();
        let panel = cx.new(|cx| RepoSettings::new(view, opened, window, cx));
        let shown = panel.clone();
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .w(px(820.))
                .title(crate::i18n::tr!("repo_settings.title"))
                .child(shown.clone())
        });
        panel.update(cx, |p, cx| p.focus(window, cx));
    }

    /// The repo of the tab, if it opened.
    pub(crate) fn repo(&self) -> Option<Repo> {
        self.session.as_ref().map(|s| s.repo().clone())
    }

    /// The name of the folder of the repo, shown while it has no display
    /// name (story 3).
    pub(crate) fn folder_name(&self) -> String {
        self.session
            .as_ref()
            .map(|s| folder_name(s.repo().root()))
            .unwrap_or_default()
    }

    /// The display name of the repo, if it has one (story 3).
    pub fn display_name(&self) -> Option<&str> {
        self.display_name.as_deref()
    }

    /// A new display name: empty goes back to the name of the folder. The
    /// workspace saves it and shows it in the tab, the recents and the
    /// title.
    pub fn set_display_name(&mut self, name: &str, cx: &mut Context<Self>) {
        let name = name.trim();
        let name = (!name.is_empty()).then(|| name.to_string());
        if name != self.display_name {
            self.display_name = name;
            cx.emit(RepoViewEvent::DisplayName);
            cx.notify();
        }
    }

    /// A write of the settings panel (story 5): on the queue of the tab,
    /// refused while another action runs. Its failure shows as any other.
    pub(crate) fn run_setting(&mut self, action: Action, cx: &mut Context<Self>) {
        if !self.is_busy() {
            self.run(action, cx);
        }
    }
}

/// A change of a remote that Ramal follows in what it keeps by its name,
/// once git has made it (story 11).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RemoteChange {
    Renamed { from: String, to: String },
    Removed { name: String },
}

/// The remotes as the repository settings change them.
#[derive(Default)]
pub(crate) struct RemoteEdit {
    /// The change of the action that runs, applied if it succeeds.
    pub(super) change: Option<RemoteChange>,
    /// What git warned of the last edit of a remote (story 9): a refspec
    /// of its own that `git remote rename` did not touch.
    warning: Option<String>,
}

impl RepoView {
    /// The remotes of the repo, as last read.
    pub fn remote_names(&self) -> &[String] {
        &self.remotes
    }

    /// The remotes whose eye is crossed out (story 14).
    pub fn hidden_remotes(&self) -> &[String] {
        &self.config.history.hidden_remotes
    }

    /// The eye of `remote`: its remote branches leave the graph and the
    /// branch filter, or come back. The repo remembers it.
    pub fn toggle_remote_hidden(&mut self, remote: &str, cx: &mut Context<Self>) {
        let mut hidden = self.hidden_set();
        if !hidden.remove(remote) {
            hidden.insert(remote.to_string());
        }
        self.config.history.hidden_remotes = hidden.into_iter().collect();
        cx.emit(RepoViewEvent::Loads);
        self.reload(true, cx);
        cx.notify();
    }

    fn hidden_set(&self) -> BTreeSet<String> {
        self.config.history.hidden_remotes.iter().cloned().collect()
    }

    /// A write of the remotes from the settings panel: on the queue, refused
    /// while another action runs. `change` is applied to what Ramal keeps
    /// by the name of the remote when every action succeeded.
    pub(crate) fn run_remote(
        &mut self,
        actions: Vec<Action>,
        change: Option<RemoteChange>,
        cx: &mut Context<Self>,
    ) {
        if self.is_busy() {
            return;
        }
        self.remote_edit.warning = None;
        self.run_all(actions, cx);
        if self.is_busy() {
            self.remote_edit.change = change;
        }
    }

    /// What git warned of the last edit of a remote, if anything.
    pub fn remote_warning(&self) -> Option<&str> {
        self.remote_edit.warning.as_deref()
    }

    /// The actions ended well: the eye follows the remote renamed or goes
    /// with the one removed, and what git warned is kept to show.
    pub(super) fn remote_changed(
        &mut self,
        change: Option<RemoteChange>,
        out: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(change) = change else { return };
        if out.contains("warning:") {
            self.remote_edit.warning = Some(out.trim().to_string());
        }
        self.pull_requests_follow(&change, cx);
        let mut hidden = self.hidden_set();
        match &change {
            RemoteChange::Renamed { from, to } => rename_hidden(&mut hidden, from, to),
            RemoteChange::Removed { name } => {
                hidden.remove(name);
            }
        }
        let hidden: Vec<String> = hidden.into_iter().collect();
        if hidden != self.config.history.hidden_remotes {
            self.config.history.hidden_remotes = hidden;
            cx.emit(RepoViewEvent::Loads);
        }
    }

    /// The remotes were read: the eyes of those that are gone are forgotten.
    pub(super) fn forget_gone_remotes(&mut self, remotes: &[String], cx: &mut Context<Self>) {
        let mut hidden = self.hidden_set();
        if forget_gone(&mut hidden, remotes) {
            self.config.history.hidden_remotes = hidden.into_iter().collect();
            cx.emit(RepoViewEvent::Loads);
        }
    }
}
