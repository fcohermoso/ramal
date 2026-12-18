//! The menu of the uncommitted changes row (PRD 01, stories 43-46): Stash,
//! Reset (Mixed or Hard of HEAD) and Clean of the untracked files, each
//! off when there is nothing for it to do. Stash and Reset wait for the
//! operation in progress (story 35); Clean does not, as nothing of the
//! operation is untracked.

use std::rc::Rc;

use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use ramal_git::{OperationKind, ResetMode};

use super::actions::Ask;
use super::*;
use crate::i18n::tr;

/// The kinds of reset of the uncommitted changes, in the order the dialog
/// lists them: Mixed first, and picked first every time (story 44).
pub(super) const RESET_CHANGES: [(ResetMode, &str); 2] = [
    (ResetMode::Mixed, "uncommitted.reset_mixed"),
    (ResetMode::Hard, "uncommitted.reset_hard"),
];

/// What the menu of the row needs of the view.
#[derive(Clone, Copy)]
pub(super) struct MenuChanges {
    pub busy: bool,
    pub blocked: Option<OperationKind>,
    /// Changed files that git tracks, conflicts included.
    pub tracked: usize,
    pub untracked: usize,
}

type MenuAction = Rc<dyn Fn(&mut RepoView, &mut Window, &mut Context<RepoView>)>;

impl RepoView {
    /// What the menu of the uncommitted changes row needs, as last read.
    pub(super) fn menu_changes(&self) -> MenuChanges {
        MenuChanges {
            busy: self.is_busy(),
            blocked: self.blocked(),
            tracked: self.tracked_changes(),
            untracked: self.untracked(),
        }
    }

    /// Changed files that git tracks: what Reset acts on.
    pub(super) fn tracked_changes(&self) -> usize {
        self.uncommitted
            .unwrap_or(0)
            .saturating_sub(self.untracked())
    }

    /// What Clean would remove, once `git clean -nd` has said, while its
    /// dialog is open.
    pub fn clean_count(&self) -> Option<usize> {
        match self.dialog.as_ref()?.ask {
            Ask::Clean { files } => files,
            _ => None,
        }
    }

    /// The menu of the uncommitted changes row.
    pub(super) fn uncommitted_menu(
        menu: PopupMenu,
        m: MenuChanges,
        view: WeakEntity<RepoView>,
    ) -> PopupMenu {
        let item = |label: SharedString, disabled: bool, ask: Ask| {
            let view = view.clone();
            let f: MenuAction = Rc::new(move |v, w, cx| v.open_dialog(ask.clone(), w, cx));
            PopupMenuItem::new(label)
                .disabled(m.busy || disabled)
                .on_click(move |_, window, cx| {
                    let f = f.clone();
                    let _ = view.update(cx, |v, cx| f(v, window, cx));
                })
        };
        let guarded = |label: SharedString, disabled: bool, ask: Ask| match m.blocked {
            Some(kind) => super::operation::blocked_item(label, kind),
            None => item(label, disabled, ask),
        };
        let nothing = m.tracked + m.untracked == 0;
        menu.item(guarded(
            tr!("uncommitted.stash"),
            nothing,
            Ask::StashChanges,
        ))
        .item(guarded(
            tr!("uncommitted.reset"),
            m.tracked == 0,
            Ask::ResetChanges,
        ))
        .separator()
        .item(item(
            tr!("uncommitted.clean"),
            m.untracked == 0,
            Ask::Clean { files: None },
        ))
    }

    /// Counts what Clean would remove for its dialog (story 45). If git
    /// cannot say, the untracked files of the last status stand in.
    pub(super) fn count_clean(&mut self, cx: &mut Context<Self>) {
        let Some(s) = &self.session else { return };
        let repo = s.repo().clone();
        let fallback = self.untracked();
        let count = cx.background_spawn(async move { repo.clean_preview() });
        self._tasks.push(cx.spawn(async move |this, cx| {
            let n = count.await.map_or(fallback, |files| files.len());
            let _ = this.update(cx, |v, cx| {
                if let Some(d) = &mut v.dialog
                    && let Ask::Clean { files } = &mut d.ask
                {
                    *files = Some(n);
                    cx.notify();
                }
            });
        }));
    }
}
