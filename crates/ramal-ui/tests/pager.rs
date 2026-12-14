//! Automatic loading at the end of the scroll (PRD story 16): one request
//! per page, only near the end, never once the history is complete.

use ramal_ui::pager::Pager;

#[test]
fn asks_for_more_only_near_the_end() {
    let mut p = Pager::default();
    assert!(!p.wants_more(0..40, 300, false));
    assert!(p.wants_more(260..300 - Pager::MARGIN + 1, 300, false));
}

#[test]
fn asks_once_per_page() {
    let mut p = Pager::default();
    assert!(p.wants_more(280..300, 300, false));
    assert!(!p.wants_more(281..300, 300, false));
    // The page arrived: the end is near again.
    assert!(p.wants_more(380..400, 400, false));
}

#[test]
fn never_asks_once_complete() {
    let mut p = Pager::default();
    assert!(!p.wants_more(280..300, 300, true));
}
