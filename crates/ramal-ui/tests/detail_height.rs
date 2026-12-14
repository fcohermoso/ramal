//! Height of the commit detail (issue #37): dragged or nudged with the
//! keyboard, between a minimum and a share of the viewport.

use ramal_ui::detail_layout::DetailHeight;

#[test]
fn starts_at_300_px() {
    assert_eq!(DetailHeight::default().get(800.0), 300.0);
}

#[test]
fn dragging_down_makes_it_taller() {
    let mut h = DetailHeight::default();
    h.drag(50.0, 800.0);
    assert_eq!(h.get(800.0), 350.0);
}

#[test]
fn it_stays_between_the_minimum_and_most_of_the_viewport() {
    let mut h = DetailHeight::default();
    h.drag(-1000.0, 800.0);
    assert_eq!(h.get(800.0), DetailHeight::MIN);
    h.drag(1000.0, 800.0);
    assert_eq!(h.get(800.0), 640.0);
}

#[test]
fn a_smaller_viewport_shrinks_it_but_not_below_the_minimum() {
    let mut h = DetailHeight::default();
    h.drag(300.0, 1000.0);
    assert_eq!(h.get(1000.0), 600.0);
    assert_eq!(h.get(500.0), 400.0);
    assert_eq!(h.get(100.0), DetailHeight::MIN);
    // Growing the viewport again brings back the height that was chosen.
    assert_eq!(h.get(1000.0), 600.0);
}

#[test]
fn arrow_keys_move_it_one_row_at_a_time() {
    let mut h = DetailHeight::default();
    h.nudge(true, 800.0);
    assert_eq!(h.get(800.0), 300.0 + DetailHeight::KEY_STEP);
    h.nudge(false, 800.0);
    h.nudge(false, 800.0);
    assert_eq!(h.get(800.0), 300.0 - DetailHeight::KEY_STEP);
}
