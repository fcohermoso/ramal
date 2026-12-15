//! Where the list scrolls when a detail opens (PRD story 28).

/// The item to show first so that item `item`, whose row and detail are
/// `item_height` tall, sits in the middle of a viewport of `viewport`.
/// Rows above it are `row_height` tall.
pub fn centre_top(item: usize, item_height: f32, viewport: f32, row_height: f32) -> usize {
    let above = ((viewport - item_height).max(0.0) / 2.0 / row_height).floor() as usize;
    item.saturating_sub(above)
}

/// Height of the commit detail (issue #37). The chosen height is kept as
/// is; the viewport only limits what [`DetailHeight::get`] returns, so a
/// window made smaller and then larger again gets the chosen height back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetailHeight {
    chosen: f32,
}

impl Default for DetailHeight {
    fn default() -> Self {
        Self {
            chosen: Self::DEFAULT,
        }
    }
}

impl DetailHeight {
    pub const DEFAULT: f32 = 300.0;
    pub const MIN: f32 = 150.0;
    /// The most of the viewport the detail may take.
    pub const MAX_SHARE: f32 = 0.8;
    /// How far ↑ ↓ move a focused resize handle: one row.
    pub const KEY_STEP: f32 = 24.0;

    /// A height chosen in an earlier session.
    pub fn new(chosen: f32) -> Self {
        Self { chosen }
    }

    /// The height chosen, whatever the viewport allows.
    pub fn chosen(&self) -> f32 {
        self.chosen
    }

    /// The height to draw in a viewport `viewport` tall.
    pub fn get(&self, viewport: f32) -> f32 {
        self.chosen.clamp(Self::MIN, Self::max(viewport))
    }

    /// Moves the bottom edge `dy` pixels down.
    pub fn drag(&mut self, dy: f32, viewport: f32) {
        self.chosen = (self.get(viewport) + dy).clamp(Self::MIN, Self::max(viewport));
    }

    /// ↑ (`down == false`) or ↓ on a focused resize handle.
    pub fn nudge(&mut self, down: bool, viewport: f32) {
        let step = if down {
            Self::KEY_STEP
        } else {
            -Self::KEY_STEP
        };
        self.drag(step, viewport);
    }

    fn max(viewport: f32) -> f32 {
        (viewport * Self::MAX_SHARE).max(Self::MIN)
    }
}
