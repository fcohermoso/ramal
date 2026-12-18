//! What gets painted for one graph row (PRD stories 18-20), in local
//! coordinates: lanes 10 px wide, rows 20 px high, so lane `n` is centred
//! at x = 10n + 5 and the vertex sits at y = 10.

use ramal_graph::{Edge, EdgeKind, Row};
use ramal_ui::graph_shapes::{GraphStyle, Metrics, Shape, row_shapes, stash_row_shapes};

const M: Metrics = Metrics {
    lane_width: 10.0,
    row_height: 20.0,
};

fn edge(kind: EdgeKind, from: u16, to: u16, colour: u8) -> Edge {
    Edge {
        kind,
        from,
        to,
        colour,
    }
}

fn row(lane: u16, colour: u8, edges: Vec<Edge>) -> Row {
    Row {
        lane,
        colour,
        edges,
    }
}

fn shapes(r: &Row, style: GraphStyle, last: bool) -> Vec<Shape> {
    row_shapes(r, style, M, false, last)
}

#[test]
fn a_straight_line_and_the_vertex_on_top() {
    let r = row(
        0,
        3,
        vec![
            edge(EdgeKind::In, 0, 0, 3),
            edge(EdgeKind::Out, 0, 0, 3),
            edge(EdgeKind::Through, 1, 1, 4),
        ],
    );
    assert_eq!(
        shapes(&r, GraphStyle::Rounded, false),
        vec![
            Shape::Line {
                from: (5.0, 0.0),
                to: (5.0, 10.0),
                colour: 3,
                fade: false
            },
            Shape::Line {
                from: (5.0, 10.0),
                to: (5.0, 20.0),
                colour: 3,
                fade: false
            },
            Shape::Line {
                from: (15.0, 0.0),
                to: (15.0, 20.0),
                colour: 4,
                fade: false
            },
            Shape::Vertex {
                centre: (5.0, 10.0),
                colour: 3,
                head: false
            },
        ]
    );
}

#[test]
fn a_lane_change_is_a_curve_when_rounded_and_a_diagonal_when_angular() {
    let r = row(0, 0, vec![edge(EdgeKind::Out, 0, 1, 2)]);
    assert_eq!(
        shapes(&r, GraphStyle::Rounded, false)[0],
        Shape::Curve {
            from: (5.0, 10.0),
            ctrl1: (5.0, 15.0),
            ctrl2: (15.0, 15.0),
            to: (15.0, 20.0),
            colour: 2,
            fade: false,
        }
    );
    assert_eq!(
        shapes(&r, GraphStyle::Angular, false)[0],
        Shape::Line {
            from: (5.0, 10.0),
            to: (15.0, 20.0),
            colour: 2,
            fade: false
        }
    );
}

#[test]
fn cut_lines_end_in_arrows() {
    let down = row(0, 1, vec![edge(EdgeKind::CutOut, 0, 0, 1)]);
    assert_eq!(
        shapes(&down, GraphStyle::Rounded, false)[..2],
        [
            Shape::Line {
                from: (5.0, 10.0),
                to: (5.0, 17.0),
                colour: 1,
                fade: false
            },
            Shape::Arrow {
                tip: (5.0, 17.0),
                down: true,
                colour: 1
            },
        ]
    );
    let up = row(0, 1, vec![edge(EdgeKind::CutIn, 0, 0, 1)]);
    assert_eq!(
        shapes(&up, GraphStyle::Rounded, false)[..2],
        [
            Shape::Line {
                from: (5.0, 3.0),
                to: (5.0, 10.0),
                colour: 1,
                fade: false
            },
            Shape::Arrow {
                tip: (5.0, 3.0),
                down: false,
                colour: 1
            },
        ]
    );
}

#[test]
fn on_the_last_loaded_row_lines_to_unloaded_parents_fade() {
    let r = row(
        0,
        0,
        vec![
            edge(EdgeKind::Out, 0, 0, 0),
            edge(EdgeKind::Through, 1, 1, 5),
            edge(EdgeKind::In, 2, 0, 6),
        ],
    );
    let fades: Vec<bool> = shapes(&r, GraphStyle::Rounded, true)
        .iter()
        .filter_map(|s| match s {
            Shape::Line { fade, .. } | Shape::Curve { fade, .. } => Some(*fade),
            _ => None,
        })
        .collect();
    assert_eq!(fades, [true, true, false]);
}

#[test]
fn a_root_has_no_line_below_its_vertex() {
    let r = row(0, 0, vec![edge(EdgeKind::In, 0, 0, 0)]);
    let below = shapes(&r, GraphStyle::Rounded, true)
        .into_iter()
        .any(|s| matches!(s, Shape::Line { to: (_, y), .. } if y > 10.0));
    assert!(!below);
}

#[test]
fn the_head_vertex_is_marked() {
    let r = row(1, 7, vec![]);
    assert_eq!(
        row_shapes(&r, GraphStyle::Rounded, M, true, false),
        vec![Shape::Vertex {
            centre: (15.0, 10.0),
            colour: 7,
            head: true
        }]
    );
}

#[test]
fn a_stash_has_the_same_lines_and_a_square_vertex() {
    let r = row(1, 2, vec![edge(EdgeKind::Out, 1, 1, 2)]);
    let mut lines = shapes(&r, GraphStyle::Rounded, true);
    lines.pop();
    let mut expected = lines;
    expected.push(Shape::Square {
        centre: (15.0, 10.0),
        colour: 2,
    });
    assert_eq!(stash_row_shapes(&r, GraphStyle::Rounded, M, true), expected);
}
