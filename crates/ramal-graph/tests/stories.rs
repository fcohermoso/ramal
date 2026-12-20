//! ASCII snapshots of selected histories (PRD, "Decisiones de tests"). The
//! same histories, but those with stashes, feed the neo oracle in
//! `neo_oracle.rs`.

mod common;

use common::{layout, parse, picture};
use ramal_graph::LayoutConfig;

pub use common::{STASH_STORIES, STORIES};

fn story(name: &str) -> String {
    let s = STORIES
        .iter()
        .chain(STASH_STORIES)
        .find(|s| s.name == name)
        .unwrap();
    let commits = parse(s.spec);
    let config = LayoutConfig {
        cut_after: s.cut_after.unwrap_or(ramal_graph::DEFAULT_CUT_AFTER),
    };
    picture(&commits, &layout(&commits, config))
}

macro_rules! stories {
    ($($name:ident),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                insta::assert_snapshot!(story(stringify!($name)));
            }
        )*

        #[test]
        fn every_story_has_a_snapshot_test() {
            let tested = [$(stringify!($name)),*];
            for s in STORIES.iter().chain(STASH_STORIES) {
                assert!(tested.contains(&s.name), "story {} has no test", s.name);
            }
        }
    };
}

stories!(
    linear,
    branch_and_merge,
    merge_where_second_parent_is_older,
    octopus,
    octopus_of_four,
    criss_cross,
    diamond,
    two_roots_interleaved,
    orphan_root_in_the_middle,
    many_tips_on_one_base,
    branch_from_an_old_commit,
    back_merge,
    merge_of_merges,
    interleaved_feature_branches,
    first_parent_already_awaited_on_the_right,
    long_line_is_cut,
    cut_merge_parent,
    cut_line_reaches_a_lane_tip,
    unloaded_parents,
    colours_recycle,
    wide_fan_out,
    stash_on_head,
    stash_on_an_older_commit,
    two_stashes_on_one_base,
    stash_whose_base_is_not_loaded,
    stash_whose_base_is_far,
    stash_on_a_side_branch,
    stash_on_a_base_its_branch_already_awaits,
);
