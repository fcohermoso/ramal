//! Strokes the shapes of a graph row with gpui. What to draw is decided in
//! [`crate::graph_shapes`]; this only translates and paints.

use gpui_kit::{
    Background, BorderStyle, Bounds, Hsla, PathBuilder, Pixels, Window, hsla, linear_color_stop,
    linear_gradient, point, px, quad, rgb, size,
};
use ramal_graph::{Lane, Row};

use crate::graph_shapes::{GraphStyle, Metrics, Point, Shape, row_shapes, stash_row_shapes};

pub const LANE_WIDTH: f32 = 16.0;
pub const ROW_HEIGHT: f32 = 24.0;
const METRICS: Metrics = Metrics {
    lane_width: LANE_WIDTH,
    row_height: ROW_HEIGHT,
};
const STROKE: f32 = 2.0;
const VERTEX_RADIUS: f32 = 4.0;

/// How the graph is drawn (story 20).
#[derive(Clone, Copy)]
pub struct Look<'a> {
    pub style: GraphStyle,
    /// `0xrrggbb`, used in turns.
    pub palette: &'a [u32],
    /// The vertex at half opacity; the lines stay (PRD 02, story 28).
    pub dim: bool,
}

fn colour(palette: &[u32], c: u8) -> Hsla {
    let i = c as usize % palette.len().max(1);
    rgb(palette.get(i).copied().unwrap_or_default()).into()
}

fn at(b: &Bounds<Pixels>, p: Point) -> gpui_kit::Point<Pixels> {
    point(b.origin.x + px(p.0), b.origin.y + px(p.1))
}

/// What a row of the graph is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Vertex {
    Commit,
    /// HEAD points at it: drawn hollow.
    Head,
    /// Drawn as a square.
    Stash,
}

/// Paints one commit row. `bg` fills the HEAD vertex, drawn hollow.
pub fn paint_row(
    row: &Row,
    look: Look<'_>,
    vertex: Vertex,
    last: bool,
    bg: Hsla,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) {
    let shapes = match vertex {
        Vertex::Stash => stash_row_shapes(row, look.style, METRICS, last),
        v => row_shapes(row, look.style, METRICS, v == Vertex::Head, last),
    };
    for shape in shapes {
        paint_shape(&shape, look, bg, &bounds, window);
    }
}

fn paint_shape(shape: &Shape, look: Look<'_>, bg: Hsla, b: &Bounds<Pixels>, window: &mut Window) {
    let palette = look.palette;
    let vertex = |c: u8| {
        let c = colour(palette, c);
        if look.dim { c.opacity(0.5) } else { c }
    };
    match *shape {
        Shape::Line {
            from,
            to,
            colour: c,
            fade,
        } => {
            let mut p = PathBuilder::stroke(px(STROKE));
            p.move_to(at(b, from));
            p.line_to(at(b, to));
            stroke(p, colour(palette, c), fade, window);
        }
        Shape::Curve {
            from,
            ctrl1,
            ctrl2,
            to,
            colour: c,
            fade,
        } => {
            let mut p = PathBuilder::stroke(px(STROKE));
            p.move_to(at(b, from));
            p.cubic_bezier_to(at(b, to), at(b, ctrl1), at(b, ctrl2));
            stroke(p, colour(palette, c), fade, window);
        }
        Shape::Arrow {
            tip,
            down,
            colour: c,
        } => {
            let back = if down { -4.0 } else { 4.0 };
            let mut p = PathBuilder::fill();
            p.move_to(at(b, tip));
            p.line_to(at(b, (tip.0 - 3.5, tip.1 + back)));
            p.line_to(at(b, (tip.0 + 3.5, tip.1 + back)));
            p.close();
            if let Ok(path) = p.build() {
                window.paint_path(path, colour(palette, c));
            }
        }
        Shape::Vertex {
            centre,
            colour: c,
            head,
        } => {
            let r = VERTEX_RADIUS;
            let col = vertex(c);
            let o = at(b, (centre.0 - r, centre.1 - r));
            window.paint_quad(quad(
                Bounds::new(o, size(px(2.0 * r), px(2.0 * r))),
                px(r),
                if head { bg } else { col },
                px(if head { STROKE } else { 0.0 }),
                col,
                BorderStyle::default(),
            ));
        }
        Shape::Square { centre, colour: c } => {
            let r = VERTEX_RADIUS;
            let o = at(b, (centre.0 - r, centre.1 - r));
            window.paint_quad(quad(
                Bounds::new(o, size(px(2.0 * r), px(2.0 * r))),
                px(1.0),
                vertex(c),
                px(0.0),
                vertex(c),
                BorderStyle::default(),
            ));
        }
    }
}

/// A line to a parent that is not loaded fades out downwards (story 19).
fn stroke(p: PathBuilder, c: Hsla, fade: bool, window: &mut Window) {
    let Ok(path) = p.build() else { return };
    let fill: Background = if fade {
        linear_gradient(
            180.0,
            linear_color_stop(c, 0.0),
            linear_color_stop(c.opacity(0.0), 1.0),
        )
    } else {
        c.into()
    };
    window.paint_path(path, fill);
}

/// The grey vertex of the uncommitted changes row, in HEAD's lane, with a
/// line down when HEAD is the next row.
pub fn paint_uncommitted(lane: Lane, line_down: bool, b: Bounds<Pixels>, window: &mut Window) {
    let grey = hsla(0.0, 0.0, 0.55, 1.0);
    let x = lane as f32 * LANE_WIDTH + LANE_WIDTH / 2.0;
    let mid = ROW_HEIGHT / 2.0;
    if line_down {
        let mut p = PathBuilder::stroke(px(STROKE));
        p.move_to(at(&b, (x, mid)));
        p.line_to(at(&b, (x, ROW_HEIGHT)));
        stroke(p, grey, false, window);
    }
    let r = VERTEX_RADIUS;
    window.paint_quad(quad(
        Bounds::new(at(&b, (x - r, mid - r)), size(px(2.0 * r), px(2.0 * r))),
        px(r),
        hsla(0.0, 0.0, 0.0, 0.0),
        px(STROKE),
        grey,
        BorderStyle::default(),
    ));
}

/// Lanes and colours of the lines that leave a row by its bottom border.
pub fn lanes_below(row: &Row) -> Vec<(Lane, u8)> {
    use ramal_graph::EdgeKind;
    row.edges
        .iter()
        .filter(|e| matches!(e.kind, EdgeKind::Through | EdgeKind::Out))
        .map(|e| (e.to, e.colour))
        .collect()
}

/// Vertical lines across the whole height of `b`, one per lane.
pub fn paint_straight(
    lanes: &[(Lane, u8)],
    palette: &[u32],
    b: Bounds<Pixels>,
    window: &mut Window,
) {
    let h = f32::from(b.size.height);
    for &(lane, c) in lanes {
        let x = lane as f32 * LANE_WIDTH + LANE_WIDTH / 2.0;
        let mut p = PathBuilder::stroke(px(STROKE));
        p.move_to(at(&b, (x, 0.0)));
        p.line_to(at(&b, (x, h)));
        stroke(p, colour(palette, c), false, window);
    }
}
