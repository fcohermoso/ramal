//! The port of neo's layout as an oracle over the selected histories: every
//! row where Ramal places a commit in another lane than neo must be listed
//! in `ACCEPTED` with the reason (PRD, "Decisiones de tests").

mod common;
mod neo;

use std::fmt::Write as _;

use common::{STORIES, Story, layout, parse};
use ramal_graph::{DEFAULT_CUT_AFTER, LayoutConfig};

fn neo_input(spec: &str) -> Vec<(String, Vec<String>)> {
    parse(spec).into_iter().map(|c| (c.id, c.parents)).collect()
}

fn compare(story: &Story) -> (Vec<&'static str>, String) {
    let commits = parse(story.spec);
    let ours = layout(
        &commits,
        LayoutConfig {
            cut_after: story.cut_after.unwrap_or(DEFAULT_CUT_AFTER),
        },
    );
    let theirs = neo::compute_graph_layout(&neo_input(story.spec));
    let mut differ = Vec::new();
    let mut table = String::new();
    for (i, c) in commits.iter().enumerate() {
        let (n, r) = (theirs.vertices[i], &ours[i]);
        let same = n.x == usize::from(r.lane);
        if !same {
            differ.push(&*c.id.clone().leak());
        }
        let mark = if same { "" } else { "  ≠" };
        let _ = writeln!(
            table,
            "{:<4} neo {} c{:<2} ramal {} c{:<2}{mark}",
            c.id, n.x, n.colour, r.lane, r.colour
        );
    }
    (differ, table)
}

/// Rows whose lane differs from neo, reviewed and accepted.
const ACCEPTED: &[(&str, &[&str], &str)] = &[
    (
        "long_line_is_cut",
        &["M6", "M5", "M4", "M3", "M2", "M1"],
        "F's line to A crosses more than N rows, so it is cut (↓ at F, ↑ at A) and \
         frees lane 0: the trunk takes it. neo keeps the line and pushes the trunk to \
         lane 1 (ADR 0001, PRD story 18).",
    ),
    (
        "cut_line_reaches_a_lane_tip",
        &["S", "Q", "Q2", "Q3", "P", "Q4"],
        "The lines T→P and Q→P are cut, so lane 0 is free for S and its chain, and P \
         arrives (↑) in the first free lane. neo holds lanes for both lines (ADR 0001).",
    ),
];

#[test]
fn ramal_places_commits_like_neo_except_for_the_accepted_differences() {
    let mut report = String::new();
    let mut unexpected = Vec::new();
    for story in STORIES {
        let (differ, table) = compare(story);
        let accepted = ACCEPTED
            .iter()
            .find(|a| a.0 == story.name)
            .map_or(&[][..], |a| a.1);
        if differ != accepted {
            unexpected.push(format!(
                "{}: differ {:?}, accepted {:?}",
                story.name, differ, accepted
            ));
        }
        let _ = writeln!(report, "## {}\n{table}", story.name);
    }
    insta::assert_snapshot!(report);
    assert!(unexpected.is_empty(), "{}", unexpected.join("\n"));
}
