//! Column widths of the commit list (PRD story 14): the separators are
//! dragged with the mouse or moved with ← → when focused. The description
//! takes whatever space is left.

use ramal_core::settings::VisibleColumns;
use ramal_ui::columns::{Column, Columns, Separator};

fn widths(c: &Columns) -> [f32; 4] {
    [
        c.width(Column::Graph),
        c.width(Column::Date),
        c.width(Column::Author),
        c.width(Column::Commit),
    ]
}

#[test]
fn defaults_give_the_graph_the_width_asked_for() {
    let c = Columns::new(70.0);
    assert_eq!(widths(&c), [70.0, 150.0, 150.0, 80.0]);
}

#[test]
fn the_graph_separator_widens_the_graph_and_stops_at_its_minimum() {
    let mut c = Columns::new(70.0);
    c.drag(Separator::AfterGraph, 30.0);
    assert_eq!(c.width(Column::Graph), 100.0);
    c.drag(Separator::AfterGraph, -500.0);
    assert_eq!(c.width(Column::Graph), Columns::MIN_GRAPH);
}

#[test]
fn the_description_separator_resizes_the_date_column() {
    let mut c = Columns::new(70.0);
    c.drag(Separator::AfterDescription, -20.0);
    assert_eq!(widths(&c), [70.0, 170.0, 150.0, 80.0]);
}

#[test]
fn inner_separators_trade_width_between_neighbours() {
    let mut c = Columns::new(70.0);
    c.drag(Separator::AfterDate, 25.0);
    assert_eq!(widths(&c), [70.0, 175.0, 125.0, 80.0]);
    c.drag(Separator::AfterAuthor, -10.0);
    assert_eq!(widths(&c), [70.0, 175.0, 115.0, 90.0]);
}

#[test]
fn a_trade_stops_when_a_neighbour_reaches_its_minimum() {
    let mut c = Columns::new(70.0);
    c.drag(Separator::AfterAuthor, 500.0);
    assert_eq!(c.width(Column::Commit), Columns::MIN);
    assert_eq!(c.width(Column::Author), 150.0 + 80.0 - Columns::MIN);
}

#[test]
fn arrow_keys_move_a_separator_by_a_step() {
    let mut c = Columns::new(70.0);
    c.nudge(Separator::AfterGraph, true);
    assert_eq!(c.width(Column::Graph), 70.0 + Columns::KEY_STEP);
    c.nudge(Separator::AfterGraph, false);
    c.nudge(Separator::AfterGraph, false);
    assert_eq!(c.width(Column::Graph), 70.0 - Columns::KEY_STEP);
}

#[test]
fn a_separator_trades_with_the_next_column_that_shows() {
    let mut c = Columns::new(70.0);
    c.set_visible(VisibleColumns {
        author: false,
        ..VisibleColumns::default()
    });
    assert_eq!(
        c.separators(),
        [
            Separator::AfterGraph,
            Separator::AfterDescription,
            Separator::AfterDate
        ]
    );
    c.drag(Separator::AfterDate, 10.0);
    assert_eq!(widths(&c), [70.0, 160.0, 150.0, 70.0]);

    c.set_visible(VisibleColumns {
        date: false,
        ..VisibleColumns::default()
    });
    c.drag(Separator::AfterDescription, -20.0);
    assert_eq!(widths(&c), [70.0, 160.0, 170.0, 70.0]);

    c.set_visible(VisibleColumns {
        date: false,
        author: false,
        commit: false,
    });
    assert_eq!(c.separators(), [Separator::AfterGraph], "nothing to resize");
}
