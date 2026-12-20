//! The editor of the *lista del rebase* (PRD 02, stories 61-68): Launch
//! Interactive in the rebase dialog opens it over the tab; the keyboard and
//! the drag change the list, the foot blocks what git could not do, and
//! "Lanzar rebase" runs what is shown without git asking for a message.
//! The sequence editor is a script that does what `ramal --rebase-todo
//! <plan>` does: the test binary is not Ramal.

mod support;
use support::*;

use ramal_core::rebase_list::TodoAction;
use ramal_ui::RebaseEditor;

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

fn fake_ramal(dir: &Path) -> std::path::PathBuf {
    let path = dir.join("fake ramal.sh");
    // `--rebase-todo <plan> <file>` and `--rebase-todo --message <message>
    // <file>`.
    let script = "#!/bin/sh\n\
        if [ \"$2\" = --message ]; then cp \"$3\" \"$4\"; else cp \"$2\" \"$3\"; fi\n";
    std::fs::write(&path, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

/// Opens the editor of the list of topic onto main, from the menu of
/// main, with Launch Interactive ticked.
fn open_editor(cx: &mut TestAppContext, o: &Open) -> Entity<RebaseEditor> {
    wait_for_label(cx, o, "branch", "main");
    pick(
        cx,
        o,
        label("branch", "main"),
        "Rebase current branch on Branch…",
    );
    wait_until(cx, o, "git's answer", |w, _| {
        w.try_find("dialog").is_some() && w.try_find("rebase-checking").is_none()
    });
    act(cx, o, |w, cx| {
        if w.find("rebase-interactive").checked() != Some(true) {
            w.click("rebase-interactive", cx);
        }
    });
    act(cx, o, |w, cx| w.click("dialog-ok", cx));
    wait_until(cx, o, "the editor of the list", |w, _| {
        w.try_find("rebase-list").is_some()
    });
    let v = view(o, cx);
    v.read_with(cx, |v, _| v.rebase_editor().cloned().unwrap())
}

fn actions(e: &Entity<RebaseEditor>, cx: &mut TestAppContext) -> Vec<(String, TodoAction)> {
    e.read_with(cx, |e, _| {
        e.list()
            .items()
            .iter()
            .map(|i| (i.commit.subject().to_string(), i.action))
            .collect()
    })
}

fn press(cx: &mut TestAppContext, o: &Open, keys: &[&str]) {
    for k in keys {
        act(cx, o, |w, cx| w.press(k, cx));
    }
}

fn subjects(t: &TestRepo) -> String {
    t.git(&["log", "--format=%s", "main..topic"])
}

#[gpui_kit::test]
fn the_keyboard_squashes_and_launches_without_git_asking(cx: &mut TestAppContext) {
    let t = topic_repo();
    let dir = tempfile::tempdir().unwrap();
    let program = fake_ramal(dir.path());
    let o = open(cx, t.path());
    cx.update(|cx| ramal_ui::use_rebase_todo_program(program, cx));
    let e = open_editor(cx, &o);
    // Oldest first, all pick, and nothing changed yet.
    assert_eq!(
        actions(&e, cx),
        [
            ("a".into(), TodoAction::Pick),
            ("b".into(), TodoAction::Pick),
            ("c".into(), TodoAction::Pick)
        ]
    );
    act(cx, &o, |w, _| {
        assert!(w.try_find("foot-unchanged").is_some());
        assert!(w.try_find("panel-pick").is_some());
    });
    // A squash first has nothing to join: ⛔ and no launch.
    press(cx, &o, &["s"]);
    act(cx, &o, |w, _| {
        assert!(w.try_find(("todo-orphan", 0usize)).is_some());
        assert!(w.try_find("foot-orphan").is_some());
        assert!(w.try_find("panel-orphan").is_some());
        assert_eq!(w.find("rebase-list-launch").disabled(), Some(true));
    });
    // b squashed into a, c dropped.
    press(cx, &o, &["p", "down", "s", "down", "d"]);
    assert_eq!(
        actions(&e, cx),
        [
            ("a".into(), TodoAction::Pick),
            ("b".into(), TodoAction::Squash),
            ("c".into(), TodoAction::Drop)
        ]
    );
    act(cx, &o, |w, _| assert!(w.try_find("panel-drop").is_some()));
    press(cx, &o, &["up"]);
    e.read_with(cx, |e, cx| {
        assert_eq!(e.selected(), 1);
        assert_eq!(e.message_text(cx), "a\n\nb");
    });
    act(cx, &o, |w, _| {
        assert!(w.try_find("panel-message").is_some());
        assert_ne!(w.find("rebase-list-launch").disabled(), Some(true));
    });
    press(cx, &o, &["ctrl-enter"]);
    wait_until(cx, &o, "the rebase", |w, _| {
        w.try_find("rebase-list").is_none() && subjects(&t) == "a\n"
    });
    assert_eq!(t.git(&["log", "-1", "--format=%B"]), "a\n\nb\n\n");
    assert!(!t.path().join("c.txt").exists());
    assert!(t.path().join("b.txt").exists());
    // Launch Interactive is remembered.
    wait_until(cx, &o, "the choice saved", |_, _| {
        o.store.load().dialogs.rebase_interactive
    });
}

#[gpui_kit::test]
fn a_reword_typed_in_the_panel_and_a_move(cx: &mut TestAppContext) {
    let t = topic_repo();
    let dir = tempfile::tempdir().unwrap();
    let program = fake_ramal(dir.path());
    let o = open(cx, t.path());
    cx.update(|cx| ramal_ui::use_rebase_todo_program(program, cx));
    let e = open_editor(cx, &o);
    // c to the top with Alt+↑, twice.
    press(cx, &o, &["down", "down", "alt-up", "alt-up"]);
    assert_eq!(
        actions(&e, cx)
            .iter()
            .map(|(s, _)| s.as_str())
            .collect::<Vec<_>>(),
        ["c", "a", "b"]
    );
    e.read_with(cx, |e, _| assert_eq!(e.selected(), 0));
    // R takes the focus to the message.
    press(cx, &o, &["r", select_all()]);
    act(cx, &o, |w, cx| w.input("# c, reworded", cx));
    act(cx, &o, |w, _| {
        assert!(w.try_find("panel-reset").is_some());
    });
    // Esc leaves the message; a second Esc would cancel.
    press(cx, &o, &["escape"]);
    act(cx, &o, |w, _| assert!(w.try_find("rebase-list").is_some()));
    press(cx, &o, &["ctrl-enter"]);
    wait_until(cx, &o, "the rebase", |w, _| {
        w.try_find("rebase-list").is_none() && subjects(&t) == "b\na\n# c, reworded\n"
    });
}

#[gpui_kit::test]
fn a_row_dragged_by_its_handle(cx: &mut TestAppContext) {
    let t = topic_repo();
    let o = open(cx, t.path());
    let e = open_editor(cx, &o);
    act(cx, &o, |w, cx| {
        w.drag_to(("todo-handle", 0usize), ("todo", 2usize), cx)
    });
    let order = |cx: &mut TestAppContext| {
        actions(&e, cx)
            .into_iter()
            .map(|(s, _)| s)
            .collect::<Vec<_>>()
    };
    assert_eq!(order(cx), ["b", "a", "c"]);
    act(cx, &o, |w, cx| {
        w.drag_to(("todo-handle", 0usize), "todo-end", cx)
    });
    assert_eq!(order(cx), ["a", "c", "b"]);
    e.read_with(cx, |e, _| assert_eq!(e.selected(), 2));
}

#[gpui_kit::test]
fn escape_cancels_without_touching_anything(cx: &mut TestAppContext) {
    let t = topic_repo();
    let before = t.rev_parse("topic");
    let o = open(cx, t.path());
    open_editor(cx, &o);
    press(cx, &o, &["d", "escape"]);
    wait_until(cx, &o, "back to the graph", |w, _| {
        w.try_find("rebase-list").is_none()
    });
    settle(cx, &o);
    assert_eq!(t.rev_parse("topic"), before);
    assert!(!t.path().join(".git/rebase-merge").exists());
}

/// A reword that stops on a conflict, resolved and continued from the bar:
/// the commit gets the message written in the editor, `#` lines and all,
/// whatever git adds to its own (PRD 02, "Decidido en el corte 11").
#[gpui_kit::test]
fn continue_after_a_conflict_keeps_the_message_written(cx: &mut TestAppContext) {
    let mut t = TestRepo::new();
    t.write("f.txt", "base\n");
    t.commit_all("base");
    t.git(&["checkout", "-q", "-b", "topic"]);
    t.write("f.txt", "one\n");
    t.commit_all("one");
    t.write("f.txt", "two\n");
    t.commit_all("two");
    t.checkout("main");
    t.write("m.txt", "main\n");
    t.commit_all("main work");
    t.checkout("topic");
    let dir = tempfile::tempdir().unwrap();
    let program = fake_ramal(dir.path());
    let o = open(cx, t.path());
    cx.update(|cx| ramal_ui::use_rebase_todo_program(program, cx));
    open_editor(cx, &o);
    // two first, reworded: it does not apply on main.
    press(cx, &o, &["down", "alt-up", "r", select_all()]);
    act(cx, &o, |w, cx| w.input("# two, reworded", cx));
    press(cx, &o, &["ctrl-enter"]);
    wait_until(cx, &o, "the editor to close", |w, _| {
        w.try_find("rebase-list").is_none()
    });
    let v = view(&o, cx);
    let refresh = if cfg!(target_os = "macos") {
        "cmd-r"
    } else {
        "ctrl-r"
    };
    // one stops again after two.
    for text in ["two\n", "one\n"] {
        wait_until(cx, &o, "the conflict", |_, _| {
            t.git(&["diff", "--name-only", "--diff-filter=U"]) == "f.txt\n"
        });
        t.write("f.txt", text);
        t.git(&["add", "f.txt"]);
        act(cx, &o, |w, cx| w.press(refresh, cx));
        wait_until(cx, &o, "Continue", |w, cx| {
            v.read(cx).conflicts().is_empty()
                && w.try_find("operation-continue")
                    .is_some_and(|b| b.disabled() != Some(true))
        });
        act(cx, &o, |w, cx| w.click("operation-continue", cx));
        // Git has answered: the next conflict, or the end.
        wait_until(cx, &o, "the next step", |_, cx| !v.read(cx).is_busy());
    }
    wait_until(cx, &o, "the end of the rebase", |w, _| {
        w.try_find("operation-bar").is_none()
    });
    assert_eq!(
        t.git(&["log", "--format=%B|", "main..topic"]),
        "one\n|\n# two, reworded\n|\n"
    );
}
