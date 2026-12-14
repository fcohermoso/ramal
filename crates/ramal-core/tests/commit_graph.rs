//! The "Acelera este repo" advice (PRD story 25): offered for a large repo
//! without a commit-graph, never when `core.commitGraph=false`, and the
//! file is written only when the user accepts.

use ramal_core::RepoSession;
use ramal_git::Repo;
use ramal_test_support::TestRepo;

/// Commits from which a repo counts as large, scaled down for the tests.
const LARGE: usize = 5;

fn repo_with(commits: usize) -> TestRepo {
    let mut r = TestRepo::new();
    for i in 0..commits {
        r.commit(&format!("c{i}"));
    }
    r
}

fn open(repo: &TestRepo) -> RepoSession {
    RepoSession::new(Repo::open(repo.git_exe(), repo.path()).unwrap())
}

#[test]
fn a_large_repo_without_commit_graph_gets_the_advice() {
    let repo = repo_with(LARGE + 1);
    assert!(open(&repo).should_offer_commit_graph(LARGE).unwrap());
}

#[test]
fn a_small_repo_does_not() {
    let repo = repo_with(LARGE);
    assert!(!open(&repo).should_offer_commit_graph(LARGE).unwrap());
}

#[test]
fn an_empty_repo_does_not() {
    let repo = TestRepo::new();
    assert!(!open(&repo).should_offer_commit_graph(0).unwrap());
}

#[test]
fn asking_never_writes_and_accepting_does() {
    let repo = repo_with(LARGE + 1);
    let session = open(&repo);
    for _ in 0..2 {
        assert!(session.should_offer_commit_graph(LARGE).unwrap());
    }
    session.write_commit_graph().unwrap();
    assert!(!session.should_offer_commit_graph(LARGE).unwrap());
}

#[test]
fn core_commit_graph_false_is_respected() {
    let repo = repo_with(LARGE + 1);
    repo.git(&["config", "core.commitGraph", "false"]);
    assert!(!open(&repo).should_offer_commit_graph(LARGE).unwrap());
}
