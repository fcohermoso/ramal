//! Rebase and Drop from the menus (PRD 02, stories 58-60 and 69): the
//! dialog checks with git before it lets anything run, Ignore Date is
//! remembered per repo, and Drop goes through the sequence editor. Here the
//! editor is a script that does what `ramal --rebase-todo <plan>` does: the
//! test binary is not Ramal.

mod support;
use support::*;

use ramal_test_support::EPOCH;

/// `base`, then `main work` on main; `topic`, checked out, adds `a`, `b`
/// and `c`, a file each.
fn topic_repo() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("base.txt", "base\n");
    t.commit_all("base");
    t.git(&["checkout", "-q", "-b", "topic"]);
    for name in ["a", "b", "c"] {
        t.write(&format!("{name}.txt"), "new\n");
        t.commit_all(name);
    }
    t.checkout("main");
    t.write("m.txt", "main\n");
    t.commit_all("main work");
    t.checkout("topic");
    t
}

fn subjects(t: &TestRepo) -> String {
    t.git(&["log", "--format=%s"])
}

/// The row of `hash`, once the view has it loaded and on screen.
fn row_of(cx: &mut TestAppContext, o: &Open, hash: &str) -> (&'static str, usize) {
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
    ("row", r)
}

/// Waits for git's answer to the dialog.
fn checked(cx: &mut TestAppContext, o: &Open) {
    wait_until(cx, o, "git's answer", |w, _| {
        w.try_find("dialog").is_some() && w.try_find("rebase-checking").is_none()
    });
}

/// A script that copies the plan over git's list, as
/// `ramal --rebase-todo <plan> <file>` does.
fn fake_ramal(dir: &Path) -> std::path::PathBuf {
    let path = dir.join("fake ramal.sh");
    std::fs::write(&path, "#!/bin/sh\ncp \"$2\" \"$3\"\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

#[gpui_kit::test]
fn a_rebase_onto_a_branch_remembers_ignore_date_in_the_repo(cx: &mut TestAppContext) {
    let t = topic_repo();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "main");
    pick(
        cx,
        &o,
        label("branch", "main"),
        "Rebase current branch on Branch…",
    );
    checked(cx, &o);
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("rebase-ignore-date").checked(), Some(false));
        assert!(w.try_find("rebase-ignore-date-note").is_some());
        // Launch Interactive is up to the person (corte 11).
        assert_ne!(w.find("rebase-interactive").disabled(), Some(true));
        assert!(w.try_find("rebase-merges").is_none());
        assert_ne!(w.find("dialog-ok").disabled(), Some(true));
        w.click("rebase-ignore-date", cx);
    });
    act(cx, &o, |w, cx| w.click("dialog-ok", cx));
    wait_until(cx, &o, "the rebase", |_, _| {
        subjects(&t) == "c\nb\na\nmain work\nbase\n"
    });
    // Today's date on every commit of the range.
    let dates = t.git(&["log", "-3", "--format=%at"]);
    assert!(
        dates
            .lines()
            .all(|d| d.parse::<i64>().unwrap() > EPOCH + 86_400 * 365),
        "{dates}"
    );
    wait_until(cx, &o, "Ignore Date saved for the repo", |_, _| {
        o.store
            .load()
            .repo(t.path())
            .is_some_and(|r| r.rebase_ignore_date)
    });

    // main is now in topic: nothing to rebase onto it.
    settle(cx, &o);
    wait_for_label(cx, &o, "branch", "main");
    act(cx, &o, |w, cx| w.right_click(label("branch", "main"), cx));
    wait_for_menu(cx, &o);
    act(cx, &o, |w, cx| {
        let entry = w
            .within("popup-menu")
            .find_by_label("Rebase current branch on Branch…");
        assert_eq!(entry.disabled(), Some(true));
        w.within("popup-menu").press("escape", cx);
    });

    // The next dialog of this repo starts ticked.
    t.checkout("main");
    let v = view(&o, cx);
    wait_until(cx, &o, "HEAD on main", |_, cx| {
        v.read(cx).current_branch().as_deref() == Some("main")
    });
    let r = row_of(cx, &o, &t.rev_parse("topic"));
    pick(cx, &o, r, "Rebase current branch on this Commit…");
    checked(cx, &o);
    act(cx, &o, |w, _| {
        assert_eq!(w.find("rebase-ignore-date").checked(), Some(true));
    });
}

#[gpui_kit::test]
fn the_rebase_dialog_warns_of_merges_and_blocks_with_changes(cx: &mut TestAppContext) {
    let mut t = topic_repo();
    t.git(&["checkout", "-q", "-b", "side", "topic~1"]);
    t.write("s.txt", "side\n");
    t.commit_all("side");
    t.checkout("topic");
    t.merge(&["side"], "merge side");
    let o = open(cx, t.path());
    let r = row_of(cx, &o, &t.rev_parse("main"));
    pick(cx, &o, r, "Rebase current branch on this Commit…");
    checked(cx, &o);
    act(cx, &o, |w, cx| {
        assert!(w.try_find("rebase-merges").is_some());
        assert_eq!(w.find("rebase-interactive").checked(), Some(false));
        assert_eq!(w.find("rebase-interactive").disabled(), Some(true));
        assert!(w.try_find("rebase-uncommitted").is_none());
        // A merge is no reason not to rebase: it gets flattened.
        assert_ne!(w.find("dialog-ok").disabled(), Some(true));
        w.press("escape", cx);
    });

    t.write("a.txt", "changed\n");
    let r = row_of(cx, &o, &t.rev_parse("main"));
    pick(cx, &o, r, "Rebase current branch on this Commit…");
    checked(cx, &o);
    act(cx, &o, |w, _| {
        assert!(w.try_find("rebase-uncommitted").is_some());
        assert_eq!(w.find("dialog-ok").disabled(), Some(true));
    });
}

#[gpui_kit::test]
fn drop_removes_a_commit_through_the_sequence_editor(cx: &mut TestAppContext) {
    let t = topic_repo();
    let dir = tempfile::tempdir().unwrap();
    let program = fake_ramal(dir.path());
    let o = open(cx, t.path());
    cx.update(|cx| ramal_ui::use_rebase_todo_program(program, cx));
    let r = row_of(cx, &o, &t.rev_parse("topic~1"));
    pick(cx, &o, r, "Drop…");
    checked(cx, &o);
    act(cx, &o, |w, cx| {
        assert_ne!(w.find("dialog-ok").disabled(), Some(true));
        w.click("dialog-ok", cx);
    });
    wait_until(cx, &o, "the drop", |_, _| subjects(&t) == "c\na\nbase\n");
    assert!(!t.path().join("b.txt").exists());
    // No Ignore Date.
    let date: i64 = t
        .git(&["log", "-1", "--format=%at"])
        .trim()
        .parse()
        .unwrap();
    assert!(date < EPOCH + 86_400);
}

#[gpui_kit::test]
fn drop_is_disabled_with_its_reason(cx: &mut TestAppContext) {
    let mut t = topic_repo();
    t.git(&["checkout", "-q", "-b", "side", "topic~1"]);
    t.write("s.txt", "side\n");
    t.commit_all("side");
    t.checkout("topic");
    t.merge(&["side"], "merge side");
    let o = open(cx, t.path());
    for (rev, reason) in [
        ("main", "The commit is not in the history of HEAD"),
        ("topic", "The commit is a merge"),
        ("topic~2", "There are merges after the commit"),
    ] {
        let r = row_of(cx, &o, &t.rev_parse(rev));
        settle(cx, &o);
        act(cx, &o, |w, cx| w.right_click(r, cx));
        wait_for_menu(cx, &o);
        act(cx, &o, |w, cx| {
            let entry = w.within("popup-menu").find_by_label("Drop…");
            assert_eq!(entry.disabled(), Some(true), "{rev}");
            assert!(w.try_find("blocked:Drop…").is_some(), "{rev}: tooltip");
            w.within("popup-menu").press("escape", cx);
        });
        let v = view(&o, cx);
        v.read_with(cx, |v, _| {
            let facts = v.command_facts();
            let a =
                ramal_ui::commands::availability(ramal_ui::commands::Command::DropCommit, &facts);
            match a {
                ramal_ui::commands::Availability::Blocked(b) => assert_eq!(b.reason(), reason),
                other => panic!("{rev}: {other:?}"),
            }
        });
    }
}
