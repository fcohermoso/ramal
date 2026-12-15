//! Which refs a history starts from (PRD stories 22 and 23): all the
//! branches or one, with the remote branches or without them.

use std::sync::mpsc;
use std::time::Duration;

use ramal_core::{BranchFilter, History, HistoryConfig, LoadEvent, RepoSession};
use ramal_git::{RefKind, Repo};
use ramal_test_support::TestRepo;

fn load(repo: &TestRepo, branch: BranchFilter, remotes: bool) -> History {
    let mut session = RepoSession::new(Repo::open(repo.git_exe(), repo.path()).unwrap());
    let (tx, rx) = mpsc::channel();
    let config = HistoryConfig {
        branch,
        remotes,
        ..HistoryConfig::default()
    };
    session.load_history(config, move |e| {
        let _ = tx.send(e);
    });
    loop {
        match rx.recv_timeout(Duration::from_secs(60)).expect("no event") {
            LoadEvent::Snapshot(h) if h.is_complete() => return h,
            LoadEvent::Snapshot(_) => {}
            LoadEvent::Failed(e) => panic!("load failed: {e}"),
        }
    }
}

fn subjects(h: &History) -> Vec<&str> {
    (0..h.len()).map(|r| h.subject(r)).collect()
}

/// `base` ← `topic work` (topic), `base` ← `main work` (main, HEAD) and
/// `base` ← `remote work` (only origin/feature).
fn repo() -> TestRepo {
    let mut t = TestRepo::new();
    t.commit("base");
    t.branch("topic");
    t.branch("tmp");
    t.checkout("topic");
    t.commit("topic work");
    t.checkout("tmp");
    let remote = t.commit("remote work");
    t.remote_branch("feature", &remote);
    t.checkout("main");
    t.git(&["branch", "-q", "-D", "tmp"]);
    t.commit("main work");
    t
}

fn branch(name: &str) -> BranchFilter {
    BranchFilter::One(name.to_string())
}

#[test]
fn all_the_branches_with_the_remote_ones_by_default() {
    let t = repo();
    let c = HistoryConfig::default();
    assert_eq!((c.branch, c.remotes), (BranchFilter::All, true));
    let h = load(&t, BranchFilter::All, true);
    assert_eq!(
        subjects(&h),
        ["main work", "remote work", "topic work", "base"]
    );
    assert_eq!(h.branch(), None);
}

#[test]
fn without_remotes_neither_their_commits_nor_their_labels_show() {
    let t = repo();
    t.remote_branch("main", "main");
    let h = load(&t, BranchFilter::All, false);
    assert_eq!(subjects(&h), ["main work", "topic work", "base"]);
    assert!(h.refs().refs.iter().all(|r| r.kind != RefKind::Remote));
}

#[test]
fn one_branch_shows_what_it_reaches() {
    let t = repo();
    let h = load(&t, branch("refs/heads/topic"), true);
    assert_eq!(subjects(&h), ["topic work", "base"]);
    assert_eq!(h.branch(), Some("refs/heads/topic"));
    let h = load(&t, branch("refs/remotes/origin/feature"), true);
    assert_eq!(subjects(&h), ["remote work", "base"]);
}

#[test]
fn the_current_branch_is_the_one_head_is_on() {
    let t = repo();
    // Even with a tag of the same name.
    t.tag("main");
    let h = load(&t, BranchFilter::Current, true);
    assert_eq!(subjects(&h), ["main work", "base"]);
    assert_eq!(h.branch(), Some("refs/heads/main"));

    t.git(&["checkout", "-q", "--detach"]);
    let h = load(&t, BranchFilter::Current, true);
    assert_eq!((h.len(), h.branch()), (4, None), "detached: all of them");

    let empty = TestRepo::new();
    let h = load(&empty, BranchFilter::Current, true);
    assert_eq!((h.len(), h.branch()), (0, None));
}

#[test]
fn a_branch_that_is_gone_falls_back_to_all() {
    let t = repo();
    let h = load(&t, branch("refs/heads/gone"), true);
    assert_eq!((h.len(), h.branch()), (4, None));
    // A remote branch cannot be picked while they are hidden.
    let h = load(&t, branch("refs/remotes/origin/feature"), false);
    assert_eq!((h.len(), h.branch()), (3, None));
}
