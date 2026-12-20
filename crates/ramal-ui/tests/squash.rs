//! Squash, No Commit and Record Origin (PRD 02, stories 54-57): the tick
//! boxes of Merge, Pull into current branch and Cherry-pick, the message of
//! a Squash, and what is left when git stops.

mod support;
use support::*;

use ramal_git::OperationKind;

/// `topic` adds `a.txt` and `b.txt` in two commits; `conf` changes `f.txt`,
/// which `main` changes too.
fn squash_repo() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("f.txt", "base\n");
    t.commit_all("base");
    t.git(&["checkout", "-q", "-b", "topic"]);
    t.write("a.txt", "a\n");
    t.commit_all("topic one");
    t.write("b.txt", "b\n");
    t.commit_all("topic two");
    t.git(&["checkout", "-q", "-b", "conf", "main"]);
    t.write("f.txt", "conf\n");
    t.commit_all("conf change");
    t.git(&["checkout", "-q", "main"]);
    t.write("f.txt", "main\n");
    t.commit_all("main work");
    t
}

const MERGE: &str = "Merge into current branch…";

fn parents(t: &TestRepo) -> usize {
    t.git(&["log", "-1", "--format=%P"])
        .split_whitespace()
        .count()
}

fn wait_for_message(cx: &mut TestAppContext, o: &Open, expected: &str) {
    let v = view(o, cx);
    wait_until(cx, o, "the message of the squash", |_, cx| {
        v.read(cx).dialog_message(cx).as_deref() == Some(expected)
    });
}

#[gpui_kit::test]
fn squash_proposes_a_message_and_commits_at_once(cx: &mut TestAppContext) {
    let t = squash_repo();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    pick(cx, &o, label("branch", "topic"), MERGE);
    act(cx, &o, |w, _| {
        // Unticked at first (story 57); No fast-forward as remembered.
        assert_eq!(w.find("dialog-squash").checked(), Some(false));
        assert_eq!(w.find("dialog-no-commit").checked(), Some(false));
        assert_eq!(w.find("dialog-check").checked(), Some(true));
        assert!(w.try_find("dialog-squash-message").is_none());
    });
    act(cx, &o, |w, cx| w.click("dialog-squash", cx));
    act(cx, &o, |w, _| {
        assert_eq!(w.find("dialog-check").checked(), Some(false));
        assert_eq!(w.find("dialog-check").disabled(), Some(true));
        assert!(w.try_find("dialog-squash-message").is_some());
    });
    wait_for_message(
        cx,
        &o,
        "Squash of topic into main\n\n* topic one\n* topic two",
    );
    let before = t.rev_parse("HEAD");
    // The message takes Enter; Ctrl+Enter merges.
    act(cx, &o, |w, cx| w.press("ctrl-enter", cx));
    wait_until(cx, &o, "the squash", |_, _| t.rev_parse("HEAD") != before);
    assert_eq!(t.rev_parse("HEAD~1"), before);
    assert_eq!(parents(&t), 1);
    assert_eq!(
        t.git(&["log", "-1", "--format=%B"]).trim_end(),
        "Squash of topic into main\n\n* topic one\n* topic two"
    );
    assert!(view(&o, cx).read_with(cx, |v, _| v.operation().is_none()));
    // Remembered for the next time, No fast-forward as it was.
    let d = o.store.load().dialogs;
    assert!(d.merge_squash && !d.merge_no_commit && d.merge_no_ff);
}

#[gpui_kit::test]
fn a_squash_with_conflicts_leaves_the_squash_bar(cx: &mut TestAppContext) {
    let t = squash_repo();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "conf");
    pick(cx, &o, label("branch", "conf"), MERGE);
    act(cx, &o, |w, cx| w.click("dialog-squash", cx));
    wait_for_message(cx, &o, "Squash of conf into main\n\n* conf change");
    act(cx, &o, |w, cx| w.press("ctrl-enter", cx));
    let v = view(&o, cx);
    wait_until(cx, &o, "the squash bar", |w, cx| {
        w.try_find("operation-bar").is_some()
            && v.read(cx)
                .operation()
                .is_some_and(|op| op.kind == OperationKind::Squash)
    });
    v.read_with(cx, |v, _| {
        let op = v.operation().unwrap();
        assert_eq!(op.subject.as_deref(), Some("Squash of conf into main"));
        assert_eq!(v.conflicts(), ["f.txt"]);
    });
}

#[gpui_kit::test]
fn no_commit_forces_no_fast_forward_and_stops_the_merge(cx: &mut TestAppContext) {
    let t = squash_repo();
    t.git(&["checkout", "-q", "-b", "behind", "main~1"]);
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    pick(cx, &o, label("branch", "topic"), MERGE);
    act(cx, &o, |w, cx| {
        w.click("dialog-check", cx);
        w.click("dialog-no-commit", cx);
    });
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-check").checked(), Some(true));
        assert_eq!(w.find("dialog-check").disabled(), Some(true));
        w.press("enter", cx);
    });
    let v = view(&o, cx);
    wait_until(cx, &o, "the merge bar", |w, cx| {
        w.try_find("operation-bar").is_some() && v.read(cx).operation().is_some()
    });
    v.read_with(cx, |v, _| {
        assert_eq!(v.operation().unwrap().kind, OperationKind::Merge);
    });
    // Continue is on at once: nothing in conflict.
    act(cx, &o, |w, _| {
        assert_ne!(w.find("operation-continue").disabled(), Some(true));
    });
    let d = o.store.load().dialogs;
    assert!(d.merge_no_commit && !d.merge_no_ff && !d.merge_squash);
}

#[gpui_kit::test]
fn cherry_pick_without_commit_and_with_its_origin(cx: &mut TestAppContext) {
    let t = squash_repo();
    let picked = t.rev_parse("topic~1");
    let o = open(cx, t.path());
    let v = view(&o, cx);
    let mut r = None;
    wait_until(cx, &o, "the row of topic one", |_, cx| {
        let v = v.read(cx);
        r = (0..v.history_len())
            .find(|&i| v.commit_id(i).is_some_and(|id| id.to_string() == picked));
        r.is_some()
    });
    let r = r.unwrap();
    wait_until(cx, &o, "the row on screen", |w, _| {
        w.try_find(("row", r)).is_some()
    });
    pick(cx, &o, ("row", r), "Cherry Pick…");
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-no-commit").checked(), Some(false));
        assert_eq!(w.find("dialog-record-origin").checked(), Some(false));
        w.click("dialog-no-commit", cx);
        w.click("dialog-record-origin", cx);
    });
    act(cx, &o, |w, cx| w.press("enter", cx));
    wait_until(cx, &o, "the bar", |w, cx| {
        w.try_find("operation-bar").is_some() && v.read(cx).operation().is_some()
    });
    v.read_with(cx, |v, _| {
        let op = v.operation().unwrap();
        assert_eq!(op.kind, OperationKind::CherryPickNoCommit);
        assert_eq!(op.subject.as_deref(), Some("topic one"));
    });
    let msg = std::fs::read_to_string(t.path().join(".git/MERGE_MSG")).unwrap();
    assert!(
        msg.contains(&format!("(cherry picked from commit {picked})")),
        "{msg}"
    );
    let d = o.store.load().dialogs;
    assert!(d.cherry_pick_no_commit && d.cherry_pick_record_origin);
}

#[gpui_kit::test]
fn pull_into_current_branch_can_squash(cx: &mut TestAppContext) {
    let t = squash_repo();
    let dir = tempfile::tempdir().unwrap();
    let bare = dir.path().join("origin.git");
    t.git(&["init", "-q", "--bare", bare.to_str().unwrap()]);
    t.git(&["remote", "add", "origin", bare.to_str().unwrap()]);
    t.git(&["push", "-q", "origin", "main", "topic:feature"]);
    t.git(&["fetch", "-q", "origin"]);
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "remote", "origin/feature");
    pick(
        cx,
        &o,
        label("remote", "origin/feature"),
        "Pull into current branch…",
    );
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-squash").checked(), Some(false));
        assert!(w.try_find("dialog-no-commit").is_none());
        w.click("dialog-squash", cx);
    });
    wait_for_message(
        cx,
        &o,
        "Squash of origin/feature into main\n\n* topic one\n* topic two",
    );
    let before = t.rev_parse("HEAD");
    act(cx, &o, |w, cx| w.press("ctrl-enter", cx));
    wait_until(cx, &o, "the pull", |_, _| t.rev_parse("HEAD") != before);
    assert_eq!(parents(&t), 1);
    assert!(t.path().join("b.txt").is_file());
    assert!(
        t.git(&["log", "-1", "--format=%s"])
            .starts_with("Squash of origin/feature into main")
    );
    assert!(o.store.load().dialogs.pull_squash);
}
