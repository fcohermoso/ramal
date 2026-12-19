//! Ref labels of a row (PRD stories 12-13) and the date column.

use std::sync::mpsc;
use std::time::Duration;

use ramal_core::settings::DateFormat;
use ramal_core::{History, HistoryConfig, LoadEvent, RepoSession};
use ramal_git::Repo;
use ramal_test_support::{EPOCH, TestRepo};
use std::collections::BTreeMap;

use ramal_git::Upstream;
use ramal_ui::labels::{
    LabelKind, Paired, RefLabel, combine, filter_summary, format_date, row_labels,
};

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
        paired: None,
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
        row_labels(&h, 0, true),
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
        row_labels(&h, 0, true),
        vec![label(LabelKind::Branch, "main", false)]
    );
}

#[test]
fn dates_are_shown_as_date_and_time_in_the_given_zone() {
    // EPOCH is 2023-11-14 22:13:20 UTC.
    assert_eq!(
        format_date(EPOCH, &jiff::tz::TimeZone::UTC, DateFormat::DateTime, EPOCH),
        "14 Nov 2023 22:13"
    );
    let madrid = jiff::tz::TimeZone::get("Europe/Madrid").unwrap();
    assert_eq!(
        format_date(EPOCH, &madrid, DateFormat::DateTime, EPOCH),
        "14 Nov 2023 23:13"
    );
}

#[test]
fn dates_have_the_format_chosen() {
    let utc = jiff::tz::TimeZone::UTC;
    let show = |f| format_date(EPOCH, &utc, f, EPOCH);
    assert_eq!(show(DateFormat::Date), "14 Nov 2023");
    assert_eq!(show(DateFormat::IsoDateTime), "2023-11-14 22:13");
    assert_eq!(show(DateFormat::IsoDate), "2023-11-14");
}

#[test]
fn relative_dates_use_the_largest_unit_that_fits() {
    let ago = |secs: i64| {
        let utc = jiff::tz::TimeZone::UTC;
        format_date(EPOCH - secs, &utc, DateFormat::Relative, EPOCH)
    };
    const DAY: i64 = 86_400;
    assert_eq!(ago(0), "0 seconds ago");
    assert_eq!(ago(1), "1 second ago");
    assert_eq!(ago(59), "59 seconds ago");
    assert_eq!(ago(60), "1 minute ago");
    assert_eq!(ago(5 * 3600), "5 hours ago");
    assert_eq!(ago(DAY), "1 day ago");
    assert_eq!(ago(14 * DAY), "2 weeks ago");
    assert_eq!(ago(90 * DAY), "3 months ago");
    assert_eq!(ago(800 * DAY), "2 years ago");
    assert_eq!(ago(-120), "in 2 minutes", "a clock ahead of ours");
}

#[test]
fn the_filter_summary_names_two_and_counts_the_rest() {
    let more = |n: usize| format!("+{n}");
    assert_eq!(filter_summary(&[], "All", more), "All");
    assert_eq!(filter_summary(&["main"], "All", more), "main");
    assert_eq!(
        filter_summary(&["main", "release/*"], "All", more),
        "main, release/*"
    );
    assert_eq!(
        filter_summary(&["main", "release/*", "a", "b"], "All", more),
        "main, release/* +2"
    );
}

fn upstream(remote: &str, branch: &str) -> Upstream {
    Upstream {
        remote: remote.to_string(),
        branch: branch.to_string(),
        tracking: if remote == "." {
            format!("refs/heads/{branch}")
        } else {
            format!("refs/remotes/{remote}/{branch}")
        },
    }
}

fn paired(text: &str, current: bool, name: &str, shown: &str) -> RefLabel {
    RefLabel {
        paired: Some(Paired {
            name: name.to_string(),
            shown: shown.to_string(),
        }),
        ..label(LabelKind::Branch, text, current)
    }
}

#[test]
fn a_branch_and_its_upstream_on_one_commit_share_a_label() {
    let labels = vec![
        label(LabelKind::Branch, "main", true),
        label(LabelKind::Branch, "topic", false),
        label(LabelKind::Remote, "origin/main", false),
        label(LabelKind::Remote, "origin/topic", false),
        label(LabelKind::Tag, "v1", false),
    ];
    let upstreams = BTreeMap::from([("main".to_string(), upstream("origin", "main"))]);
    assert_eq!(
        combine(labels, &upstreams),
        vec![
            paired("main", true, "origin/main", "origin"),
            label(LabelKind::Branch, "topic", false),
            label(LabelKind::Remote, "origin/topic", false),
            label(LabelKind::Tag, "v1", false),
        ]
    );
}

#[test]
fn an_upstream_with_another_name_shows_it_whole() {
    let labels = vec![
        label(LabelKind::Branch, "fix", false),
        label(LabelKind::Remote, "fork/fix-1", false),
    ];
    let upstreams = BTreeMap::from([("fix".to_string(), upstream("fork", "fix-1"))]);
    assert_eq!(
        combine(labels, &upstreams),
        vec![paired("fix", false, "fork/fix-1", "fork/fix-1")]
    );
}

#[test]
fn an_upstream_elsewhere_or_local_is_not_combined() {
    let labels = vec![
        label(LabelKind::Branch, "main", true),
        label(LabelKind::Branch, "dev", false),
        label(LabelKind::Remote, "origin/other", false),
    ];
    let upstreams = BTreeMap::from([
        ("main".to_string(), upstream("origin", "main")),
        ("dev".to_string(), upstream(".", "main")),
    ]);
    assert_eq!(combine(labels.clone(), &upstreams), labels);
}

#[test]
fn a_combined_label_reads_branch_arrows_remote() {
    assert_eq!(
        paired("main", true, "origin/main", "origin").shown(),
        "main ⇅ origin"
    );
    assert_eq!(label(LabelKind::Tag, "v1", false).shown(), "v1");
}
