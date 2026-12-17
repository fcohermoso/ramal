//! The commit list's vertical scrollbar. gpui's list only knows the height
//! of the rows it has drawn: rows added by a page, or after a change of
//! width, count for nothing until they are on screen, so its own scrollbar
//! had no travel. Here the bar measures in rows instead, which all share
//! [`ROW_HEIGHT`], plus the open detail under its row.

use gpui_kit::component::scroll::ScrollbarHandle;
use gpui_kit::{Bounds, ListOffset, ListState, Pixels, Point, Size, point, px};

use crate::graph_paint::ROW_HEIGHT;

#[derive(Clone)]
pub(super) struct CommitsScroll {
    pub list: ListState,
    /// Items in the list: the uncommitted row and the loaded commits.
    pub items: usize,
    /// The item with its detail open and the detail's height.
    pub open: Option<(usize, f32)>,
}

impl CommitsScroll {
    fn top_of(&self, ix: usize) -> f32 {
        let extra = match self.open {
            Some((o, h)) if o < ix => h,
            _ => 0.,
        };
        ix as f32 * ROW_HEIGHT + extra
    }

    fn height(&self) -> f32 {
        self.items as f32 * ROW_HEIGHT + self.open.map_or(0., |(_, h)| h)
    }

    /// The item at `y` from the top of the content and how far into it.
    fn item_at(&self, y: f32) -> (usize, f32) {
        let rows = |y: f32| (y / ROW_HEIGHT).floor() as usize;
        let ix = match self.open {
            Some((o, h)) if y >= self.top_of(o) + ROW_HEIGHT + h => rows(y - h).max(o + 1),
            Some((o, _)) if y >= self.top_of(o) => o,
            _ => rows(y),
        };
        let ix = ix.min(self.items.saturating_sub(1));
        (ix, (y - self.top_of(ix)).max(0.))
    }
}

impl ScrollbarHandle for CommitsScroll {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.list.viewport_bounds()
    }

    fn offset(&self) -> Point<Pixels> {
        let top = self.list.logical_scroll_top();
        let y = self.top_of(top.item_ix) + f32::from(top.offset_in_item);
        point(px(0.), px(-y))
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        let viewport = f32::from(self.viewport_bounds().size.height);
        let max = (self.height() - viewport).max(0.);
        let (item_ix, into) = self.item_at(f32::from(-offset.y).clamp(0., max));
        self.list.scroll_to(ListOffset {
            item_ix,
            offset_in_item: px(into),
        });
    }

    fn content_size(&self) -> Size<Pixels> {
        let width = self.viewport_bounds().size.width;
        Size {
            width,
            height: px(self.height()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scroll(items: usize, open: Option<(usize, f32)>) -> CommitsScroll {
        CommitsScroll {
            list: ListState::new(items, gpui_kit::ListAlignment::Top, px(0.)),
            items,
            open,
        }
    }

    #[test]
    fn rows_are_found_by_their_height() {
        let s = scroll(100, None);
        assert_eq!(s.item_at(0.), (0, 0.));
        assert_eq!(s.item_at(ROW_HEIGHT * 10. + 5.), (10, 5.));
        assert_eq!(s.item_at(1e9), (99, 1e9 - ROW_HEIGHT * 99.));
    }

    #[test]
    fn the_open_detail_counts_under_its_row() {
        let s = scroll(100, Some((5, 200.)));
        assert_eq!(s.height(), 100. * ROW_HEIGHT + 200.);
        let detail_top = 5. * ROW_HEIGHT;
        assert_eq!(s.item_at(detail_top + 100.), (5, 100.));
        let after = detail_top + ROW_HEIGHT + 200.;
        assert_eq!(s.item_at(after), (6, 0.));
        assert_eq!(s.item_at(after + ROW_HEIGHT * 2. + 1.), (8, 1.));
        assert_eq!(s.item_at(ROW_HEIGHT * 2.), (2, 0.));
    }
}
