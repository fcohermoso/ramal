//! Histories written as text, one commit per line in `--date-order`
//! (children first): `M: A B` is commit M with parents A then B, and
//! `~S: B` is a stash S on base B.

#![allow(dead_code)]

use ramal_graph::{GraphLayout, LayoutConfig, Row, render_ascii};

#[derive(Clone, Debug)]
pub struct Commit {
    pub id: String,
    pub parents: Vec<String>,
    /// A stash: its only parent is its base.
    pub stash: bool,
}

impl Commit {
    pub fn push_to(&self, g: &mut GraphLayout<String>) {
        if self.stash {
            g.push_stash(self.id.clone(), self.parents[0].clone());
        } else {
            g.push(self.id.clone(), self.parents.iter().cloned());
        }
    }
}

pub fn parse(spec: &str) -> Vec<Commit> {
    spec.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| {
            let (id, parents) = l.split_once(':').unwrap_or((l, ""));
            let id = id.trim();
            Commit {
                id: id.trim_start_matches('~').to_string(),
                parents: parents.split_whitespace().map(String::from).collect(),
                stash: id.starts_with('~'),
            }
        })
        .collect()
}

/// Lays out the whole history in one go.
pub fn layout(commits: &[Commit], config: LayoutConfig) -> Vec<Row> {
    layout_in_blocks(commits, config, &[commits.len()])
}

/// Lays out the history feeding it in blocks of the given sizes (the rest at
/// the end), collecting rows as soon as they are ready.
pub fn layout_in_blocks(commits: &[Commit], config: LayoutConfig, blocks: &[usize]) -> Vec<Row> {
    let mut g = GraphLayout::new(config);
    let mut rows = Vec::new();
    let mut fed = 0;
    for &size in blocks {
        for c in &commits[fed..(fed + size).min(commits.len())] {
            c.push_to(&mut g);
        }
        fed = (fed + size).min(commits.len());
        while let Some(r) = g.pop_ready() {
            rows.push(r);
        }
    }
    for c in &commits[fed..] {
        c.push_to(&mut g);
    }
    g.finish();
    while let Some(r) = g.pop_ready() {
        rows.push(r);
    }
    rows
}

/// The picture with the commit names on the right.
pub fn picture(commits: &[Commit], rows: &[Row]) -> String {
    let names: Vec<String> = commits
        .iter()
        .map(|c| match c.stash {
            true => format!("{} (stash)", c.id),
            false => c.id.clone(),
        })
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    render_ascii(rows, &names)
}

pub struct Story {
    pub name: &'static str,
    /// `None` uses the production window.
    pub cut_after: Option<u32>,
    pub spec: &'static str,
}

/// The selected histories. Each spec is in `--date-order`.
pub const STORIES: &[Story] = &[
    Story {
        name: "linear",
        cut_after: None,
        spec: "D: C\nC: B\nB: A\nA:",
    },
    Story {
        name: "branch_and_merge",
        cut_after: None,
        spec: "M: C B\nC: A\nB: A\nA:",
    },
    Story {
        name: "merge_where_second_parent_is_older",
        cut_after: None,
        spec: "M: C B\nC: X\nX: A\nB: A\nA:",
    },
    Story {
        name: "octopus",
        cut_after: None,
        spec: "M: A B C\nC: R\nB: R\nA: R\nR:",
    },
    Story {
        name: "octopus_of_four",
        cut_after: None,
        spec: "M: A B C D\nD: R\nC: R\nB: R\nA: R\nR:",
    },
    Story {
        name: "criss_cross",
        cut_after: None,
        spec: "X: P Q\nY: Q P\nP: R\nQ: R\nR:",
    },
    Story {
        name: "diamond",
        cut_after: None,
        spec: "T: L R\nL: B\nR: B\nB:",
    },
    Story {
        name: "two_roots_interleaved",
        cut_after: None,
        spec: "A3: A2\nB2: B1\nA2: A1\nB1:\nA1:",
    },
    Story {
        name: "orphan_root_in_the_middle",
        cut_after: None,
        spec: "M2: M1\nP1:\nM1: M0\nM0:",
    },
    Story {
        name: "many_tips_on_one_base",
        cut_after: None,
        spec: "T1: B\nT2: B\nT3: B\nT4: B\nB: A\nA:",
    },
    Story {
        name: "branch_from_an_old_commit",
        cut_after: None,
        spec: "F: A\nM4: M3\nM3: M2\nM2: M1\nM1: A\nA:",
    },
    Story {
        name: "back_merge",
        cut_after: None,
        spec: "F3: F2 M2\nM2: M1\nF2: F1\nF1: M1\nM1: M0\nM0:",
    },
    Story {
        name: "merge_of_merges",
        cut_after: None,
        spec: "M3: M2 C\nC: B\nM2: M1 B\nB: A\nM1: A\nA:",
    },
    Story {
        name: "interleaved_feature_branches",
        cut_after: None,
        spec: "M2: M1 F2\nG2: G1\nM1: M0 G0\nF2: F1\nG1: G0\nF1: M0\nG0: M0\nM0:",
    },
    Story {
        name: "first_parent_already_awaited_on_the_right",
        cut_after: None,
        spec: "Y: B\nX: A\nB: A\nA:",
    },
    Story {
        name: "long_line_is_cut",
        cut_after: Some(3),
        spec: "F: A\nM6: M5\nM5: M4\nM4: M3\nM3: M2\nM2: M1\nM1: A\nA:",
    },
    Story {
        name: "cut_merge_parent",
        cut_after: Some(2),
        spec: "M: M3 F\nM3: M2\nM2: M1\nM1: F\nF: R\nR:",
    },
    Story {
        name: "cut_line_reaches_a_lane_tip",
        cut_after: Some(2),
        spec: "T: P\nS: Q\nQ: P\nQ2: Q3\nQ3: Q4\nP:\nQ4:",
    },
    Story {
        name: "unloaded_parents",
        cut_after: Some(2),
        spec: "M: A X\nA: Y\nB: Z",
    },
    Story {
        name: "colours_recycle",
        cut_after: None,
        spec: "M5: M4\nF2: F1\nM4: M3\nF1: M3\nM3: M2\nG2: G1\nM2: M1\nG1: M1\nM1:",
    },
    Story {
        name: "wide_fan_out",
        cut_after: None,
        spec: "T01: P01\nT02: P02\nT03: P03\nT04: P04\nT05: P05\nT06: P06\nT07: P07\nT08: P08\nT09: P09\nT10: P10\nT11: P11\nT12: P12\nT13: P13\nP01: B\nP02: B\nP03: B\nP04: B\nP05: B\nP06: B\nP07: B\nP08: B\nP09: B\nP10: B\nP11: B\nP12: B\nP13: B\nB:",
    },
];

/// Histories with stashes (PRD 01, stories 36 and 37). Not compared with
/// neo, which draws stashes otherwise.
pub const STASH_STORIES: &[Story] = &[
    Story {
        name: "stash_on_head",
        cut_after: None,
        spec: "~S: H\nH: A\nA:",
    },
    Story {
        name: "stash_on_an_older_commit",
        cut_after: None,
        spec: "H2: H1\nH1: B\n~S: B\nB: A\nA:",
    },
    Story {
        name: "two_stashes_on_one_base",
        cut_after: None,
        spec: "~S0: H\n~S1: H\nH: A\nA:",
    },
    Story {
        name: "stash_whose_base_is_not_loaded",
        cut_after: None,
        spec: "~S: X\nH: A\nA:",
    },
    Story {
        name: "stash_whose_base_is_far",
        cut_after: Some(2),
        spec: "~S: A\nH4: H3\nH3: H2\nH2: H1\nH1: A\nA:",
    },
    Story {
        name: "stash_on_a_side_branch",
        cut_after: None,
        spec: "M: C F\n~S: F\nC: A\nF: A\nA:",
    },
    Story {
        name: "stash_on_a_base_its_branch_already_awaits",
        cut_after: None,
        spec: "H: B\n~S: B\nB: A\nA:",
    },
];
