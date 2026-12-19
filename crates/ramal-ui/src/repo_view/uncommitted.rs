//! The uncommitted changes row (PRD 01, stories 43-46): Stash, Reset
//! (Mixed or Hard of HEAD) and Clean of the untracked files. Its menu
//! comes from the table of commands (`crate::commands`): each entry is off
//! when there is nothing for it to do, and Stash and Reset wait for the
//! operation in progress (story 35); Clean does not, as nothing of the
//! operation is untracked.

use ramal_git::ResetMode;

use super::actions::Ask;
use super::*;

/// The kinds of reset of the uncommitted changes, in the order the dialog
/// lists them: Mixed first, and picked first every time (story 44).
pub(super) const RESET_CHANGES: [(ResetMode, &str); 2] = [
    (ResetMode::Mixed, "uncommitted.reset_mixed"),
    (ResetMode::Hard, "uncommitted.reset_hard"),
];

impl RepoView {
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
