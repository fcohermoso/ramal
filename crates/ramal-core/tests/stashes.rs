//! Stashes in the history (PRD 01, stories 36-41): placed by date while
//! the history streams in, with their base as only parent, the history of
//! bases that no branch reaches, the branch filter, the detail, the patch and
//! a pop with conflicts.

use std::sync::mpsc;
use std::time::Duration;

use ramal_core::{
    ActionQueue, BranchFilter, FilterItem, History, HistoryConfig, LoadEvent, LogOrder, ParentRef,
    RepoSession,
};
use ramal_git::{Action, ChangeKind, Repo};
use ramal_graph::render_ascii;
use ramal_test_support::{EPOCH, TestRepo, generate_history};

const WAIT: Duration = Duration::from_secs(60);

fn open(repo: &TestRepo) -> RepoSession {
    RepoSession::new(Repo::open(repo.git_exe(), repo.path()).unwrap())
}

fn start(session: &mut RepoSession, config: HistoryConfig) -> mpsc::Receiver<LoadEvent> {
    let (tx, rx) = mpsc::channel();
    session.load_history(config, move |e| {
        let _ = tx.send(e);
    });
    rx
}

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

fn load(repo: &TestRepo, config: HistoryConfig) -> History {
    complete(&start(&mut open(repo), config))
}

fn row_of(h: &History, hash: &str) -> usize {
    (0..h.len())
        .find(|&r| h.hash(r).to_string() == hash)
        .unwrap_or_else(|| panic!("{hash} is not loaded"))
}

/// `first`, a stash of a change on it (with an untracked file), `second`,
/// and a newer stash on `second`.
fn stashed() -> (TestRepo, String, String) {
    let mut t = TestRepo::new();
    t.write("a.txt", "a\n");
    t.commit_all("first");
    t.write("a.txt", "a\nmore\n");
    t.write("new.txt", "new\n");
    let old = t.stash("old work", true);
    t.write("b.txt", "b\n");
    t.commit_all("second");
    t.write("b.txt", "b\nchanged\n");
    let new = t.stash("new work", false);
    (t, old, new)
}

#[test]
fn stashes_are_placed_by_date_with_their_base_as_only_parent() {
    let (t, old, new) = stashed();
    let h = load(&t, HistoryConfig::default());
    let subjects: Vec<&str> = (0..h.len()).map(|r| h.subject(r)).collect();
    assert_eq!(
        subjects,
        ["On main: new work", "second", "On main: old work", "first"]
    );
    let (new, old) = (row_of(&h, &new), row_of(&h, &old));
    assert_eq!(h.stash(new), Some(0));
    assert_eq!(h.stash(old), Some(1));
    assert_eq!(h.stash(1), None);
    assert_eq!(h.stash_rows().collect::<Vec<_>>(), [new, old]);
    assert_eq!(h.parents(new).collect::<Vec<_>>(), [ParentRef::Loaded(1)]);
    assert_eq!(h.parents(old).collect::<Vec<_>>(), [ParentRef::Loaded(3)]);
    assert_eq!(h.author(new), ("Ramal Test", "test@ramal.invalid"));
    // HEAD is still on `second`.
    assert_eq!(h.head_row(), Some(1));

    let rows: Vec<_> = (0..h.len()).map(|r| h.graph_row(r)).collect();
    insta::assert_snapshot!(render_ascii(&rows, &subjects));
}

#[test]
fn a_stash_whose_base_no_branch_reaches_brings_its_history() {
    let mut t = TestRepo::new();
    t.commit("first");
    t.branch("gone");
    t.checkout("gone");
    t.commit("only on gone");
    t.write("x.txt", "x\n");
    t.git(&["add", "x.txt"]);
    let stash = t.stash("on gone", false);
    t.checkout("main");
    t.git(&["branch", "-D", "gone"]);

    let h = load(&t, HistoryConfig::default());
    let subjects: Vec<&str> = (0..h.len()).map(|r| h.subject(r)).collect();
    assert_eq!(subjects, ["On gone: on gone", "only on gone", "first"]);
    assert_eq!(h.stash(row_of(&h, &stash)), Some(0));
    assert!(h.parents(0).all(|p| p == ParentRef::Loaded(1)));
}

#[test]
fn with_one_branch_only_the_stashes_on_its_history_show() {
    let mut t = TestRepo::new();
    t.write("a.txt", "a\n");
    t.commit_all("first");
    t.branch("topic");
    t.write("a.txt", "on main\n");
    t.commit_all("main work");
    t.write("a.txt", "dirty main\n");
    let on_main = t.stash("on main", false);
    t.checkout("topic");
    t.write("a.txt", "dirty first\n");
    let on_first = t.stash("on first", false);
    t.checkout("main");

    let only = |branch: &str| {
        let h = load(
            &t,
            HistoryConfig {
                branch: BranchFilter::branch(format!("refs/heads/{branch}")),
                ..HistoryConfig::default()
            },
        );
        let mut stashes: Vec<String> = h.stash_rows().map(|r| h.hash(r).to_string()).collect();
        stashes.sort();
        stashes
    };
    let mut both = vec![on_main.clone(), on_first.clone()];
    both.sort();
    assert_eq!(only("main"), both);
    assert_eq!(only("topic"), [on_first]);
    assert_eq!(load(&t, HistoryConfig::default()).stash_rows().count(), 2);
}

#[test]
fn with_several_branches_only_the_stashes_on_any_of_them_show() {
    let mut t = TestRepo::new();
    t.write("a.txt", "a\n");
    t.commit_all("first");
    t.branch("topic");
    t.branch("release/1");
    let stash_on = |t: &mut TestRepo, branch: &str| {
        t.checkout(branch);
        t.write("a.txt", format!("on {branch}\n"));
        t.commit_all(&format!("{branch} work"));
        t.write("a.txt", format!("dirty {branch}\n"));
        t.stash(&format!("on {branch}"), false)
    };
    let on_main = stash_on(&mut t, "main");
    let on_topic = stash_on(&mut t, "topic");
    let on_release = stash_on(&mut t, "release/1");
    t.checkout("main");

    let shown = |filter: BranchFilter| {
        let h = load(
            &t,
            HistoryConfig {
                branch: filter,
                ..HistoryConfig::default()
            },
        );
        let mut stashes: Vec<String> = h.stash_rows().map(|r| h.hash(r).to_string()).collect();
        stashes.sort();
        stashes
    };
    let sorted = |mut v: Vec<String>| {
        v.sort();
        v
    };
    assert_eq!(
        shown(BranchFilter::new([
            FilterItem::Branch("refs/heads/topic".into()),
            FilterItem::Pattern("release/*".into()),
        ])),
        sorted(vec![on_topic.clone(), on_release.clone()])
    );
    assert_eq!(
        shown(BranchFilter::current()),
        std::slice::from_ref(&on_main)
    );
    assert_eq!(
        shown(BranchFilter::all()),
        sorted(vec![on_main, on_topic, on_release])
    );
}

/// `first`; `side 1`, `side 2` on a branch; `main 1` with a stash on it
/// made after everything else; `main 2` and the merge of side.
fn stash_in_a_merged_history() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("a.txt", "a\n");
    t.commit_all("first");
    t.branch("side");
    t.write("a.txt", "main 1\n");
    t.commit_all("main 1");
    t.checkout("side");
    t.commit("side 1");
    t.commit("side 2");
    t.checkout("main");
    t.commit("main 2");
    let merge = t.merge(&["side"], "merge side");
    t.git(&["reset", "-q", "--hard", "HEAD~2"]);
    t.write("a.txt", "dirty\n");
    t.set_clock(EPOCH + 100_000);
    t.stash("late", false);
    t.git(&["reset", "-q", "--hard", &merge]);
    t
}

#[test]
fn in_topo_order_a_stash_goes_right_above_its_base() {
    let t = stash_in_a_merged_history();
    let by_date = load(&t, HistoryConfig::default());
    assert_eq!(by_date.stash(0), Some(0), "by date it is the newest");

    let h = load(
        &t,
        HistoryConfig {
            order: LogOrder::Topo,
            ..HistoryConfig::default()
        },
    );
    let subjects: Vec<&str> = (0..h.len()).map(|r| h.subject(r)).collect();
    let stash = subjects.iter().position(|s| s.ends_with("late")).unwrap();
    assert_eq!(subjects[stash + 1], "main 1");
    let rows: Vec<_> = (0..h.len()).map(|r| h.graph_row(r)).collect();
    insta::assert_snapshot!(render_ascii(&rows, &subjects));
}

#[test]
fn by_author_date_a_stash_is_placed_by_its_author_date() {
    let mut t = TestRepo::new();
    t.write("a.txt", "a\n");
    t.commit_all("a");
    t.write("a.txt", "dirty\n");
    t.set_author_clock(Some(EPOCH + 100_000));
    t.stash("authored late", false);
    t.set_author_clock(None);
    t.commit("b");
    t.commit("c");
    let subjects = |order| {
        let h = load(
            &t,
            HistoryConfig {
                order,
                ..HistoryConfig::default()
            },
        );
        (0..h.len())
            .map(|r| h.subject(r).to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        subjects(LogOrder::Date),
        ["c", "b", "On main: authored late", "a"]
    );
    assert_eq!(
        subjects(LogOrder::AuthorDate),
        ["On main: authored late", "c", "b", "a"]
    );
}

#[test]
fn rows_stay_while_a_stash_waits_for_its_far_base() {
    let mut t = TestRepo::new();
    generate_history(&t, 1_000, 7);
    t.git(&["checkout", "-q", "--detach", "main~600"]);
    t.write("w.txt", "work\n");
    t.git(&["add", "w.txt"]);
    // Newer than every commit: the stash is the first row.
    t.set_clock(EPOCH + 2_000 * 60);
    let stash = t.stash("far base", false);
    let base = t.rev_parse("main~600");
    t.git(&["checkout", "-q", "main"]);

    let mut session = open(&t);
    let rx = start(
        &mut session,
        HistoryConfig {
            initial: 300,
            more: 100,
            ..HistoryConfig::default()
        },
    );
    let first = snapshot_with(&rx, 300);
    assert_eq!(first.hash(0).to_string(), stash);
    assert_eq!(first.stash(0), Some(0));
    // The base is not loaded yet: a parent not loaded, not a root.
    assert_eq!(first.parents(0).collect::<Vec<_>>(), [ParentRef::NotLoaded]);

    session.load_all();
    let all = complete(&rx);
    for r in 0..first.len() {
        assert_eq!(first.hash(r), all.hash(r), "row {r}");
        assert_eq!(first.graph_row(r), all.graph_row(r), "row {r}");
    }
    assert_eq!(all.len(), 1_001);
    let b = row_of(&all, &base);
    assert_eq!(
        all.parents(0).collect::<Vec<_>>(),
        [ParentRef::Loaded(b as u32)]
    );
    assert!(all.heap_bytes() <= ramal_core::memory_budget(all.len()));
}

#[test]
fn the_detail_of_a_stash_has_its_changes_and_its_untracked_files_apart() {
    let (t, old, new) = stashed();
    let reader = open(&t).details();

    let d = reader.stash(old.parse_id()).unwrap();
    assert_eq!(d.summary.message, "On main: old work");
    assert_eq!(d.summary.parents[0].to_string(), t.rev_parse("main~1"));
    let files: Vec<_> = d.files.iter().map(|f| (f.kind, f.path.as_str())).collect();
    assert_eq!(files, [(ChangeKind::Modified, "a.txt")]);
    let untracked: Vec<_> = d
        .untracked
        .iter()
        .map(|f| (f.kind, f.path.as_str()))
        .collect();
    assert_eq!(untracked, [(ChangeKind::Added, "new.txt")]);

    let d = reader.stash(new.parse_id()).unwrap();
    assert_eq!(d.files.len(), 1);
    assert!(d.untracked.is_empty());

    let patch = open(&t)
        .diffs()
        .stash(old.parse_id(), Some(t.rev_parse("stash@{1}^3").parse_id()))
        .unwrap();
    assert!(patch.text.contains("+more"), "{}", patch.text);
    assert!(patch.text.contains("+new"), "{}", patch.text);
    assert_eq!(patch.untracked, ["new.txt"]);
}

#[test]
fn a_pop_with_conflicts_keeps_the_stash_and_leaves_the_conflict() {
    let mut t = TestRepo::new();
    t.write("a.txt", "a\n");
    t.commit_all("first");
    t.write("a.txt", "stashed\n");
    t.stash("change", false);
    t.write("a.txt", "committed\n");
    t.commit_all("second");

    let q = ActionQueue::new(Repo::open(t.git_exe(), t.path()).unwrap());
    let (tx, rx) = mpsc::channel();
    q.start(
        Action::StashPop {
            stash: "stash@{0}".into(),
            index: false,
        },
        move |r| {
            let _ = tx.send(r);
        },
    )
    .unwrap();
    let e = rx.recv_timeout(WAIT).unwrap().unwrap_err();
    assert_eq!(e.command, "git stash pop stash@{0}");
    assert!(e.output.contains("CONFLICT"), "{}", e.output);
    assert_eq!(t.git(&["stash", "list"]).lines().count(), 1);
    assert!(t.git(&["status", "--porcelain"]).contains("UU a.txt"));
}

trait ParseId {
    fn parse_id(&self) -> ramal_git::ObjectId;
}

impl ParseId for String {
    fn parse_id(&self) -> ramal_git::ObjectId {
        ramal_git::ObjectId::from_hex(self.trim().as_bytes()).unwrap()
    }
}
