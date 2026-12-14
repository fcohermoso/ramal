//! Text rendering of a layout, for snapshots and debugging.
//!
//! Each row takes two lines: the row itself (`*` vertex, `|` lines passing
//! by, `↑` a cut line arriving) and the connector below it (`|`, `\`, `/`
//! for lines going down, `↓` a cut line leaving). The right side lists the
//! exact edges that are not plain straight lines, with their colours.

use std::fmt::Write as _;

use crate::{EdgeKind, Row};

pub fn render_ascii(rows: &[Row], names: &[&str]) -> String {
    let width = rows
        .iter()
        .map(|r| usize::from(r.width()))
        .max()
        .unwrap_or(1);
    let cols = width * 2 + 1;
    let mut out = String::new();
    for (i, row) in rows.iter().enumerate() {
        let mut line = vec![' '; cols];
        for e in &row.edges {
            if e.kind == EdgeKind::Through && e.from == e.to {
                line[usize::from(e.from) * 2] = '|';
            }
        }
        let v = usize::from(row.lane) * 2;
        line[v] = '*';
        if row.edges.iter().any(|e| e.kind == EdgeKind::CutIn) {
            line[v + 1] = '↑';
        }
        let name = names.get(i).copied().unwrap_or("?");
        let _ = writeln!(
            out,
            "{}  {name} c{}{}",
            pad(&line, cols),
            row.colour,
            details(row)
        );

        let mut conn = vec![' '; cols];
        let next = rows.get(i + 1);
        let below = row
            .edges
            .iter()
            .filter(|e| matches!(e.kind, EdgeKind::Through | EdgeKind::Out));
        let above = next
            .into_iter()
            .flat_map(|n| n.edges.iter())
            .filter(|e| e.kind == EdgeKind::In);
        let mut slants = Vec::new();
        for e in below.chain(above) {
            let (f, t) = (usize::from(e.from), usize::from(e.to));
            match f.cmp(&t) {
                std::cmp::Ordering::Equal if e.kind == EdgeKind::In => {}
                std::cmp::Ordering::Equal => conn[f * 2] = '|',
                // Lines across several lanes: a slant next to where they
                // start, then `_` up to where they end.
                std::cmp::Ordering::Less => slants.push((f * 2 + 1, '\\', f * 2 + 2..t * 2)),
                std::cmp::Ordering::Greater => slants.push((f * 2 - 1, '/', t * 2 + 1..f * 2 - 1)),
            }
        }
        for (at, c, run) in slants {
            conn[at] = c;
            for k in run {
                if conn[k] == ' ' {
                    conn[k] = '_';
                }
            }
        }
        for e in row.edges.iter().filter(|e| e.kind == EdgeKind::CutOut) {
            let at = usize::from(e.from) * 2;
            if conn[at] == ' ' {
                conn[at] = '↓';
            }
        }
        let conn = pad(&conn, cols);
        if !conn.trim().is_empty() {
            let _ = writeln!(out, "{}", conn.trim_end());
        }
    }
    out
}

fn pad(cells: &[char], cols: usize) -> String {
    let mut s: String = cells.iter().collect();
    while s.chars().count() < cols {
        s.push(' ');
    }
    s
}

fn details(row: &Row) -> String {
    let mut s = String::new();
    for e in &row.edges {
        let (f, t, c) = (e.from, e.to, e.colour);
        let _ = match e.kind {
            EdgeKind::Through if f == t => Ok(()),
            EdgeKind::Through => write!(s, "  pass {f}>{t} c{c}"),
            EdgeKind::In if f == t => Ok(()),
            EdgeKind::In => write!(s, "  in {f}>{t} c{c}"),
            EdgeKind::Out if f == t => Ok(()),
            EdgeKind::Out => write!(s, "  out {f}>{t} c{c}"),
            EdgeKind::CutOut => write!(s, "  ↓ c{c}"),
            EdgeKind::CutIn => write!(s, "  ↑ c{c}"),
        };
    }
    s
}
