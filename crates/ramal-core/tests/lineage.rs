//! Ancestry over the loaded rows (PRD 02, stories 28 and 34): what HEAD
//! reaches, to dim the rest, and the children of a commit, to go up the
//! graph from the detail.

use std::sync::mpsc;
use std::time::Duration;

use ramal_core::lineage::{self, Lineage};
use ramal_core::{History, HistoryConfig, LoadEvent, RepoSession};
use ramal_git::Repo;
use ramal_test_support::TestRepo;

/// A graph as rows, top (newest) first, each with its parents.
fn graph<'a>(rows: &'a [&'a [usize]]) -> impl Fn(usize) -> Vec<usize> + 'a {
    move |r| rows[r].to_vec()
}

///   0  topic tip      (parent 2)
///   1  merge on main  (parents 3, 2)
///   2  topic          (parent 4)
///   3  main           (parent 4)
///   4  root
const MERGED: &[&[usize]] = &[&[2], &[3, 2], &[4], &[4], &[]];

#[test]
fn head_reaches_its_parents_and_theirs() {
    let reached = lineage::ancestors(MERGED.len(), Some(1), graph(MERGED));
    assert_eq!(reached, [false, true, true, true, true]);
    let reached = lineage::ancestors(MERGED.len(), Some(3), graph(MERGED));
    assert_eq!(reached, [false, false, false, true, true]);
}

#[test]
fn without_head_in_the_rows_nothing_is_reached() {
    assert_eq!(
        lineage::ancestors(MERGED.len(), None, graph(MERGED)),
        [false; 5]
    );
}

#[test]
fn children_are_the_rows_above_with_it_as_a_parent_nearest_first() {
    assert_eq!(lineage::children(2, graph(MERGED)), [1, 0]);
    assert_eq!(lineage::children(4, graph(MERGED)), [3, 2]);
    assert!(lineage::children(0, graph(MERGED)).is_empty());
}

#[test]
fn the_main_child_follows_the_first_parent() {
    // 2 is the first parent of 0 and the second of 1.
    assert_eq!(lineage::main_child(2, graph(MERGED)), Some(0));
    assert_eq!(lineage::other_child(2, graph(MERGED)), Some(1));
    // Of 3, only 1 has it, as first parent.
    assert_eq!(lineage::main_child(3, graph(MERGED)), Some(1));
    assert_eq!(lineage::other_child(3, graph(MERGED)), None);
    // Both children of the root have it as first parent: the nearest.
    assert_eq!(lineage::main_child(4, graph(MERGED)), Some(3));
    assert_eq!(lineage::other_child(4, graph(MERGED)), Some(2));
}

#[test]
fn a_child_that_only_merges_it_is_still_a_way_up() {
    // 1 merges 2 (second parent); 0 has another parent.
    let rows: &[&[usize]] = &[&[3], &[3, 2], &[3], &[]];
    assert_eq!(lineage::main_child(2, graph(rows)), Some(1));
    assert_eq!(lineage::other_child(2, graph(rows)), None);
}

fn load(repo: &TestRepo) -> History {
    let mut s = RepoSession::new(Repo::open(repo.git_exe(), repo.path()).unwrap());
    let (tx, rx) = mpsc::channel();
    s.load_history(HistoryConfig::default(), move |e| {
        let _ = tx.send(e);
    });
    loop {
        match rx.recv_timeout(Duration::from_secs(60)).unwrap() {
            LoadEvent::Snapshot(h) if h.is_complete() => return h,
            LoadEvent::Snapshot(_) => {}
            LoadEvent::Failed(e) => panic!("{e}"),
        }
    }
}

#[test]
fn in_a_repo_what_head_lacks_is_the_other_branch_and_its_stash() {
    let mut r = TestRepo::new();
    r.commit("first");
    r.branch("topic");
    r.checkout("topic");
    r.commit("topic work");
    r.write("wip.txt", "wip\n");
    r.git(&["add", "wip.txt"]);
    r.stash("on topic", false);
    r.checkout("main");
    r.commit("main work");
    let h = load(&r);
    let subjects: Vec<_> = (0..h.len()).map(|i| h.subject(i).to_string()).collect();
    let reached = h.head_ancestry();
    let lacking: Vec<_> = (0..h.len())
        .filter(|&i| !reached[i])
        .map(|i| subjects[i].clone())
        .collect();
    assert_eq!(lacking.len(), 2, "{subjects:?}");
    assert!(lacking.contains(&"topic work".to_string()), "{lacking:?}");
    let first = subjects.iter().position(|s| s == "first").unwrap();
    assert!(reached[first]);
    let mut children: Vec<_> = h
        .children(first)
        .into_iter()
        .map(|i| subjects[i].as_str())
        .collect();
    children.sort();
    assert_eq!(children, ["main work", "topic work"]);
    assert!(h.main_child(first).is_some() && h.other_child(first).is_some());
}

#[test]
fn drop_is_blocked_by_what_the_loaded_rows_show() {
    use ramal_git::DropBlocked::*;
    let count = |r: usize| MERGED[r].len();
    let blocked = |head, row| lineage::drop_blocked(Some(head), row, graph(MERGED), count, true);
    // From the topic tip: its own commits, the root too.
    assert_eq!(blocked(0, 0), None);
    assert_eq!(blocked(0, 2), None);
    assert_eq!(blocked(0, 4), None);
    assert_eq!(blocked(0, 3), Some(NotInHistory));
    // From the merge on main.
    assert_eq!(blocked(1, 1), Some(Merge));
    assert_eq!(blocked(1, 2), Some(MergesAfter));
    assert_eq!(blocked(1, 3), Some(MergesAfter));
    // The only commit of the branch.
    let solo: &[&[usize]] = &[&[]];
    assert_eq!(
        lineage::drop_blocked(Some(0), 0, graph(solo), |_| 0, true),
        Some(OnlyCommit)
    );
    // Without HEAD in the rows, or with only first parents, an unreached
    // commit is left to git; a merge is a merge anyway.
    assert_eq!(
        lineage::drop_blocked(None, 2, graph(MERGED), count, true),
        None
    );
    assert_eq!(
        lineage::drop_blocked(None, 1, graph(MERGED), count, true),
        Some(Merge)
    );
    assert_eq!(blocked(0, 3), Some(NotInHistory));
    assert_eq!(
        lineage::drop_blocked(Some(0), 3, graph(MERGED), count, false),
        None
    );
}

#[test]
fn a_rebase_target_in_head_is_one_head_reaches() {
    assert!(lineage::reaches(Some(1), 3, graph(MERGED)));
    assert!(lineage::reaches(Some(1), 1, graph(MERGED)));
    assert!(!lineage::reaches(Some(0), 3, graph(MERGED)));
    assert!(!lineage::reaches(None, 3, graph(MERGED)));
}
