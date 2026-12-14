//! Loading the history of real repositories into the column model.

use std::sync::mpsc;
use std::time::Duration;

use ramal_core::{History, HistoryConfig, LoadEvent, ParentRef, RepoSession};
use ramal_git::{RefKind, Repo};
use ramal_graph::render_ascii;
use ramal_test_support::{TestRepo, generate_history};

const WAIT: Duration = Duration::from_secs(60);

fn open(repo: &TestRepo) -> RepoSession {
    RepoSession::new(Repo::open(repo.git_exe(), repo.path()).unwrap())
}

/// Starts a load and returns the receiver of its events.
fn start(session: &mut RepoSession, config: HistoryConfig) -> mpsc::Receiver<LoadEvent> {
    let (tx, rx) = mpsc::channel();
    session.load_history(config, move |e| {
        let _ = tx.send(e);
    });
    rx
}

/// Waits for the next snapshot with at least `rows` rows, or the last one.
fn snapshot_with(rx: &mpsc::Receiver<LoadEvent>, rows: usize) -> History {
    loop {
        match rx.recv_timeout(WAIT).expect("no event") {
            LoadEvent::Snapshot(h) if h.len() >= rows || h.is_complete() => return h,
            LoadEvent::Snapshot(_) => {}
            LoadEvent::Failed(e) => panic!("load failed: {e}"),
        }
    }
}

fn complete(rx: &mpsc::Receiver<LoadEvent>) -> History {
    loop {
        let h = snapshot_with(rx, usize::MAX);
        if h.is_complete() {
            return h;
        }
    }
}

fn story_repo() -> TestRepo {
    let mut r = TestRepo::new();
    r.commit("root");
    r.branch("topic");
    r.checkout("topic");
    r.commit_as("Ana Ñ", "ana@ex.com", "topic work");
    r.checkout("main");
    r.commit("main work");
    r.merge(&["topic"], "Merge topic");
    r.annotated_tag("v1", "release 1");
    r.commit("after release");
    r
}

#[test]
fn loads_every_column_of_a_small_history() {
    let repo = story_repo();
    let mut session = open(&repo);
    let h = complete(&start(&mut session, HistoryConfig::default()));
    assert_eq!(h.len(), 5);

    let expected = repo.git(&[
        "log",
        "--date-order",
        "--branches",
        "--tags",
        "--format=%H %s",
    ]);
    let got: Vec<String> = (0..h.len())
        .map(|r| format!("{} {}", h.hash(r), h.subject(r)))
        .collect();
    assert_eq!(got, expected.lines().collect::<Vec<_>>());

    let topic = (0..h.len())
        .find(|&r| h.subject(r) == "topic work")
        .unwrap();
    assert_eq!(h.author(topic), ("Ana Ñ", "ana@ex.com"));
    assert_eq!(h.author_time(topic), h.commit_time(topic));

    let merge = (0..h.len())
        .find(|&r| h.subject(r) == "Merge topic")
        .unwrap();
    let parents: Vec<ParentRef> = h.parents(merge).collect();
    let subjects: Vec<&str> = parents
        .iter()
        .map(|p| match p {
            ParentRef::Loaded(r) => h.subject(*r as usize),
            ParentRef::NotLoaded => "?",
        })
        .collect();
    assert_eq!(subjects, ["main work", "topic work"]);
    let root = (0..h.len()).find(|&r| h.subject(r) == "root").unwrap();
    assert_eq!(h.parents(root).count(), 0);

    assert_eq!(h.head_row(), Some(0));
    let tags: Vec<_> = h
        .refs_at(merge)
        .iter()
        .map(|r| (r.kind, r.name.as_str()))
        .collect();
    assert_eq!(tags, [(RefKind::Tag, "v1")]);
    assert_eq!(h.find(&h.hash(topic)), Some(topic));
}

#[test]
fn graph_rows_are_stored_with_the_history() {
    let repo = story_repo();
    let mut session = open(&repo);
    let h = complete(&start(&mut session, HistoryConfig::default()));
    let rows: Vec<_> = (0..h.len()).map(|r| h.graph_row(r)).collect();
    let names: Vec<&str> = (0..h.len()).map(|r| h.subject(r)).collect();
    insta::assert_snapshot!(render_ascii(&rows, &names));
}

#[test]
fn opens_with_a_first_page_and_loads_more_on_demand() {
    let repo = TestRepo::new();
    generate_history(&repo, 1_000, 3);
    let mut session = open(&repo);
    let config = HistoryConfig {
        initial: 300,
        more: 100,
        ..HistoryConfig::default()
    };
    let rx = start(&mut session, config);

    let first = snapshot_with(&rx, 300);
    assert_eq!(first.len(), 300);
    assert!(!first.is_complete());
    // Nothing else arrives until more is requested.
    assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());

    session.load_more();
    let second = snapshot_with(&rx, 400);
    assert_eq!(second.len(), 400);
    // Stable rows: what was already shown did not change.
    for r in 0..first.len() {
        assert_eq!(first.hash(r), second.hash(r));
        assert_eq!(first.graph_row(r), second.graph_row(r));
    }
    // A parent beyond the first page is not loaded in the old snapshot...
    let (child, parent) = (0..first.len())
        .flat_map(|r| second.parents(r).map(move |p| (r, p)))
        .find_map(|(r, p)| match p {
            ParentRef::Loaded(p) if p as usize >= 300 => Some((r, p)),
            _ => None,
        })
        .expect("some commit of the first page has a parent in the second");
    assert!(first.parents(child).any(|p| p == ParentRef::NotLoaded));
    assert!(!first.parents(child).any(|p| p == ParentRef::Loaded(parent)));

    session.load_all();
    let all = complete(&rx);
    assert_eq!(all.len(), 1_000);
    assert!((0..all.len()).all(|r| all.parents(r).all(|p| p != ParentRef::NotLoaded)));
}

#[test]
fn a_new_load_discards_the_old_one() {
    let repo = TestRepo::new();
    generate_history(&repo, 2_000, 5);
    let mut session = open(&repo);
    let old = start(&mut session, HistoryConfig::default());
    let first = snapshot_with(&old, 1);
    let new = start(
        &mut session,
        HistoryConfig {
            initial: usize::MAX,
            ..HistoryConfig::default()
        },
    );
    let done = complete(&new);
    assert_eq!(done.len(), 2_000);
    assert!(done.generation() > first.generation());
    // The old load stops: its channel closes without more snapshots.
    while let Ok(e) = old.recv_timeout(WAIT) {
        if let LoadEvent::Snapshot(h) = e {
            assert_eq!(h.generation(), first.generation());
            assert!(!h.is_complete(), "the old load kept going");
        }
    }
}

#[test]
fn a_repo_without_commits_loads_an_empty_history() {
    let repo = TestRepo::new();
    let mut session = open(&repo);
    let h = complete(&start(&mut session, HistoryConfig::default()));
    assert_eq!(h.len(), 0);
    assert_eq!(h.head_row(), None);
}

#[test]
fn git_failures_are_reported() {
    let repo = TestRepo::new();
    let mut session = open(&repo);
    std::fs::remove_dir_all(repo.path().join(".git")).unwrap();
    let rx = start(&mut session, HistoryConfig::default());
    match rx.recv_timeout(WAIT).expect("no event") {
        LoadEvent::Failed(_) => {}
        LoadEvent::Snapshot(h) => panic!("expected a failure, got {} rows", h.len()),
    }
}

#[test]
fn the_model_fits_the_memory_budget() {
    let repo = TestRepo::new();
    generate_history(&repo, 20_000, 9);
    let mut session = open(&repo);
    let h = complete(&start(
        &mut session,
        HistoryConfig {
            initial: usize::MAX,
            ..HistoryConfig::default()
        },
    ));
    assert_eq!(h.len(), 20_000);
    let budget = ramal_core::memory_budget(h.len());
    assert!(
        h.heap_bytes() <= budget,
        "{} bytes > budget {budget}",
        h.heap_bytes()
    );
    assert_eq!(ramal_core::memory_budget(175_000), 64 * 1024 * 1024);
}

#[test]
fn the_snapshot_knows_the_current_branch() {
    let repo = story_repo();
    let mut session = open(&repo);
    let h = complete(&start(&mut session, HistoryConfig::default()));
    assert_eq!(h.current_branch(), Some("main"));

    repo.git(&["checkout", "-q", "--detach", "HEAD~1"]);
    let h = complete(&start(&mut session, HistoryConfig::default()));
    assert_eq!(h.current_branch(), None);
    assert_eq!(h.head_row(), Some(1));
}
