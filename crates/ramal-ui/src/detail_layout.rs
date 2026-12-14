//! Where the list scrolls when a detail opens (PRD story 28).

/// The item to show first so that item `item`, whose row and detail are
/// `item_height` tall, sits in the middle of a viewport of `viewport`.
/// Rows above it are `row_height` tall.
pub fn centre_top(item: usize, item_height: f32, viewport: f32, row_height: f32) -> usize {
    let above = ((viewport - item_height).max(0.0) / 2.0 / row_height).floor() as usize;
    item.saturating_sub(above)
}
