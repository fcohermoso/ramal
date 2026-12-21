//! What the repository settings (PRD 04) need of the tab: their dialog,
//! the display name and the writes in git, which go through the queue of
//! the tab like any other action.

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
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
