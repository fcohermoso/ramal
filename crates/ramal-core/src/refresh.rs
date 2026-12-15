//! Refreshing without moving the user (#13, PRD story 47). The layout of
//! the whole loaded window is recomputed, which is cheap; the view is then
//! put back on the commits it showed, found by hash.

use std::ops::Range;

use ramal_git::ObjectId;

use crate::History;
use crate::loader::HistoryConfig;

impl HistoryConfig {
    /// The same settings, loading at least `loaded` rows at once: a
    /// refresh reads as far as the user had already scrolled.
    pub fn keeping(self, loaded: usize) -> Self {
        Self {
            initial: self.initial.max(loaded),
            ..self
        }
    }
}

/// Where the user was before a refresh: the visible commits, top first,
/// and the commit whose detail is open.
#[derive(Clone, Debug, Default)]
pub struct Anchor {
    visible: Vec<ObjectId>,
    open: Option<ObjectId>,
}

/// Where the user is after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    /// The row to show at the top.
    pub top_row: usize,
    /// The row of the open detail; `None` when its commit is gone and the
    /// detail must close.
    pub open_row: Option<usize>,
}

impl Anchor {
    /// Remembers the commits of `visible` rows and of the open detail.
    pub fn capture(history: &History, visible: Range<usize>, open_row: Option<usize>) -> Self {
        let len = history.len();
        Self {
            visible: (visible.start.min(len)..visible.end.min(len))
                .map(|r| history.hash(r))
                .collect(),
            open: open_row.filter(|r| *r < len).map(|r| history.hash(r)),
        }
    }

    /// The top row is placed so that the first visible commit that still
    /// exists stays where it was on screen; if none does, the view goes
    /// to the top.
    pub fn resolve(&self, history: &History) -> Placement {
        let top_row = self
            .visible
            .iter()
            .enumerate()
            .find_map(|(i, id)| history.find(id).map(|row| row.saturating_sub(i)))
            .unwrap_or(0);
        Placement {
            top_row,
            open_row: self.open.as_ref().and_then(|id| history.find(id)),
        }
    }
}
