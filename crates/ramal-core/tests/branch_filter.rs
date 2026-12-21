//! Which commits a history loads (PRD stories 22 and 23; PRD 02, stories
//! 16-24): the branch filter with branches, patterns and the current
//! branch; hidden remote branches, tags and stashes; the order; and first
//! parent.

use std::sync::mpsc;
use std::time::Duration;

use ramal_core::{
    BranchFilter, FilterItem, History, HistoryConfig, LoadEvent, LogOrder, RepoSession,
};
use ramal_git::{RefKind, Repo};
use ramal_graph::EdgeKind;
use ramal_test_support::{EPOCH, TestRepo, generate_history};

fn load_with(repo: &TestRepo, config: HistoryConfig) -> History {
    let mut session = RepoSession::new(Repo::open(repo.git_exe(), repo.path()).unwrap());
    let (tx, rx) = mpsc::channel();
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

fn load(repo: &TestRepo, branch: BranchFilter, remotes: bool) -> History {
    load_with(
        repo,
        HistoryConfig {
            branch,
            remotes,
            ..HistoryConfig::default()
        },
    )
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
    BranchFilter::branch(name)
}

fn pattern(p: &str) -> FilterItem {
    FilterItem::Pattern(p.to_string())
}

#[test]
fn all_the_branches_with_the_remote_ones_by_default() {
    let t = repo();
    let c = HistoryConfig::default();
    assert_eq!((c.branch.clone(), c.remotes), (BranchFilter::all(), true));
    assert!(c.tags && c.stashes && !c.first_parent);
    assert_eq!(c.order, LogOrder::Date);
    let h = load(&t, BranchFilter::all(), true);
    assert_eq!(
        subjects(&h),
        ["main work", "remote work", "topic work", "base"]
    );
    assert!(h.filter().is_all() && h.tips().is_empty());
}

#[test]
fn without_remotes_neither_their_commits_nor_their_labels_show() {
    let t = repo();
    t.remote_branch("main", "main");
    t.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    ]);
    let h = load(&t, BranchFilter::all(), true);
    assert!(h.refs().refs.iter().any(|r| r.kind == RefKind::RemoteHead));
    let h = load(&t, BranchFilter::all(), false);
    assert_eq!(subjects(&h), ["main work", "topic work", "base"]);
    assert!(
        h.refs()
            .refs
            .iter()
            .all(|r| !matches!(r.kind, RefKind::Remote | RefKind::RemoteHead))
    );
}

#[test]
fn a_hidden_remote_takes_its_commits_and_labels_away_and_others_stay() {
    let t = repo();
    let up = t.rev_parse("main");
    t.git(&["update-ref", "refs/remotes/up/main", &up]);
    t.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/feature",
    ]);
    let hidden = |remotes: &[&str], branch: BranchFilter| {
        load_with(
            &t,
            HistoryConfig {
                branch,
                hidden_remotes: remotes.iter().map(|r| r.to_string()).collect(),
                ..HistoryConfig::default()
            },
        )
    };
    let h = hidden(&["origin"], BranchFilter::all());
    assert_eq!(subjects(&h), ["main work", "topic work", "base"]);
    let names: Vec<&str> = h.refs().refs.iter().map(|r| r.name.as_str()).collect();
    assert!(names.contains(&"up/main"), "{names:?}");
    assert!(names.iter().all(|n| !n.starts_with("origin/")), "{names:?}");

    // Through a pattern too: its branches are not there to match.
    let h = hidden(&["origin"], BranchFilter::new([pattern("origin/*")]));
    assert_eq!(subjects(&h), ["main work", "topic work", "base"]);
    assert!(h.tips().is_empty(), "nothing left: all the branches");

    // Show Remote Branches still rules: unticked, none shows.
    let h = load_with(
        &t,
        HistoryConfig {
            remotes: false,
            hidden_remotes: vec!["origin".into()],
            ..HistoryConfig::default()
        },
    );
    assert!(h.refs().refs.iter().all(|r| r.name != "up/main"));
}

#[test]
fn one_branch_shows_what_it_reaches() {
    let t = repo();
    let h = load(&t, branch("refs/heads/topic"), true);
    assert_eq!(subjects(&h), ["topic work", "base"]);
    assert_eq!(h.filter(), &branch("refs/heads/topic"));
    assert_eq!(h.tips(), ["refs/heads/topic"]);
    let h = load(&t, branch("refs/remotes/origin/feature"), true);
    assert_eq!(subjects(&h), ["remote work", "base"]);
}

#[test]
fn several_branches_and_patterns_load_what_any_of_them_reaches() {
    let mut t = repo();
    t.branch("release/1.0");
    t.checkout("release/1.0");
    t.commit("release work");
    t.checkout("main");
    let f = BranchFilter::new([
        FilterItem::Branch("refs/heads/topic".into()),
        pattern("release/*"),
    ]);
    let h = load(&t, f.clone(), true);
    assert_eq!(
        subjects(&h),
        ["release work", "main work", "topic work", "base"]
    );
    assert_eq!(h.tips(), ["refs/heads/topic", "refs/heads/release/1.0"]);
    assert_eq!(h.filter(), &f);

    // A pattern also matches remote branches, by their short name.
    let h = load(&t, BranchFilter::new([pattern("origin/*")]), true);
    assert_eq!(subjects(&h), ["remote work", "base"]);

    // A branch made later that matches appears on the next load.
    t.branch_at("release/2.0", "topic");
    let h = load(&t, BranchFilter::new([pattern("release/*")]), true);
    assert_eq!(
        h.tips(),
        ["refs/heads/release/1.0", "refs/heads/release/2.0"]
    );
}

#[test]
fn the_current_branch_follows_head() {
    let t = repo();
    // Even with a tag of the same name.
    t.tag("main");
    let h = load(&t, BranchFilter::current(), true);
    assert_eq!(subjects(&h), ["main work", "base"]);
    assert_eq!(h.tips(), ["refs/heads/main"]);

    t.checkout("topic");
    let h = load(&t, BranchFilter::current(), true);
    assert_eq!(subjects(&h), ["topic work", "base"]);
    assert_eq!(h.filter(), &BranchFilter::current());

    // Detached: what HEAD reaches.
    t.git(&["checkout", "-q", "--detach", "main"]);
    let h = load(&t, BranchFilter::current(), true);
    assert_eq!(subjects(&h), ["main work", "base"]);
    assert_eq!(h.tips(), ["HEAD"]);

    let empty = TestRepo::new();
    let h = load(&empty, BranchFilter::current(), true);
    assert_eq!((h.len(), h.filter().is_all()), (0, true));
}

#[test]
fn a_branch_that_is_gone_is_dropped_and_with_nothing_left_it_is_all() {
    let t = repo();
    let h = load(&t, branch("refs/heads/gone"), true);
    assert_eq!(h.len(), 4);
    assert!(h.filter().is_all());
    // A remote branch cannot be picked while they are hidden.
    let h = load(&t, branch("refs/remotes/origin/feature"), false);
    assert_eq!(h.len(), 3);
    assert!(h.filter().is_all());

    let f = BranchFilter::new([
        FilterItem::Branch("refs/heads/gone".into()),
        FilterItem::Branch("refs/heads/topic".into()),
        pattern("nothing/*"),
    ]);
    let h = load(&t, f, true);
    assert_eq!(
        h.filter(),
        &BranchFilter::new([
            FilterItem::Branch("refs/heads/topic".into()),
            pattern("nothing/*"),
        ])
    );
    // A pattern that matches nothing on its own loads all of them.
    let h = load(&t, BranchFilter::new([pattern("nothing/*")]), true);
    assert_eq!((h.len(), h.filter().is_all()), (4, true));
}

#[test]
fn hidden_tags_take_their_commits_and_labels_away() {
    let mut t = repo();
    t.checkout("topic");
    t.commit("only tagged");
    t.tag("v1");
    t.git(&["reset", "-q", "--hard", "HEAD~1"]);
    t.checkout("main");
    let all = load(&t, BranchFilter::all(), true);
    assert_eq!(all.len(), 5);
    let h = load_with(
        &t,
        HistoryConfig {
            tags: false,
            ..HistoryConfig::default()
        },
    );
    assert_eq!(h.len(), 4);
    assert!(h.refs().refs.iter().all(|r| r.kind != RefKind::Tag));
}

#[test]
fn hidden_stashes_are_not_read() {
    let mut t = TestRepo::new();
    t.write("a.txt", "a\n");
    t.commit_all("first");
    t.write("a.txt", "b\n");
    t.stash("work", false);
    assert_eq!(load(&t, BranchFilter::all(), true).stash_rows().count(), 1);
    let h = load_with(
        &t,
        HistoryConfig {
            stashes: false,
            ..HistoryConfig::default()
        },
    );
    assert_eq!((h.len(), h.stash_rows().count()), (1, 0));
}

#[test]
fn the_author_date_order_differs_from_the_commit_date_one() {
    let mut t = TestRepo::new();
    t.commit("base");
    t.branch("side");
    t.checkout("side");
    t.set_author_clock(Some(EPOCH + 10_000));
    t.commit("authored last");
    t.set_author_clock(None);
    t.checkout("main");
    t.commit("committed last");
    let order = |order| {
        let h = load_with(
            &t,
            HistoryConfig {
                order,
                ..HistoryConfig::default()
            },
        );
        subjects(&h)
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        order(LogOrder::Date),
        ["committed last", "authored last", "base"]
    );
    assert_eq!(
        order(LogOrder::AuthorDate),
        ["authored last", "committed last", "base"]
    );
}

#[test]
fn first_parent_leaves_no_cut_line_without_its_arrival() {
    let t = TestRepo::new();
    generate_history(&t, 3_000, 11);
    let config = |first_parent| HistoryConfig {
        first_parent,
        branch: BranchFilter::current(),
        initial: usize::MAX,
        cut_after: 20,
        ..HistoryConfig::default()
    };
    let all = load_with(&t, config(false));
    let h = load_with(&t, config(true));
    assert!(h.len() < all.len());
    let count = |h: &History, kind| {
        (0..h.len())
            .map(|r| h.edges(r).iter().filter(|e| e.kind == kind).count())
            .sum::<usize>()
    };
    let (cut, arrived) = (count(&h, EdgeKind::CutOut), count(&h, EdgeKind::CutIn));
    assert_eq!(cut, arrived, "every ↓ has its ↑");
    let mut merges = 0;
    for r in 0..h.len() {
        let parents: Vec<_> = h.parents(r).collect();
        assert!(parents.len() <= 1, "row {r}: only the first parent");
        assert!(
            parents
                .iter()
                .all(|p| matches!(p, ramal_core::ParentRef::Loaded(_)))
        );
        if h.parent_count(r) > 1 {
            merges += 1;
        }
    }
    assert!(merges > 10, "merges still say how many parents they have");
}
