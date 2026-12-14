//! When to ask the session for one more page (PRD story 16).

use std::ops::Range;

#[derive(Debug, Default)]
pub struct Pager {
    /// Rows loaded when the last page was asked for.
    asked_at: Option<usize>,
}

impl Pager {
    /// Rows from the end at which the next page is asked for.
    pub const MARGIN: usize = 30;

    /// Whether to ask for a page now, given the visible rows. Answers true
    /// once per page: until more rows arrive, it does not ask again.
    pub fn wants_more(&mut self, visible: Range<usize>, loaded: usize, complete: bool) -> bool {
        if complete || visible.end + Self::MARGIN <= loaded || self.asked_at == Some(loaded) {
            return false;
        }
        self.asked_at = Some(loaded);
        true
    }
}
