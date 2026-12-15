//! Refreshing after a change outside Ramal (#13, PRD story 47): the
//! history reloads as far as it had been read, and the view stays on the
//! commits the user was looking at, found by hash.

use std::sync::mpsc;
use std::time::Duration;

use ramal_core::{Anchor, History, HistoryConfig, LoadEvent, RepoSession};
use ramal_git::Repo;
use ramal_test_support::{TestRepo, generate_history};

const WAIT: Duration = Duration::from_secs(60);

fn open(repo: &TestRepo) -> RepoSession {
    RepoSession::new(Repo::open(repo.git_exe(), repo.path()).unwrap())
}

/// Loads with `config` and returns the history once it stops growing.
fn settled(session: &mut RepoSession, config: HistoryConfig) -> History {
    let (tx, rx) = mpsc::channel();
    session.load_history(config, move |e| {
        let _ = tx.send(e);
    });
    let mut last = None;
    loop {
        let wait = if last.is_some() {
            Duration::from_millis(500)
        } else {
            WAIT
        };
        match rx.recv_timeout(wait) {
            Ok(LoadEvent::Snapshot(h)) => last = Some(h),
            Ok(LoadEvent::Failed(e)) => panic!("load failed: {e}"),
            Err(_) => return last.expect("no snapshot"),
        }
    }
}

fn small() -> HistoryConfig {
    HistoryConfig {
        initial: 20,
        more: 10,
        ..HistoryConfig::default()
    }
}

fn linear(commits: usize) -> TestRepo {
    let mut r = TestRepo::new();
    for i in 0..commits {
        r.commit(&format!("c{i}"));
    }
    r
}

#[test]
fn a_refresh_reloads_as_many_rows_as_were_loaded() {
    let mut repo = linear(60);
    let mut session = open(&repo);
    let first = settled(&mut session, small());
    assert_eq!(first.len(), 20);
    repo.commit("new");
    let again = settled(&mut session, small().keeping(45));
    assert!(again.len() >= 45, "{}", again.len());
    assert!(!again.is_complete());
}

#[test]
fn a_new_commit_keeps_the_view_on_the_same_commits() {
    let mut repo = linear(30);
    let mut session = open(&repo);
    let before = settled(&mut session, HistoryConfig::default());
    let anchor = Anchor::capture(&before, 10..20, Some(12));
    repo.commit("from the terminal");
    let after = settled(&mut session, HistoryConfig::default());
    let p = anchor.resolve(&after);
    assert_eq!(p.top_row, 11);
    assert_eq!(p.open_row, Some(13));
    assert_eq!(after.hash(11), before.hash(10));
}

#[test]
fn an_amended_top_commit_closes_its_detail_and_keeps_the_place() {
    let repo = linear(10);
    let mut session = open(&repo);
    let before = settled(&mut session, HistoryConfig::default());
    let anchor = Anchor::capture(&before, 0..5, Some(0));
    repo.git(&["commit", "-q", "--amend", "--allow-empty", "-m", "amended"]);
    let after = settled(&mut session, HistoryConfig::default());
    let p = anchor.resolve(&after);
    assert_eq!(p.top_row, 0);
    assert_eq!(p.open_row, None, "the amended commit is gone");
}

#[test]
fn a_reset_moves_the_view_up_with_its_commits() {
    let repo = linear(30);
    let mut session = open(&repo);
    let before = settled(&mut session, HistoryConfig::default());
    let anchor = Anchor::capture(&before, 8..16, Some(9));
    repo.git(&["reset", "-q", "--hard", "HEAD~3"]);
    let after = settled(&mut session, HistoryConfig::default());
    let p = anchor.resolve(&after);
    assert_eq!(p.top_row, 5);
    assert_eq!(p.open_row, Some(6));
}

#[test]
fn when_every_visible_commit_is_gone_the_view_goes_to_the_top() {
    let repo = linear(10);
    repo.git(&["checkout", "-q", "-b", "gone"]);
    let mut repo = repo;
    for i in 0..5 {
        repo.commit(&format!("g{i}"));
    }
    let mut session = open(&repo);
    let before = settled(&mut session, HistoryConfig::default());
    let anchor = Anchor::capture(&before, 0..3, None);
    repo.git(&["checkout", "-q", "main"]);
    repo.git(&["branch", "-q", "-D", "gone"]);
    let after = settled(&mut session, HistoryConfig::default());
    assert_eq!(anchor.resolve(&after).top_row, 0);
}

#[test]
fn rows_past_what_is_loaded_keep_their_place() {
    // The anchor still works when the visible rows are past the first page
    // of the new load: the refresh loads as far as before.
    let mut repo = TestRepo::new();
    generate_history(&repo, 200, 7);
    let mut session = open(&repo);
    let before = settled(&mut session, small().keeping(150));
    let anchor = Anchor::capture(&before, 130..140, None);
    repo.commit("new");
    let after = settled(&mut session, small().keeping(before.len()));
    assert_eq!(after.hash(anchor.resolve(&after).top_row), before.hash(130));
}
