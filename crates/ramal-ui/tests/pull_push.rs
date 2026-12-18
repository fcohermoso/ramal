//! Pull and Push in the tab bar and Push Branch… (PRD 01, stories 15-19 and
//! 47), against a local bare `origin`.

mod support;
use support::*;

/// `main` and `topic`, with `main` pushed to a bare `origin` that it
/// tracks. Returns the folder of the bare repo too.
fn tracked() -> (TestRepo, tempfile::TempDir, std::path::PathBuf) {
    let t = repo();
    let dir = tempfile::tempdir().unwrap();
    let bare = dir.path().join("origin.git");
    t.git(&["init", "-q", "--bare", bare.to_str().unwrap()]);
    t.git(&["remote", "add", "origin", bare.to_str().unwrap()]);
    t.git(&["push", "-q", "-u", "origin", "main"]);
    (t, dir, bare)
}

/// Another clone of `origin` pushes `n` commits to `main`.
fn colleague_pushes(t: &TestRepo, dir: &Path, bare: &Path, n: usize) -> String {
    static CLONES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n_clone = CLONES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let other = dir.join(format!("other-{n_clone}"));
    let o = other.to_str().unwrap();
    t.git(&["clone", "-q", "-b", "main", bare.to_str().unwrap(), o]);
    t.git(&["-C", o, "config", "user.name", "Colleague"]);
    t.git(&["-C", o, "config", "user.email", "colleague@ramal.invalid"]);
    t.git(&["-C", o, "config", "commit.gpgsign", "false"]);
    for i in 0..n {
        let msg = format!("colleague {i}");
        t.git(&["-C", o, "commit", "-q", "--allow-empty", "-m", &msg]);
    }
    t.git(&["-C", o, "push", "-q", "origin", "main"]);
    t.git(&["-C", o, "rev-parse", "main"]).trim().to_string()
}

fn remote_head(t: &TestRepo, bare: &Path, branch: &str) -> String {
    t.git(&[
        "--git-dir",
        bare.to_str().unwrap(),
        "rev-parse",
        &format!("refs/heads/{branch}"),
    ])
    .trim()
    .to_string()
}

fn button_label(cx: &mut TestAppContext, o: &Open, id: &str) -> String {
    let mut text = String::new();
    act(cx, o, |w, _| {
        text = w.find(id.to_string()).label().unwrap().to_string();
    });
    text
}

/// Waits until the bar shows `label` on `id`.
fn wait_for_button(cx: &mut TestAppContext, o: &Open, id: &str, label: &str) {
    let (id, label) = (id.to_string(), label.to_string());
    wait_until(cx, o, &format!("{id} to say {label}"), move |w, _| {
        w.try_find(id.clone())
            .and_then(|e| e.label().map(|l| l.to_string()))
            .as_deref()
            == Some(label.as_str())
    });
}

#[gpui_kit::test]
fn pull_and_push_show_their_counters_and_act_on_the_upstream(cx: &mut TestAppContext) {
    let (mut t, dir, bare) = tracked();
    let o = open(cx, t.path());
    wait_for_button(cx, &o, "pull", "Pull");
    assert_eq!(button_label(cx, &o, "push"), "Push");
    act(cx, &o, |w, _| {
        assert_ne!(w.find("pull").disabled(), Some(true));
        assert_ne!(w.find("push").disabled(), Some(true));
    });

    // Counted in local: the colleague's commits count once fetched.
    let theirs = colleague_pushes(&t, dir.path(), &bare, 2);
    t.git(&["fetch", "-q", "origin"]);
    view(&o, cx).update(cx, |v, cx| v.refresh(cx));
    wait_for_button(cx, &o, "pull", "Pull ↓2");

    act(cx, &o, |w, cx| w.click("pull", cx));
    wait_until(cx, &o, "the pull", |_, _| t.rev_parse("main") == theirs);
    wait_for_button(cx, &o, "pull", "Pull");

    let mine = t.commit("mine");
    view(&o, cx).update(cx, |v, cx| v.refresh(cx));
    wait_for_button(cx, &o, "push", "Push ↑1");
    act(cx, &o, |w, cx| w.click("push", cx));
    wait_until(cx, &o, "the push", |_, _| {
        remote_head(&t, &bare, "main") == mine
    });
    wait_for_button(cx, &o, "push", "Push");
    act(cx, &o, |w, _| assert!(w.try_find("action-error").is_none()));
}

#[gpui_kit::test]
fn with_head_detached_both_are_disabled(cx: &mut TestAppContext) {
    let (t, _dir, _bare) = tracked();
    let head = t.rev_parse("main");
    t.git(&["checkout", "-q", "--detach", &head]);
    let o = open(cx, t.path());
    wait_until(cx, &o, "the sync state", |_, cx| {
        view_in(&o, cx).is_some_and(|s| s.branch.is_none())
    });
    act(cx, &o, |w, _| {
        assert_eq!(w.find("pull").disabled(), Some(true));
        assert_eq!(w.find("push").disabled(), Some(true));
    });
}

/// Whether the view has read its sync state, and what it says.
fn view_in(o: &Open, cx: &App) -> Option<ramal_git::SyncState> {
    let v = o.ws.read(cx).tab_view(0)?;
    v.read(cx).sync_state().cloned()
}

#[gpui_kit::test]
fn without_upstream_pull_is_disabled_and_push_asks_where_setting_it(cx: &mut TestAppContext) {
    let (t, _dir, bare) = tracked();
    // A second remote: origin is still the one ticked.
    let dir2 = tempfile::tempdir().unwrap();
    let other = dir2.path().join("backup.git");
    t.git(&["init", "-q", "--bare", other.to_str().unwrap()]);
    t.git(&["remote", "add", "backup", other.to_str().unwrap()]);
    t.checkout("topic");
    let o = open(cx, t.path());
    wait_until(cx, &o, "the sync state", |_, cx| {
        view_in(&o, cx).is_some_and(|s| s.branch.as_deref() == Some("topic"))
    });
    act(cx, &o, |w, _| {
        assert_eq!(w.find("pull").disabled(), Some(true));
        assert_ne!(w.find("push").disabled(), Some(true));
    });

    act(cx, &o, |w, cx| w.click("push", cx));
    act(cx, &o, |w, _| {
        assert!(w.try_find("dialog").is_some());
        assert_eq!(w.find("dialog-check").checked(), Some(true), "Set Upstream");
        assert_eq!(w.find("dialog-remote:origin").checked(), Some(true));
        assert_eq!(w.find("dialog-remote:backup").checked(), Some(false));
        assert_eq!(w.find("dialog-choice:0").checked(), Some(true), "Normal");
    });
    act(cx, &o, |w, cx| w.click("dialog-ok", cx));
    let topic = t.rev_parse("topic");
    wait_until(cx, &o, "the push", |_, _| {
        remote_head(&t, &bare, "topic") == topic
    });
    assert_eq!(
        t.git(&["rev-parse", "--abbrev-ref", "topic@{upstream}"])
            .trim(),
        "origin/topic"
    );
    wait_until(cx, &o, "Pull to be enabled", |w, _| {
        w.find("pull").disabled() != Some(true)
    });
}

#[gpui_kit::test]
fn push_branch_starts_in_normal_and_force_with_lease_uses_the_hash_ramal_shows(
    cx: &mut TestAppContext,
) {
    let (t, dir, bare) = tracked();
    t.git(&[
        "commit",
        "-q",
        "--amend",
        "--allow-empty",
        "-m",
        "rewritten",
    ]);
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "main");
    wait_until(cx, &o, "the sync state", |_, cx| view_in(&o, cx).is_some());

    // The colleague pushes; Ramal has not fetched, so it still shows the
    // old origin/main.
    let theirs = colleague_pushes(&t, dir.path(), &bare, 1);
    pick(cx, &o, label("branch", "main"), "Push Branch…");
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-choice:0").checked(), Some(true), "Normal");
        assert_eq!(
            w.find("dialog-check").checked(),
            Some(false),
            "it has an upstream"
        );
        w.click("dialog-choice:1", cx);
    });
    act(cx, &o, |w, cx| w.click("dialog-ok", cx));
    wait_until(cx, &o, "the error", |w, _| {
        w.try_find("action-error").is_some()
    });
    let e = view(&o, cx)
        .read_with(cx, |v, _| v.action_error().cloned())
        .unwrap();
    assert!(
        e.command.contains("--force-with-lease=refs/heads/main:"),
        "{}",
        e.command
    );
    assert!(e.output.contains("stale info"), "{}", e.output);
    assert_eq!(remote_head(&t, &bare, "main"), theirs, "their work is kept");

    // The mode is not remembered: Normal again.
    pick(cx, &o, label("branch", "main"), "Push Branch…");
    act(cx, &o, |w, _| {
        assert_eq!(w.find("dialog-choice:0").checked(), Some(true));
        assert_eq!(w.find("dialog-choice:1").checked(), Some(false));
    });
}

#[gpui_kit::test]
fn pull_waits_for_the_operation_in_progress_and_push_does_not(cx: &mut TestAppContext) {
    let (mut t, _dir, _bare) = tracked();
    t.write("f.txt", "main\n");
    t.commit_all("main f");
    t.git(&["checkout", "-q", "topic"]);
    t.write("f.txt", "topic\n");
    t.commit_all("topic f");
    t.git(&["checkout", "-q", "main"]);
    let mut cmd = t.git_exe().command(Some(t.path()));
    cmd.args(["merge", "topic"]);
    assert!(t.git_exe().run(cmd).is_err(), "the merge stops");

    let o = open(cx, t.path());
    wait_until(cx, &o, "the operation bar", |w, _| {
        w.try_find("operation-bar").is_some()
    });
    wait_until(cx, &o, "the sync state", |_, cx| view_in(&o, cx).is_some());
    act(cx, &o, |w, _| {
        assert_eq!(w.find("pull").disabled(), Some(true));
        assert_ne!(w.find("push").disabled(), Some(true));
    });
}
