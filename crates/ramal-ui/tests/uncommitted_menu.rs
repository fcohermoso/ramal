//! The menu of the uncommitted changes row (PRD 01, stories 43-46): Stash
//! with a message and Include Untracked remembered, Reset that starts in
//! Mixed every time and asks again for Hard, Clean with what it removes
//! counted first, and entries off when there is nothing to do.

mod support;
use support::*;

const MENU: [&str; 3] = ["Stash…", "Reset…", "Clean Untracked…"];

/// `a.txt` committed and changed, `new.txt` untracked, `build.log`
/// ignored.
fn dirty() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("a.txt", "a\n");
    t.write(".gitignore", "*.log\n");
    t.commit_all("first");
    t.write("a.txt", "a\nchanged\n");
    t.write("new.txt", "new\n");
    t.write("build.log", "log\n");
    t
}

fn read(t: &TestRepo, path: &str) -> String {
    std::fs::read_to_string(t.path().join(path)).unwrap()
}

fn wait_for_row(cx: &mut TestAppContext, o: &Open) {
    wait_until(cx, o, "the uncommitted row", |w, _| {
        w.try_find("uncommitted").is_some()
    });
}

/// Whether each entry of the menu of the row is enabled.
fn enabled(cx: &mut TestAppContext, o: &Open) -> [bool; 3] {
    settle(cx, o);
    act(cx, o, |w, cx| w.right_click("uncommitted", cx));
    wait_for_menu(cx, o);
    let mut on = [false; 3];
    act(cx, o, |w, cx| {
        let menu = w.within("popup-menu");
        for (i, l) in MENU.iter().enumerate() {
            on[i] = menu.find_by_label(l).disabled() != Some(true);
        }
        w.within("popup-menu").press("escape", cx);
    });
    on
}

fn stashes(t: &TestRepo) -> Vec<String> {
    t.git(&["stash", "list", "--format=%s"])
        .lines()
        .map(str::to_string)
        .collect()
}

#[gpui_kit::test]
fn stash_with_a_message_and_include_untracked_remembered(cx: &mut TestAppContext) {
    let t = dirty();
    let o = open(cx, t.path());
    wait_for_row(cx, &o);
    assert_eq!(menu_labels(cx, &o, "uncommitted", &MENU), MENU);

    pick(cx, &o, "uncommitted", "Stash…");
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-check").checked(), Some(true), "ticked first");
        w.click("dialog-check", cx);
    });
    act(cx, &o, |w, cx| w.click("dialog-message", cx));
    act(cx, &o, |w, cx| w.input("half done", cx));
    act(cx, &o, |w, cx| w.press("enter", cx));
    wait_until(cx, &o, "the stash", |_, _| stashes(&t).len() == 1);
    assert_eq!(stashes(&t), ["On main: half done"]);
    assert_eq!(read(&t, "a.txt"), "a\n");
    assert!(t.path().join("new.txt").is_file(), "untracked files stay");
    assert!(!o.store.load().dialogs.stash_untracked);

    // Only the untracked file is left: it needs Include Untracked.
    wait_for_row(cx, &o);
    pick(cx, &o, "uncommitted", "Stash…");
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-check").checked(), Some(false), "remembered");
        assert_eq!(w.find("dialog-ok").disabled(), Some(true));
        assert!(w.try_find("dialog-hint").is_some());
        w.click("dialog-check", cx);
    });
    act(cx, &o, |w, cx| w.click("dialog-ok", cx));
    wait_until(cx, &o, "the second stash", |_, _| stashes(&t).len() == 2);
    assert!(!t.path().join("new.txt").exists());
    assert!(t.path().join("build.log").is_file(), "ignored files stay");
    assert!(stashes(&t)[0].starts_with("WIP on main"));
    assert!(o.store.load().dialogs.stash_untracked);
}

#[gpui_kit::test]
fn reset_starts_in_mixed_and_hard_asks_again(cx: &mut TestAppContext) {
    let t = dirty();
    t.git(&["add", "a.txt"]);
    let o = open(cx, t.path());
    wait_for_row(cx, &o);

    pick(cx, &o, "uncommitted", "Reset…");
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-choice:0").checked(), Some(true), "Mixed");
        assert_eq!(w.find("dialog-choice:1").checked(), Some(false));
        assert!(w.try_find("dialog-choice:2").is_none(), "no Soft");
        w.click("dialog-ok", cx);
    });
    wait_until(cx, &o, "the index emptied", |_, _| {
        t.git(&["diff", "--cached", "--name-only"]).is_empty()
    });
    assert_eq!(read(&t, "a.txt"), "a\nchanged\n");

    // Hard, and the next time it is Mixed again.
    pick(cx, &o, "uncommitted", "Reset…");
    act(cx, &o, |w, cx| w.click("dialog-choice:1", cx));
    act(cx, &o, |w, cx| w.click("dialog-ok", cx));
    act(cx, &o, |w, cx| {
        assert!(w.try_find("dialog-choice:0").is_none(), "the confirmation");
        w.press("escape", cx);
    });
    assert_eq!(read(&t, "a.txt"), "a\nchanged\n", "cancelled");

    pick(cx, &o, "uncommitted", "Reset…");
    act(cx, &o, |w, cx| {
        assert_eq!(
            w.find("dialog-choice:0").checked(),
            Some(true),
            "Mixed again"
        );
        w.click("dialog-choice:1", cx);
    });
    act(cx, &o, |w, cx| w.click("dialog-ok", cx));
    act(cx, &o, |w, cx| w.click("dialog-ok", cx));
    wait_until(cx, &o, "the changes discarded", |_, _| {
        read(&t, "a.txt") == "a\n"
    });
    assert!(t.path().join("new.txt").is_file());
}

#[gpui_kit::test]
fn clean_says_how_many_go_and_keeps_ignored_files(cx: &mut TestAppContext) {
    let t = dirty();
    t.write("dir/one.txt", "1\n");
    t.write("dir/two.txt", "2\n");
    let o = open(cx, t.path());
    wait_for_row(cx, &o);

    pick(cx, &o, "uncommitted", "Clean Untracked…");
    wait_until(cx, &o, "the count", |w, _| {
        w.find("dialog-ok").disabled() != Some(true)
    });
    // `new.txt` and `dir/`, as `git clean -nd` counts them.
    let v = view(&o, cx);
    assert_eq!(v.read_with(cx, |v, _| v.clean_count()), Some(2));
    act(cx, &o, |w, cx| w.click("dialog-ok", cx));
    wait_until(cx, &o, "the files removed", |_, _| {
        !t.path().join("new.txt").exists() && !t.path().join("dir").exists()
    });
    assert!(t.path().join("build.log").is_file());
    assert_eq!(read(&t, "a.txt"), "a\nchanged\n");
}

#[gpui_kit::test]
fn entries_are_off_when_there_is_nothing_to_do(cx: &mut TestAppContext) {
    let mut t = TestRepo::new();
    t.write("a.txt", "a\n");
    t.commit_all("first");
    t.write("a.txt", "changed\n");
    let o = open(cx, t.path());
    wait_for_row(cx, &o);
    // Nothing untracked to clean.
    assert_eq!(enabled(cx, &o), [true, true, false]);

    t.git(&["checkout", "--", "a.txt"]);
    t.write("new.txt", "new\n");
    let v = view(&o, cx);
    wait_until(cx, &o, "the recount", |_, cx| v.read(cx).untracked() == 1);
    // Nothing tracked to reset.
    assert_eq!(enabled(cx, &o), [true, false, true]);
}

#[gpui_kit::test]
fn stash_and_reset_wait_for_the_operation_in_progress(cx: &mut TestAppContext) {
    let mut t = TestRepo::new();
    t.write("f.txt", "base\n");
    t.commit_all("base");
    t.git(&["checkout", "-q", "-b", "topic"]);
    t.write("f.txt", "topic\n");
    t.commit_all("topic work");
    t.git(&["checkout", "-q", "main"]);
    t.write("f.txt", "main\n");
    t.commit_all("main work");
    t.write("new.txt", "new\n");
    let mut merge = t.git_exe().command(Some(t.path()));
    merge.args(["merge", "topic"]);
    assert!(t.git_exe().run(merge).is_err());

    let o = open(cx, t.path());
    wait_until(cx, &o, "the operation bar", |w, _| {
        w.try_find("operation-bar").is_some()
    });
    wait_for_row(cx, &o);
    assert_eq!(enabled(cx, &o), [false, false, true]);
}
