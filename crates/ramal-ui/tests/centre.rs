//! Centring the detail when it opens (PRD story 28): the first visible
//! item is chosen so the row and its detail sit in the middle.

use ramal_ui::detail_layout::centre_top;

#[test]
fn rows_above_fill_half_of_the_space_left() {
    // Viewport 600, row + detail 300: 150 px above, 6 rows of 24 px.
    assert_eq!(centre_top(100, 300.0, 600.0, 24.0), 94);
}

#[test]
fn near_the_top_it_starts_at_the_first_row() {
    assert_eq!(centre_top(2, 300.0, 600.0, 24.0), 0);
}

#[test]
fn a_detail_taller_than_the_viewport_starts_at_its_row() {
    assert_eq!(centre_top(50, 900.0, 600.0, 24.0), 50);
}
