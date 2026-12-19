//! The bar of the operation in progress with the kinds of Phase 2 (PRD 02,
//! stories 49-53): a rebase with its step and Skip, a stop by `edit`,
//! "Continue with Another Message…", a squash and a sequence of
//! `cherry-pick -n` that can only be aborted. The states come from real
//! git, as a user would leave them in a terminal.

mod support;
use support::*;

use ramal_git::{OperationKind, Step};

/// `main` changes `f.txt`; `topic` changes it three times, with commits by
/// another author. `origin/main` is `main`, and HEAD is on `topic`.
fn rebase_repo() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("f.txt", "base\n");
    t.commit_all("base");
    t.git(&["checkout", "-q", "-b", "topic"]);
    for i in 1..=3 {
        t.write("f.txt", format!("topic {i}\n"));
        t.git(&["add", "-A"]);
        t.git(&[
            "commit",
            "-q",
            "--author",
            "Orig <orig@ramal.invalid>",
            "-m",
            &format!("topic {i}"),
        ]);
    }
    t.git(&["checkout", "-q", "main"]);
    t.write("f.txt", "main\n");
    t.commit_all("main work");
    t.remote_branch("main", "main");
    t.git(&["checkout", "-q", "topic"]);
    t
}

/// Runs git as the user would in a terminal, expecting it to stop.
fn stops(t: &TestRepo, args: &[&str]) {
    let mut cmd = t.git_exe().command(Some(t.path()));
    cmd.args(args).env("GIT_EDITOR", ":");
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
fn a_rebase_from_the_terminal_shows_its_step_and_skip(cx: &mut TestAppContext) {
    let t = rebase_repo();
    let before = t.rev_parse("topic");
    stops(&t, &["rebase", "origin/main"]);
    let o = open(cx, t.path());
    wait_for_bar(cx, &o);
    let v = view(&o, cx);
    v.read_with(cx, |v, _| {
        let op = v.operation().unwrap();
        assert_eq!(op.kind, OperationKind::Rebase);
        assert_eq!(op.subject.as_deref(), Some("topic"));
        assert_eq!(op.target.as_deref(), Some("origin/main"));
        assert_eq!(
            op.step,
            Some(Step {
                current: 1,
                total: 3
            })
        );
    });
    act(cx, &o, |w, _| {
        assert_eq!(w.find("operation-continue").disabled(), Some(true));
        assert_eq!(
            w.find("operation-continue-message").disabled(),
            Some(true),
            "not with conflicts"
        );
        assert!(w.try_find("operation-skip").is_some());
        assert!(w.try_find("operation-step").is_some());
    });

    // Skipped, the second commit conflicts too.
    act(cx, &o, |w, cx| w.click("operation-skip", cx));
    wait_until(cx, &o, "the next commit", |_, cx| {
        v.read(cx)
            .operation()
            .and_then(|op| op.step)
            .is_some_and(|s| s.current == 2)
    });

    // Abort asks first, and puts the branch back.
    act(cx, &o, |w, cx| w.click("operation-abort", cx));
    act(cx, &o, |w, _| assert!(w.try_find("dialog").is_some()));
    act(cx, &o, |w, cx| w.click("dialog-ok", cx));
    wait_without_bar(cx, &o);
    assert_eq!(t.rev_parse("HEAD"), before);
    assert_eq!(head(&t), "topic");
}

#[gpui_kit::test]
fn a_stop_by_edit_rewords_the_commit_with_another_message(cx: &mut TestAppContext) {
    let t = rebase_repo();
    let mut cmd = t.git_exe().command(Some(t.path()));
    cmd.args(["rebase", "-i", "HEAD~2"])
        .env("GIT_SEQUENCE_EDITOR", "sed -i -e '1s/^pick/edit/'")
        .env("GIT_EDITOR", ":");
    t.git_exe().run(cmd).unwrap();
    let o = open(cx, t.path());
    wait_for_bar(cx, &o);
    let v = view(&o, cx);
    v.read_with(cx, |v, _| {
        assert_eq!(v.operation().unwrap().editing.as_deref(), Some("topic 2"));
    });
    act(cx, &o, |w, _| {
        assert_ne!(w.find("operation-continue").disabled(), Some(true));
        assert_ne!(w.find("operation-continue-message").disabled(), Some(true));
    });

    act(cx, &o, |w, cx| w.click("operation-continue-message", cx));
    wait_until(cx, &o, "the message", |w, _| {
        w.try_find("dialog-textarea").is_some()
    });
    // Enter is a new line; Ctrl+Enter goes on.
    act(cx, &o, |w, cx| {
        w.press(select_all(), cx);
        w.input("#2 reworded", cx);
        w.press("enter", cx);
        w.input("body", cx);
    });
    act(cx, &o, |w, _| assert!(w.try_find("dialog").is_some()));
    act(cx, &o, |w, cx| w.press("ctrl-enter", cx));
    wait_without_bar(cx, &o);
    assert_eq!(
        t.git(&["log", "-1", "--format=%B|%an", "HEAD~1"]),
        "#2 reworded\nbody\n|Orig\n"
    );
    assert_eq!(t.git(&["log", "-1", "--format=%s"]).trim(), "topic 3");
}

#[gpui_kit::test]
fn a_squash_has_no_skip_and_continues_with_one_parent(cx: &mut TestAppContext) {
    let t = rebase_repo();
    t.git(&["checkout", "-q", "main"]);
    stops(&t, &["merge", "--squash", "--ff", "topic"]);
    let o = open(cx, t.path());
    wait_for_bar(cx, &o);
    act(cx, &o, |w, _| {
        assert!(w.try_find("operation-skip").is_none());
        assert!(w.try_find("operation-continue-message").is_some());
    });
    t.write("f.txt", "resolved\n");
    t.git(&["add", "f.txt"]);
    wait_until(cx, &o, "Continue", |w, _| {
        w.find("operation-continue").disabled() != Some(true)
    });
    act(cx, &o, |w, cx| w.click("operation-continue", cx));
    wait_without_bar(cx, &o);
    assert_eq!(
        t.git(&["log", "-1", "--format=%P"])
            .split_whitespace()
            .count(),
        1
    );
}

#[gpui_kit::test]
fn a_sequence_without_commit_from_the_terminal_only_aborts(cx: &mut TestAppContext) {
    let t = rebase_repo();
    t.git(&["checkout", "-q", "main"]);
    let before = t.rev_parse("HEAD");
    stops(&t, &["cherry-pick", "-n", "main..topic"]);
    let o = open(cx, t.path());
    wait_for_bar(cx, &o);
    act(cx, &o, |w, _| {
        assert!(w.try_find("operation-continue").is_none());
        assert!(w.try_find("operation-continue-message").is_none());
        assert!(w.try_find("operation-skip").is_none());
        assert!(w.try_find("operation-abort").is_some());
    });
    act(cx, &o, |w, cx| w.click("operation-abort", cx));
    act(cx, &o, |w, cx| w.click("dialog-ok", cx));
    wait_without_bar(cx, &o);
    assert_eq!(t.rev_parse("HEAD"), before);
}
