//! Properties of the layout over random histories (PRD, "Decisiones de tests").

mod common;

use std::collections::HashMap;

use common::{Commit, layout, layout_in_blocks};
use proptest::prelude::*;
use ramal_graph::{EdgeKind, GraphLayout, LayoutConfig, Row};

/// A random history in `--date-order`: commit `i` only has parents among the
/// commits after it. Some parents are left out of the list, as when the
/// history is not fully loaded. About one commit in six is a stash: only its
/// first parent is kept, as its base, and no commit has a stash as parent
/// (PRD 01, "Decisiones de tests").
fn history() -> impl Strategy<Value = (Vec<Commit>, u32)> {
    (1usize..60, 1u32..8).prop_flat_map(|(n, cut_after)| {
        let parents = proptest::collection::vec(
            proptest::collection::vec((0usize..12, any::<bool>()), 0..4),
            n,
        );
        let stashes = proptest::collection::vec(proptest::bool::weighted(1.0 / 6.0), n);
        (parents, stashes, 0usize..4).prop_map(move |(parents, stashes, missing)| {
            let commits = parents
                .into_iter()
                .enumerate()
                .map(|(i, ps)| {
                    let mut ids: Vec<String> = Vec::new();
                    for (offset, far) in ps {
                        // Parents are mostly close, sometimes far.
                        let p = i + 1 + if far { offset * 5 } else { offset };
                        let id = if p < n + missing && !stashes.get(p).copied().unwrap_or(false) {
                            format!("c{p}")
                        } else {
                            continue;
                        };
                        if !ids.contains(&id) {
                            ids.push(id);
                        }
                    }
                    let stash = stashes[i] && !ids.is_empty();
                    if stash {
                        ids.truncate(1);
                    }
                    Commit {
                        id: format!("c{i}"),
                        parents: ids,
                        stash,
                    }
                })
                .collect();
            (commits, cut_after)
        })
    })
}

fn row_of(commits: &[Commit]) -> HashMap<&str, usize> {
    commits
        .iter()
        .enumerate()
        .map(|(i, c)| (c.id.as_str(), i))
        .collect()
}

/// Follows a line that leaves row `row` at bottom lane `lane` and returns
/// the row of the vertex it ends at, or `None` if it runs past the last row.
fn follow(rows: &[Row], mut row: usize, mut lane: u16) -> Option<usize> {
    loop {
        row += 1;
        let r = rows.get(row)?;
        let starts: Vec<_> = r
            .edges
            .iter()
            .filter(|e| matches!(e.kind, EdgeKind::Through | EdgeKind::In) && e.from == lane)
            .collect();
        assert_eq!(
            starts.len(),
            1,
            "row {row}: {} lines start at lane {lane}",
            starts.len()
        );
        match starts[0].kind {
            EdgeKind::In => return Some(row),
            _ => lane = starts[0].to,
        }
    }
}

/// Like [`follow`], with the lane the line comes from at the top of the row
/// where it ends.
fn follow_to_lane(rows: &[Row], mut row: usize, mut lane: u16) -> Option<(usize, u16)> {
    loop {
        row += 1;
        let r = rows.get(row)?;
        let e = r
            .edges
            .iter()
            .find(|e| matches!(e.kind, EdgeKind::Through | EdgeKind::In) && e.from == lane)?;
        match e.kind {
            EdgeKind::In => return Some((row, lane)),
            _ => lane = e.to,
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// Every loaded parent is reached by a continuous line or by a cut line
    /// (↓ at the child, ↑ at the parent); a line that runs past the last row
    /// leads to a parent that is not loaded.
    #[test]
    fn edges_join_each_child_to_its_parents((commits, cut_after) in history()) {
        let rows = layout(&commits, LayoutConfig { cut_after });
        let at = row_of(&commits);
        let mut cut_in_expected = vec![0usize; commits.len()];
        for (i, c) in commits.iter().enumerate() {
            let outs: Vec<_> = rows[i].edges.iter().filter(|e| e.kind == EdgeKind::Out).collect();
            let mut reached: Vec<Option<usize>> = outs.iter().map(|e| follow(&rows, i, e.to)).collect();
            let cuts = rows[i].edges.iter().filter(|e| e.kind == EdgeKind::CutOut).count();
            prop_assert_eq!(outs.len() + cuts, c.parents.len(), "row {}", i);
            let mut unreached = 0;
            for p in &c.parents {
                match at.get(p.as_str()) {
                    Some(&p) => {
                        if let Some(k) = reached.iter().position(|r| *r == Some(p)) {
                            reached.remove(k);
                        } else {
                            unreached += 1;
                            cut_in_expected[p] += 1;
                        }
                    }
                    None => {
                        // Not loaded: either cut or running off the bottom.
                        if let Some(k) = reached.iter().position(Option::is_none) {
                            reached.remove(k);
                        } else {
                            unreached += 1;
                        }
                    }
                }
            }
            prop_assert!(reached.is_empty(), "row {}: lines to {:?} are not parents", i, reached);
            prop_assert_eq!(unreached, cuts, "row {}", i);
        }
        for (p, expected) in cut_in_expected.iter().enumerate() {
            let got = rows[p].edges.iter().filter(|e| e.kind == EdgeKind::CutIn).count();
            prop_assert_eq!(got, *expected, "↑ arrows at row {}", p);
        }
    }

    /// No line passes straight through the vertex of another commit, and
    /// lines into and out of a vertex touch its lane.
    #[test]
    fn no_line_crosses_a_foreign_vertex((commits, cut_after) in history()) {
        let rows = layout(&commits, LayoutConfig { cut_after });
        for (i, r) in rows.iter().enumerate() {
            for e in &r.edges {
                match e.kind {
                    EdgeKind::Through => prop_assert!(
                        !(e.from == r.lane && e.to == r.lane),
                        "row {}: a line passes through the vertex", i
                    ),
                    EdgeKind::In => prop_assert_eq!(e.to, r.lane),
                    EdgeKind::Out | EdgeKind::CutOut | EdgeKind::CutIn => {
                        prop_assert_eq!(e.from, r.lane)
                    }
                }
            }
        }
    }

    /// Stable rows: feeding the history in blocks gives the same layout as
    /// feeding it at once, and rows emitted before the rest of the history
    /// arrives never change.
    #[test]
    fn blocks_give_the_same_rows_as_one_go(
        (commits, cut_after) in history(),
        blocks in proptest::collection::vec(1usize..15, 0..6),
    ) {
        let config = LayoutConfig { cut_after };
        let all = layout(&commits, config);
        prop_assert_eq!(&layout_in_blocks(&commits, config, &blocks), &all);

        let prefix = blocks.first().copied().unwrap_or(0).min(commits.len());
        let mut g = GraphLayout::new(config);
        for c in &commits[..prefix] {
            c.push_to(&mut g);
        }
        let early: Vec<Row> = std::iter::from_fn(|| g.pop_ready()).collect();
        prop_assert_eq!(&early[..], &all[..early.len()]);
    }

    /// Bounded lanes: a lane is never held by a line for more than
    /// `cut_after` rows without reaching a commit.
    #[test]
    fn lanes_are_bounded_by_the_window((commits, cut_after) in history()) {
        let rows = layout(&commits, LayoutConfig { cut_after });
        let width = rows.iter().map(Row::width).max().unwrap_or(0);
        for lane in 0..width {
            let mut run = 0u32;
            for (i, r) in rows.iter().enumerate() {
                let straight = r.edges.iter().any(|e| {
                    e.kind == EdgeKind::Through && e.from == lane && e.to == lane
                });
                run = if straight { run + 1 } else { 0 };
                prop_assert!(run <= cut_after, "lane {} held {} rows up to row {}", lane, run, i);
            }
        }
    }

    /// A stash keeps a lane of its own: the line from a stash never runs into
    /// its base straight from above, so the base is not drawn in the
    /// stash's lane (PRD 01, story 36).
    #[test]
    fn the_base_of_a_stash_is_not_in_the_stash_lane((commits, cut_after) in history()) {
        let rows = layout(&commits, LayoutConfig { cut_after });
        for (i, c) in commits.iter().enumerate().filter(|(_, c)| c.stash) {
            let outs: Vec<_> = rows[i].edges.iter().filter(|e| e.kind == EdgeKind::Out).collect();
            prop_assert!(outs.len() <= 1, "row {}: a stash has one line", i);
            let Some(out) = outs.first() else { continue };
            if let Some((row, lane)) = follow_to_lane(&rows, i, out.to) {
                prop_assert_ne!(lane, rows[row].lane, "row {}: the base of stash {} sits in its lane", row, c.id);
            }
        }
    }
}
