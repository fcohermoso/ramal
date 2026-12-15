//! The commit menu (PRD story 41): right click on a row to tag it, branch
//! from it, check it out, cherry-pick or revert it (picking the side of a
//! merge), merge it, reset to it and copy its hash or subject.

mod support;
use support::*;

const MENU: [&str; 9] = [
    "Add Tag…",
    "Create Branch…",
    "Checkout…",
    "Cherry Pick…",
    "Revert…",
    "Merge into current branch…",
    "Reset current branch to this Commit…",
    "Copy Commit Hash",
    "Copy Commit Subject",
];

fn git(t: &TestRepo, args: &[&str]) -> String {
    t.git(args).trim().to_string()
}

/// The row of `hash`, once the view has it loaded.
fn row_of(cx: &mut TestAppContext, o: &Open, hash: &str) -> usize {
    let v = view(o, cx);
    let mut found = None;
    wait_until(cx, o, &format!("the row of {hash}"), |_, cx| {
        let v = v.read(cx);
        found =
            (0..v.history_len()).find(|&r| v.commit_id(r).is_some_and(|id| id.to_string() == hash));
        found.is_some()
    });
    let r = found.unwrap();
    wait_until(cx, o, "the row on screen", |w, _| {
        w.try_find(("row", r)).is_some()
    });
    r
}

fn row(r: usize) -> (&'static str, usize) {
    ("row", r)
}

/// `base`; `side` adds s.txt, `main` adds m.txt and merges `side` for
/// real; `target` stays at `base`.
fn merged() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("base.txt", "base\n");
    t.commit_all("base");
    t.branch("target");
    t.branch("side");
    t.checkout("side");
    t.write("s.txt", "side\n");
    t.commit_all("side work");
    t.checkout("main");
    t.write("m.txt", "main\n");
    t.commit_all("main work");
    t.git(&["merge", "-q", "--no-ff", "-m", "merge side", "side"]);
    t
}

#[gpui_kit::test]
fn a_commit_has_its_menu(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    let r = row_of(cx, &o, &t.rev_parse("HEAD"));
    assert_eq!(menu_labels(cx, &o, row(r), &MENU), MENU);
}

#[gpui_kit::test]
fn a_right_click_on_a_label_still_opens_the_labels_menu(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    let found = menu_labels(
        cx,
        &o,
        label("branch", "topic"),
        &["Rename Branch…", "Add Tag…"],
    );
    assert_eq!(found, ["Rename Branch…"]);
}

#[gpui_kit::test]
fn tags_are_annotated_by_default_or_lightweight(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    let head = t.rev_parse("HEAD");
    let r = row_of(cx, &o, &head);

    pick(cx, &o, row(r), "Add Tag…");
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-choice:0").checked(), Some(true), "Annotated");
        assert_eq!(w.find("dialog-choice:1").checked(), Some(false));
        w.input("bad name", cx);
    });
    wait_until(cx, &o, "the warning", |w, _| {
        w.try_find("dialog-invalid").is_some()
    });
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-ok").disabled(), Some(true));
        w.press(select_all(), cx);
        w.input("v1", cx);
    });
    act(cx, &o, |w, cx| w.click("dialog-message", cx));
    act(cx, &o, |w, cx| w.input("first release", cx));
    wait_until(cx, &o, "a valid name", |w, _| {
        w.find("dialog-ok").disabled() != Some(true)
    });
    act(cx, &o, |w, cx| w.click("dialog-ok", cx));
    wait_until(cx, &o, "the tag", |_, _| t.git(&["tag"]).trim() == "v1");
    assert_eq!(git(&t, &["cat-file", "-t", "v1"]), "tag");
    assert_eq!(
        git(&t, &["tag", "-l", "--format=%(contents:subject)", "v1"]),
        "first release"
    );
    assert_eq!(git(&t, &["rev-parse", "v1^{commit}"]), head);

    let parent = t.rev_parse("HEAD~1");
    let r = row_of(cx, &o, &parent);
    pick(cx, &o, row(r), "Add Tag…");
    act(cx, &o, |w, cx| w.input("light", cx));
    act(cx, &o, |w, cx| w.click("dialog-choice:1", cx));
    wait_until(cx, &o, "a valid name", |w, _| {
        w.find("dialog-ok").disabled() != Some(true)
    });
    act(cx, &o, |w, cx| w.press("enter", cx));
    wait_until(cx, &o, "the tag", |_, _| {
        t.git(&["tag", "-l", "light"]).trim() == "light"
    });
    assert_eq!(git(&t, &["cat-file", "-t", "light"]), "commit");
    assert_eq!(git(&t, &["rev-parse", "light"]), parent);
}

#[gpui_kit::test]
fn a_branch_is_created_at_a_commit_and_a_commit_is_checked_out(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    let first = t.rev_parse("main~1");
    let r = row_of(cx, &o, &first);

    pick(cx, &o, row(r), "Create Branch…");
    act(cx, &o, |w, cx| w.input("here", cx));
    wait_until(cx, &o, "a valid name", |w, _| {
        w.find("dialog-ok").disabled() != Some(true)
    });
    act(cx, &o, |w, cx| w.press("enter", cx));
    wait_until(cx, &o, "the branch", |_, _| {
        branches(&t).contains(&"here".to_string())
    });
    assert_eq!(t.rev_parse("here"), first);
    assert_eq!(head(&t), "main");

    let r = row_of(cx, &o, &first);
    pick(cx, &o, row(r), "Checkout…");
    act(cx, &o, |w, cx| w.press("enter", cx));
    wait_until(cx, &o, "the checkout", |_, _| t.rev_parse("HEAD") == first);
    assert_eq!(git(&t, &["rev-parse", "--abbrev-ref", "HEAD"]), "HEAD");
}

#[gpui_kit::test]
fn cherry_pick_and_revert_ask_for_the_side_only_of_a_merge(cx: &mut TestAppContext) {
    let t = merged();
    let merge = t.rev_parse("main");
    let side = t.rev_parse("side");
    t.checkout("target");
    let o = open(cx, t.path());

    // Not a merge: nothing to pick.
    let r = row_of(cx, &o, &side);
    pick(cx, &o, row(r), "Cherry Pick…");
    act(cx, &o, |w, cx| {
        assert!(w.try_find("dialog-choice:0").is_none());
        w.press("escape", cx);
    });

    // A merge: its first parent is picked unless told otherwise.
    let r = row_of(cx, &o, &merge);
    pick(cx, &o, row(r), "Cherry Pick…");
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-choice:0").checked(), Some(true));
        assert_eq!(w.find("dialog-choice:1").checked(), Some(false));
        w.press("enter", cx);
    });
    wait_until(cx, &o, "the cherry-pick", |_, _| {
        t.path().join("s.txt").exists()
    });
    assert!(!t.path().join("m.txt").exists());
    // The new commit moves the rows below it.
    row_of(cx, &o, &t.rev_parse("HEAD"));

    t.checkout("main");
    let r = row_of(cx, &o, &merge);
    pick(cx, &o, row(r), "Revert…");
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-choice:0").checked(), Some(true));
        w.press("enter", cx);
    });
    wait_until(cx, &o, "the revert", |_, _| {
        !t.path().join("s.txt").exists()
    });
    assert_eq!(
        git(&t, &["log", "-1", "--format=%s"]),
        "Revert \"merge side\""
    );
}

#[gpui_kit::test]
fn a_commit_is_merged_with_a_merge_commit_by_default(cx: &mut TestAppContext) {
    let t = repo();
    let topic = t.rev_parse("topic");
    let o = open(cx, t.path());
    let r = row_of(cx, &o, &topic);
    pick(cx, &o, row(r), "Merge into current branch…");
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-check").checked(), Some(true));
        w.press("enter", cx);
    });
    wait_until(cx, &o, "the merge", |_, _| {
        git(&t, &["rev-list", "--parents", "-n1", "HEAD"])
            .split_whitespace()
            .count()
            == 3
    });
}

#[gpui_kit::test]
fn reset_is_mixed_by_default(cx: &mut TestAppContext) {
    let mut t = TestRepo::new();
    t.write("f.txt", "one\n");
    t.commit_all("one");
    t.write("f.txt", "two\n");
    t.commit_all("two");
    let one = t.rev_parse("HEAD~1");
    let o = open(cx, t.path());

    let r = row_of(cx, &o, &one);
    pick(cx, &o, row(r), "Reset current branch to this Commit…");
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-choice:0").checked(), Some(false), "Soft");
        assert_eq!(w.find("dialog-choice:1").checked(), Some(true), "Mixed");
        assert_eq!(w.find("dialog-choice:2").checked(), Some(false), "Hard");
        w.press("enter", cx);
    });
    wait_until(cx, &o, "the reset", |_, _| t.rev_parse("HEAD") == one);
    assert_eq!(git(&t, &["diff", "--cached", "--name-only"]), "");
    assert_eq!(git(&t, &["diff", "--name-only"]), "f.txt");
}

#[gpui_kit::test]
fn the_hash_and_the_subject_are_copied(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    let head = t.rev_parse("HEAD");
    let r = row_of(cx, &o, &head);
    pick(cx, &o, row(r), "Copy Commit Hash");
    let copied = cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(copied.as_deref(), Some(head.as_str()));
    pick(cx, &o, row(r), "Copy Commit Subject");
    let copied = cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(copied.as_deref(), Some("main work"));
}

#[gpui_kit::test]
fn a_click_on_a_dialog_does_not_reach_the_rows_under_it(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    pick(cx, &o, ("row", 0usize), "Checkout…");
    let v = view(&o, cx);
    act(cx, &o, |w, cx| {
        assert!(w.try_find("dialog").is_some());
        let at = w.find(("row", 1usize)).bounds().center();
        click_point(w, at, cx);
    });
    v.read_with(cx, |v, _| assert_eq!(v.open_detail(), None));
}
