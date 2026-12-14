//! Ref labels of a row (PRD stories 12-13) and the date column.

use std::sync::mpsc;
use std::time::Duration;

use ramal_core::{History, HistoryConfig, LoadEvent, RepoSession};
use ramal_git::Repo;
use ramal_test_support::{EPOCH, TestRepo};
use ramal_ui::labels::{LabelKind, RefLabel, format_date, row_labels};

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

fn label(kind: LabelKind, text: &str, current: bool) -> RefLabel {
    RefLabel {
        kind,
        text: text.to_string(),
        current,
    }
}

#[test]
fn the_current_branch_comes_first_then_branches_remotes_and_tags() {
    let mut r = TestRepo::new();
    r.commit("a");
    r.tag("v1");
    r.branch("zeta");
    r.branch("alpha");
    r.remote_branch("main", "HEAD");
    let h = load(&r);
    assert_eq!(
        row_labels(&h, 0),
        vec![
            label(LabelKind::Branch, "main", true),
            label(LabelKind::Branch, "alpha", false),
            label(LabelKind::Branch, "zeta", false),
            label(LabelKind::Remote, "origin/main", false),
            label(LabelKind::Tag, "v1", false),
        ]
    );
}

#[test]
fn a_detached_head_has_no_current_branch() {
    let mut r = TestRepo::new();
    r.commit("a");
    r.git(&["checkout", "-q", "--detach"]);
    let h = load(&r);
    assert_eq!(
        row_labels(&h, 0),
        vec![label(LabelKind::Branch, "main", false)]
    );
}

#[test]
fn dates_are_shown_as_date_and_time_in_the_given_zone() {
    // EPOCH is 2023-11-14 22:13:20 UTC.
    assert_eq!(
        format_date(EPOCH, &jiff::tz::TimeZone::UTC),
        "14 Nov 2023 22:13"
    );
    let madrid = jiff::tz::TimeZone::get("Europe/Madrid").unwrap();
    assert_eq!(format_date(EPOCH, &madrid), "14 Nov 2023 23:13");
}
