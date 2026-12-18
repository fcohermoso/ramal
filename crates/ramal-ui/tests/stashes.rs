//! Stashes in the window (PRD 01, stories 39-42): the label and the menu
//! of a stash row, Apply and Pop with Reinstate Index remembered, a pop
//! with conflicts, Drop, Create Branch, the detail with its untracked files
//! and its diff, and Ctrl/Cmd+S and Ctrl/Cmd+Shift+S.

mod support;
use support::*;

use ramal_ui::DetailTarget;

const MENU: [&str; 6] = [
    "Apply Stash…",
    "Create Branch from Stash…",
    "Pop Stash…",
    "Drop Stash…",
    "Copy Stash Name",
    "Copy Stash Hash",
];

/// `first` with a stash (a change and an untracked file), `second` with a
/// newer stash, and HEAD on `second`.
fn stashed() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("a.txt", "a\n");
    t.commit_all("first");
    t.write("a.txt", "a\nmore\n");
    t.write("new.txt", "new\n");
    t.stash("old work", true);
    t.write("b.txt", "b\n");
    t.commit_all("second");
    t.write("b.txt", "b\nchanged\n");
    t.stash("new work", false);
    t
}

fn stashes(t: &TestRepo) -> Vec<String> {
    t.git(&["stash", "list", "--format=%s"])
        .lines()
        .map(str::to_string)
        .collect()
}

/// The row of the stash `stash@{n}`, once it is on screen.
fn stash_row(cx: &mut TestAppContext, o: &Open, t: &TestRepo, n: usize) -> usize {
    let hash = t.rev_parse(&format!("stash@{{{n}}}"));
    let v = view(o, cx);
    let mut found = None;
    wait_until(cx, o, &format!("the row of stash@{{{n}}}"), |w, cx| {
        let v = v.read(cx);
        found =
            (0..v.history_len()).find(|&r| v.commit_id(r).is_some_and(|id| id.to_string() == hash));
        found.is_some_and(|r| w.try_find(("row", r)).is_some())
    });
    found.unwrap()
}

fn shortcut(shift: bool) -> &'static str {
    match (cfg!(target_os = "macos"), shift) {
        (true, false) => "cmd-s",
        (true, true) => "cmd-shift-s",
        (false, false) => "ctrl-s",
        (false, true) => "ctrl-shift-s",
    }
}

#[gpui_kit::test]
fn a_stash_row_has_its_label_and_its_menu(cx: &mut TestAppContext) {
    let t = stashed();
    let o = open(cx, t.path());
    let r = stash_row(cx, &o, &t, 1);
    act(cx, &o, |w, _| {
        assert!(w.try_find("stash:stash@{0}").is_some());
        assert!(w.try_find("stash:stash@{1}").is_some());
    });
    assert_eq!(menu_labels(cx, &o, ("row", r), &MENU), MENU);
    // A commit keeps the commit menu.
    let found = menu_labels(cx, &o, ("row", r + 1), &["Copy Commit Hash", "Pop Stash…"]);
    assert_eq!(found, ["Copy Commit Hash"]);
}

#[gpui_kit::test]
fn apply_keeps_the_stash_and_reinstate_index_is_remembered(cx: &mut TestAppContext) {
    let t = stashed();
    t.git(&["checkout", "-q", "main~1"]);
    let o = open(cx, t.path());
    let r = stash_row(cx, &o, &t, 1);

    pick(cx, &o, ("row", r), "Apply Stash…");
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-check").checked(), Some(false));
        w.click("dialog-check", cx);
    });
    act(cx, &o, |w, cx| w.click("dialog-ok", cx));
    wait_until(cx, &o, "the stash applied", |_, _| {
        t.path().join("new.txt").is_file()
    });
    assert_eq!(stashes(&t).len(), 2);
    assert!(o.store.load().dialogs.reinstate_index);

    let r = stash_row(cx, &o, &t, 1);
    pick(cx, &o, ("row", r), "Pop Stash…");
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-check").checked(), Some(true), "remembered");
        w.press("escape", cx);
    });
}

#[gpui_kit::test]
fn a_pop_with_conflicts_says_the_stash_was_not_dropped(cx: &mut TestAppContext) {
    let mut t = TestRepo::new();
    t.write("a.txt", "a\n");
    t.commit_all("first");
    t.write("a.txt", "stashed\n");
    t.stash("change", false);
    t.write("a.txt", "committed\n");
    t.commit_all("second");
    let o = open(cx, t.path());
    let r = stash_row(cx, &o, &t, 0);

    pick(cx, &o, ("row", r), "Pop Stash…");
    act(cx, &o, |w, cx| w.click("dialog-ok", cx));
    wait_until(cx, &o, "the note", |w, _| {
        w.try_find("action-note").is_some()
    });
    act(cx, &o, |w, _| {
        assert!(w.try_find("action-error").is_some());
        assert!(w.try_find("uncommitted").is_some(), "the conflict shows");
    });
    assert_eq!(stashes(&t), ["On main: change"]);
}

#[gpui_kit::test]
fn drop_and_create_branch_from_a_stash(cx: &mut TestAppContext) {
    let t = stashed();
    let o = open(cx, t.path());
    let r = stash_row(cx, &o, &t, 0);
    pick(cx, &o, ("row", r), "Drop Stash…");
    act(cx, &o, |w, cx| w.click("dialog-ok", cx));
    wait_until(cx, &o, "the stash dropped", |_, _| stashes(&t).len() == 1);
    assert_eq!(stashes(&t), ["On main: old work"]);

    let r = stash_row(cx, &o, &t, 0);
    pick(cx, &o, ("row", r), "Create Branch from Stash…");
    act(cx, &o, |w, cx| w.input("rescued", cx));
    wait_until(cx, &o, "a valid name", |w, _| {
        w.find("dialog-ok").disabled() != Some(true)
    });
    act(cx, &o, |w, cx| w.press("enter", cx));
    wait_until(cx, &o, "the branch", |_, _| head(&t) == "rescued");
    assert!(stashes(&t).is_empty());
    assert_eq!(t.rev_parse("HEAD"), t.rev_parse("main~1"));
    assert!(t.path().join("new.txt").is_file());
}

#[gpui_kit::test]
fn the_detail_of_a_stash_shows_its_untracked_files_apart_and_its_diff(cx: &mut TestAppContext) {
    let t = stashed();
    let o = open(cx, t.path());
    let r = stash_row(cx, &o, &t, 1);
    act(cx, &o, |w, cx| w.click(("row", r), cx));
    wait_until(cx, &o, "the detail", |w, _| {
        w.try_find("detail-untracked").is_some()
    });
    act(cx, &o, |w, _| {
        assert!(w.try_find("file:a.txt").is_some());
        assert!(w.try_find("untracked:file:new.txt").is_some());
        assert!(w.try_find("file:new.txt").is_none());
        assert!(w.try_find("detail-stash-base").is_some());
    });

    act(cx, &o, |w, cx| w.click("untracked:file:new.txt", cx));
    wait_until(cx, &o, "the diff", |w, _| {
        w.try_find("diff-list:new.txt").is_some() && w.try_find("diff-list:a.txt").is_some()
    });
    act(cx, &o, |w, cx| w.press("escape", cx));

    // The base link opens the detail of the base.
    wait_until(cx, &o, "the graph", |w, _| {
        w.try_find("detail-stash-base").is_some()
    });
    act(cx, &o, |w, cx| w.click("detail-stash-base", cx));
    let base = r + 1;
    let v = view(&o, cx);
    wait_until(cx, &o, "the base", |_, cx| {
        v.read(cx).open_detail() == Some(DetailTarget::Commit(base))
    });
}

#[gpui_kit::test]
fn ctrl_s_goes_to_the_next_stash_and_ctrl_shift_s_to_the_previous(cx: &mut TestAppContext) {
    let t = stashed();
    let o = open(cx, t.path());
    let newest = stash_row(cx, &o, &t, 0);
    let oldest = stash_row(cx, &o, &t, 1);
    let v = view(&o, cx);
    let opened = |cx: &mut TestAppContext| v.read_with(cx, |v, _| v.open_detail());

    act(cx, &o, |w, cx| w.press(shortcut(false), cx));
    assert_eq!(opened(cx), Some(DetailTarget::Commit(newest)));
    act(cx, &o, |w, cx| w.press(shortcut(false), cx));
    assert_eq!(opened(cx), Some(DetailTarget::Commit(oldest)));
    // Round again.
    act(cx, &o, |w, cx| w.press(shortcut(false), cx));
    assert_eq!(opened(cx), Some(DetailTarget::Commit(newest)));
    act(cx, &o, |w, cx| w.press(shortcut(true), cx));
    assert_eq!(opened(cx), Some(DetailTarget::Commit(oldest)));
    act(cx, &o, |w, cx| w.press(shortcut(true), cx));
    assert_eq!(opened(cx), Some(DetailTarget::Commit(newest)));
}
