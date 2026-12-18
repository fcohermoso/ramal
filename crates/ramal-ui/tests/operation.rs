//! The operation in progress (PRD 01, stories 31-35): the amber bar while
//! git waits in the middle of a merge, cherry-pick or revert, with its
//! buttons; the group "In conflict" of the uncommitted changes; and the
//! writes that wait meanwhile.

mod support;
use support::*;

use ramal_git::OperationKind;

/// `main` and `topic` change `f.txt` each their own way.
fn diverged() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("f.txt", "base\n");
    t.commit_all("base");
    t.git(&["checkout", "-q", "-b", "topic"]);
    t.write("f.txt", "topic\n");
    t.commit_all("topic work");
    t.git(&["checkout", "-q", "main"]);
    t.write("f.txt", "main\n");
    t.commit_all("main work");
    t
}

/// Runs git as the user would in a terminal, expecting it to stop.
fn stops(t: &TestRepo, args: &[&str]) {
    let mut cmd = t.git_exe().command(Some(t.path()));
    cmd.args(args);
    assert!(t.git_exe().run(cmd).is_err(), "git {args:?} stops");
}

fn wait_for_bar(cx: &mut TestAppContext, o: &Open) {
    wait_until(cx, o, "the operation bar", |w, _| {
        w.try_find("operation-bar").is_some()
    });
}

fn wait_without_bar(cx: &mut TestAppContext, o: &Open) {
    wait_until(cx, o, "the bar to go", |w, _| {
        w.try_find("operation-bar").is_none()
    });
}

#[gpui_kit::test]
fn a_merge_started_in_the_terminal_shows_the_bar_and_blocks_writes(cx: &mut TestAppContext) {
    let t = diverged();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    assert!(view(&o, cx).read_with(cx, |v, _| v.operation().is_none()));

    stops(&t, &["merge", "topic"]);
    wait_for_bar(cx, &o);
    let v = view(&o, cx);
    v.read_with(cx, |v, _| {
        let op = v.operation().unwrap();
        assert_eq!(op.kind, OperationKind::Merge);
        assert_eq!(op.subject.as_deref(), Some("topic"));
        assert_eq!(op.target.as_deref(), Some("main"));
        assert_eq!(v.conflicts(), ["f.txt"]);
    });
    act(cx, &o, |w, _| {
        assert_eq!(w.find("operation-continue").disabled(), Some(true));
        assert!(
            w.try_find("operation-skip").is_none(),
            "a merge has no Skip"
        );
        assert!(w.try_find("operation-step").is_none());
    });

    // Checkout and merge wait; the rest does not.
    settle(cx, &o);
    act(cx, &o, |w, cx| w.right_click(label("branch", "topic"), cx));
    wait_for_menu(cx, &o);
    act(cx, &o, |w, cx| {
        let menu = w.within("popup-menu");
        assert_eq!(menu.find_by_label("Checkout Branch").disabled(), Some(true));
        assert_eq!(
            menu.find_by_label("Merge into current branch…").disabled(),
            Some(true)
        );
        assert_ne!(menu.find_by_label("Rename Branch…").disabled(), Some(true));
        assert_ne!(menu.find_by_label("Delete Branch…").disabled(), Some(true));
        w.within("popup-menu").press("escape", cx);
    });
    act(cx, &o, |w, cx| w.double_click(label("branch", "topic"), cx));
    cx.run_until_parked();
    assert_eq!(head(&t), "main", "a double click does not check out");

    settle(cx, &o);
    act(cx, &o, |w, cx| w.right_click(("row", 0usize), cx));
    wait_for_menu(cx, &o);
    act(cx, &o, |w, cx| {
        let menu = w.within("popup-menu");
        for l in [
            "Checkout…",
            "Cherry Pick…",
            "Revert…",
            "Merge into current branch…",
            "Reset current branch to this Commit…",
        ] {
            assert_eq!(menu.find_by_label(l).disabled(), Some(true), "{l}");
        }
        for l in ["Add Tag…", "Create Branch…", "Copy Commit Hash"] {
            assert_ne!(menu.find_by_label(l).disabled(), Some(true), "{l}");
        }
        w.within("popup-menu").press("escape", cx);
    });

    // Aborted from the terminal, the bar goes.
    t.git(&["merge", "--abort"]);
    wait_without_bar(cx, &o);
}

#[gpui_kit::test]
fn conflicts_are_resolved_from_the_detail_and_the_merge_continues(cx: &mut TestAppContext) {
    let t = diverged();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    pick(
        cx,
        &o,
        label("branch", "topic"),
        "Merge into current branch…",
    );
    act(cx, &o, |w, cx| w.click("dialog-ok", cx));
    wait_for_bar(cx, &o);
    // The bar explains the stop: git's output does not stay.
    wait_until(cx, &o, "the error to go", |w, _| {
        w.try_find("action-error").is_none()
    });

    wait_until(cx, &o, "the uncommitted row", |w, _| {
        w.try_find("uncommitted").is_some()
    });
    act(cx, &o, |w, cx| w.click("uncommitted", cx));
    wait_until(cx, &o, "the conflicts", |w, _| {
        w.try_find("conflict:f.txt").is_some()
    });
    act(cx, &o, |w, _| {
        assert!(
            w.try_find("conflict-mergetool:f.txt").is_none(),
            "no merge.tool, no mergetool"
        );
        assert!(w.try_find("file:f.txt").is_none(), "only in its group");
    });

    // The markers are still there: it asks first.
    act(cx, &o, |w, cx| w.click("conflict-resolve:f.txt", cx));
    act(cx, &o, |w, _| assert!(w.try_find("dialog").is_some()));
    act(cx, &o, |w, cx| w.click("dialog-cancel", cx));
    let v = view(&o, cx);
    assert_eq!(v.read_with(cx, |v, _| v.conflicts().len()), 1);

    // Without markers it does not.
    t.write("f.txt", "both\n");
    act(cx, &o, |w, cx| w.click("conflict-resolve:f.txt", cx));
    wait_until(cx, &o, "the file resolved", |w, cx| {
        v.read(cx).conflicts().is_empty() && w.try_find("conflict:f.txt").is_none()
    });
    act(cx, &o, |w, _| {
        assert!(w.try_find("dialog").is_none());
        assert_ne!(w.find("operation-continue").disabled(), Some(true));
    });

    act(cx, &o, |w, cx| w.click("operation-continue", cx));
    wait_without_bar(cx, &o);
    assert_eq!(
        t.git(&["log", "-1", "--format=%s"]).trim(),
        "Merge branch 'topic'"
    );
    assert_eq!(t.git(&["status", "--porcelain"]), "");
}

#[gpui_kit::test]
fn marking_resolved_with_markers_left_asks_and_does_it(cx: &mut TestAppContext) {
    let t = diverged();
    stops(&t, &["merge", "topic"]);
    let o = open(cx, t.path());
    wait_for_bar(cx, &o);
    wait_until(cx, &o, "the uncommitted row", |w, _| {
        w.try_find("uncommitted").is_some()
    });
    act(cx, &o, |w, cx| w.click("uncommitted", cx));
    wait_until(cx, &o, "the conflicts", |w, _| {
        w.try_find("conflict:f.txt").is_some()
    });
    act(cx, &o, |w, cx| w.click("conflict-resolve:f.txt", cx));
    act(cx, &o, |w, cx| w.click("dialog-ok", cx));
    let v = view(&o, cx);
    wait_until(cx, &o, "the file staged", |_, cx| {
        v.read(cx).conflicts().is_empty()
    });
    assert!(
        t.git(&["diff", "--cached", "--name-only"])
            .contains("f.txt")
    );
}

#[gpui_kit::test]
fn the_mergetool_is_offered_when_configured(cx: &mut TestAppContext) {
    let t = diverged();
    t.git(&["config", "merge.tool", "sometool"]);
    stops(&t, &["merge", "topic"]);
    let o = open(cx, t.path());
    wait_for_bar(cx, &o);
    wait_until(cx, &o, "the uncommitted row", |w, _| {
        w.try_find("uncommitted").is_some()
    });
    act(cx, &o, |w, cx| w.click("uncommitted", cx));
    wait_until(cx, &o, "the mergetool button", |w, _| {
        w.try_find("conflict-mergetool:f.txt").is_some()
            && w.try_find("conflict-open:f.txt").is_some()
    });
}

/// Five commits on `topic`, each changing `f.txt`, onto a `main` that
/// changed it too.
fn sequence() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("f.txt", "base\n");
    t.commit_all("base");
    t.git(&["checkout", "-q", "-b", "topic"]);
    for i in 1..=5 {
        t.write("f.txt", format!("topic {i}\n"));
        t.commit_all(&format!("topic {i}"));
    }
    t.git(&["checkout", "-q", "main"]);
    t.write("f.txt", "main\n");
    t.commit_all("main work");
    t
}

#[gpui_kit::test]
fn a_sequence_of_cherry_picks_counts_and_can_be_skipped_and_aborted(cx: &mut TestAppContext) {
    let t = sequence();
    let before = t.rev_parse("HEAD");
    stops(&t, &["cherry-pick", "main..topic"]);
    let o = open(cx, t.path());
    wait_for_bar(cx, &o);
    let first = t.rev_parse("topic~4")[..7].to_string();
    act(cx, &o, |w, _| {
        assert!(w.try_find("operation-skip").is_some());
        assert!(w.try_find("operation-step").is_some());
    });
    let v = view(&o, cx);
    v.read_with(cx, |v, _| {
        let op = v.operation().unwrap();
        assert_eq!(op.kind, OperationKind::CherryPick);
        assert_eq!(op.subject.as_deref(), Some(first.as_str()));
        assert_eq!(
            op.step,
            Some(ramal_git::Step {
                current: 1,
                total: 5
            })
        );
    });

    // The second pick conflicts too, once the first is skipped.
    act(cx, &o, |w, cx| w.click("operation-skip", cx));
    let second = t.rev_parse("topic~3")[..7].to_string();
    wait_until(cx, &o, "the next pick", |_, cx| {
        v.read(cx)
            .operation()
            .is_some_and(|op| op.subject.as_deref() == Some(second.as_str()))
    });

    act(cx, &o, |w, cx| w.click("operation-abort", cx));
    act(cx, &o, |w, _| assert!(w.try_find("dialog").is_some()));
    act(cx, &o, |w, cx| w.click("dialog-ok", cx));
    wait_without_bar(cx, &o);
    assert_eq!(t.rev_parse("HEAD"), before);
}

#[gpui_kit::test]
fn a_revert_from_the_menu_that_conflicts_shows_the_bar(cx: &mut TestAppContext) {
    let mut t = diverged();
    t.write("f.txt", "later\n");
    t.commit_all("later");
    let o = open(cx, t.path());
    wait_until(cx, &o, "the rows", |w, _| {
        w.try_find(("row", 1usize)).is_some()
    });
    pick(cx, &o, ("row", 1usize), "Revert…");
    act(cx, &o, |w, cx| w.click("dialog-ok", cx));
    wait_for_bar(cx, &o);
    let v = view(&o, cx);
    v.read_with(cx, |v, _| {
        assert_eq!(v.operation().unwrap().kind, OperationKind::Revert);
        assert!(v.action_error().is_none());
    });
    act(cx, &o, |w, _| {
        assert!(w.try_find("operation-skip").is_some());
        assert_eq!(w.find("operation-continue").disabled(), Some(true));
    });
}
