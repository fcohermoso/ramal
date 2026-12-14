//! The commit-graph file decides whether a large repo opens in under a
//! second (research/backend-git). Ramal detects it, respects
//! `core.commitGraph=false` and writes it only when asked (PRD story 25).

use ramal_git::{CommitGraph, Repo};
use ramal_test_support::TestRepo;

fn open(r: &TestRepo) -> Repo {
    Repo::open(r.git_exe(), r.path()).unwrap()
}

fn small_repo() -> TestRepo {
    let mut r = TestRepo::new();
    r.commit("a");
    r.commit("b");
    r
}

#[test]
fn a_fresh_repo_has_no_commit_graph_and_may_get_one() {
    let r = small_repo();
    assert_eq!(
        open(&r).commit_graph().unwrap(),
        CommitGraph {
            present: false,
            enabled: true
        }
    );
}

#[test]
fn writing_the_commit_graph_makes_it_present() {
    let r = small_repo();
    let repo = open(&r);
    repo.write_commit_graph().unwrap();
    assert!(repo.commit_graph().unwrap().present);
}

#[test]
fn a_split_commit_graph_chain_counts_as_present() {
    let r = small_repo();
    r.git(&["commit-graph", "write", "--reachable", "--split"]);
    assert!(open(&r).commit_graph().unwrap().present);
}

#[test]
fn core_commit_graph_false_disables_it() {
    let r = small_repo();
    r.git(&["config", "core.commitGraph", "false"]);
    assert!(!open(&r).commit_graph().unwrap().enabled);
    r.git(&["config", "core.commitGraph", "yes"]);
    assert!(open(&r).commit_graph().unwrap().enabled);
}

#[test]
fn it_is_found_from_a_linked_worktree() {
    let r = small_repo();
    r.git(&["commit-graph", "write", "--reachable"]);
    let wt = tempfile::tempdir().unwrap();
    let wt_path = wt.path().join("wt");
    r.git(&[
        "worktree",
        "add",
        "-q",
        wt_path.to_str().unwrap(),
        "-b",
        "w",
    ]);
    let repo = Repo::open(r.git_exe(), &wt_path).unwrap();
    assert!(repo.commit_graph().unwrap().present);
}
