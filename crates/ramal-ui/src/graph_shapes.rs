//! The shapes of one graph row, in coordinates local to the row, so the
//! painter only translates and strokes them (PRD stories 18-20).

use ramal_graph::{EdgeKind, Lane, Row};

pub type Point = (f32, f32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub lane_width: f32,
    pub row_height: f32,
}

impl Metrics {
    fn x(&self, lane: Lane) -> f32 {
        lane as f32 * self.lane_width + self.lane_width / 2.0
    }

    fn mid(&self) -> f32 {
        self.row_height / 2.0
    }
}

pub use ramal_core::settings::GraphStyle;

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// `fade`: the line goes to a parent that is not loaded and fades out
    /// downwards (story 19).
    Line {
        from: Point,
        to: Point,
        colour: u8,
        fade: bool,
    },
    Curve {
        from: Point,
        ctrl1: Point,
        ctrl2: Point,
        to: Point,
        colour: u8,
        fade: bool,
    },
    /// The head of a cut line (story 18), pointing down or up.
    Arrow { tip: Point, down: bool, colour: u8 },
    /// The commit. `head`: HEAD points at it.
    Vertex {
        centre: Point,
        colour: u8,
        head: bool,
    },
    /// A stash (PRD 01, story 36).
    Square { centre: Point, colour: u8 },
}

/// Shapes of `row`, lines first and the vertex last, so it is drawn on top.
/// `last`: the row is the last loaded one, so the lines leaving its bottom
/// border go to parents that are not loaded.
pub fn row_shapes(row: &Row, style: GraphStyle, m: Metrics, head: bool, last: bool) -> Vec<Shape> {
    let (top, mid, bottom) = (0.0, m.mid(), m.row_height);
    // Cut lines are short stubs: 70 % of the half row.
    let stub = m.mid() * 0.7;
    let mut out = Vec::with_capacity(row.edges.len() + 1);
    for e in &row.edges {
        let (xf, xt) = (m.x(e.from), m.x(e.to));
        let c = e.colour;
        match e.kind {
            EdgeKind::Through => out.push(segment((xf, top), (xt, bottom), c, last, style)),
            EdgeKind::In => out.push(segment((xf, top), (xt, mid), c, false, style)),
            EdgeKind::Out => out.push(segment((xf, mid), (xt, bottom), c, last, style)),
            EdgeKind::CutOut => {
                let tip = (xf, mid + stub);
                out.push(line((xf, mid), tip, c, false));
                out.push(Shape::Arrow {
                    tip,
                    down: true,
                    colour: c,
                });
            }
            EdgeKind::CutIn => {
                let tip = (xf, mid - stub);
                out.push(line(tip, (xf, mid), c, false));
                out.push(Shape::Arrow {
                    tip,
                    down: false,
                    colour: c,
                });
            }
        }
    }
    out.push(Shape::Vertex {
        centre: (m.x(row.lane), mid),
        colour: row.colour,
        head,
    });
    out
}

/// Shapes of a stash row: the lines of [`row_shapes`] and a square vertex.
pub fn stash_row_shapes(row: &Row, style: GraphStyle, m: Metrics, last: bool) -> Vec<Shape> {
    let mut out = row_shapes(row, style, m, false, last);
    if let Some(v) = out.last_mut()
        && let Shape::Vertex { centre, colour, .. } = *v
    {
        *v = Shape::Square { centre, colour };
    }
    out
}

fn line(from: Point, to: Point, colour: u8, fade: bool) -> Shape {
    Shape::Line {
        from,
        to,
        colour,
        fade,
    }
}

fn segment(from: Point, to: Point, colour: u8, fade: bool, style: GraphStyle) -> Shape {
    if from.0 == to.0 || style == GraphStyle::Angular {
        return line(from, to, colour, fade);
    }
    let ym = (from.1 + to.1) / 2.0;
    Shape::Curve {
        from,
        ctrl1: (from.0, ym),
        ctrl2: (to.0, ym),
        to,
        colour,
        fade,
    }
}
