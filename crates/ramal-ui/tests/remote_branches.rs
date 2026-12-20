//! Remote branches (PRD 01, stories 20-24 and 47): the menu of a remote
//! branch, "Also delete it on the remote" in Delete Branch, Fetch into
//! local branch, Pull into current branch and the checkout of a remote
//! branch whose name exists in local, against a local bare `origin`.

mod support;
use support::*;

const REMOTE_MENU: [&str; 5] = [
    "Checkout Branch…",
    "Delete Remote Branch…",
    "Fetch into local branch…",
    "Pull into current branch…",
    "Copy Branch Name",
];

/// `main` (checked out) and `topic`, both pushed to a bare `origin` that
/// they track. Returns the folder of the bare repo too.
fn tracked() -> (TestRepo, tempfile::TempDir, std::path::PathBuf) {
    let t = repo();
    let dir = tempfile::tempdir().unwrap();
    let bare = dir.path().join("origin.git");
    t.git(&["init", "-q", "--bare", bare.to_str().unwrap()]);
    t.git(&["remote", "add", "origin", bare.to_str().unwrap()]);
    t.git(&["push", "-q", "-u", "origin", "main", "topic"]);
    (t, dir, bare)
}

/// Another clone of `origin` pushes `n` commits to `branch`.
fn colleague_pushes(t: &TestRepo, dir: &Path, bare: &Path, branch: &str, n: usize) -> String {
    static CLONES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = CLONES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let other = dir.join(format!("other-{k}"));
    let o = other.to_str().unwrap();
    t.git(&["clone", "-q", "-b", branch, bare.to_str().unwrap(), o]);
    t.git(&["-C", o, "config", "user.name", "Colleague"]);
    t.git(&["-C", o, "config", "user.email", "colleague@ramal.invalid"]);
    t.git(&["-C", o, "config", "commit.gpgsign", "false"]);
    for i in 0..n {
        let msg = format!("colleague {i}");
        t.git(&["-C", o, "commit", "-q", "--allow-empty", "-m", &msg]);
    }
    t.git(&["-C", o, "push", "-q", "origin", branch]);
    t.git(&["-C", o, "rev-parse", branch]).trim().to_string()
}

fn on_remote(t: &TestRepo, bare: &Path, branch: &str) -> bool {
    t.git(&["ls-remote", "--heads", bare.to_str().unwrap()])
        .contains(&format!("refs/heads/{branch}"))
}

/// Opens `t` and waits for its labels and what Pull and Push read. The
/// labels are not combined, so that `origin/topic` has its own.
fn open_tracked(cx: &mut TestAppContext, t: &TestRepo) -> Open {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("settings.toml"),
        "[presentation]\ncombine_labels = false\n",
    )
    .unwrap();
    let store = StateFile::at(dir.path().join("state.json"));
    let o = open_with(cx, t.path(), store, dir);
    wait_for_label(cx, &o, "remote", "origin/topic");
    wait_until(cx, &o, "the sync state", |_, cx| {
        o.ws.read(cx)
            .tab_view(0)
            .is_some_and(|v| v.read(cx).sync_state().is_some())
    });
    o
}

fn refresh(cx: &mut TestAppContext, o: &Open) {
    view(o, cx).update(cx, |v, cx| v.refresh(cx));
}

#[gpui_kit::test]
fn a_remote_branch_is_deleted_on_the_remote_after_confirming(cx: &mut TestAppContext) {
    let (t, _dir, bare) = tracked();
    let o = open_tracked(cx, &t);
    // topic exists in local and is not the current branch.
    assert_eq!(
        menu_labels(cx, &o, label("remote", "origin/topic"), &REMOTE_MENU),
        REMOTE_MENU
    );
    // main is the current one: nothing to fetch into.
    let mut without_fetch = REMOTE_MENU.to_vec();
    without_fetch.retain(|l| *l != "Fetch into local branch…");
    assert_eq!(
        menu_labels(cx, &o, label("remote", "origin/main"), &REMOTE_MENU),
        without_fetch
    );

    pick(
        cx,
        &o,
        label("remote", "origin/topic"),
        "Delete Remote Branch…",
    );
    act(cx, &o, |w, cx| {
        assert!(w.try_find("dialog").is_some(), "it asks first");
        assert!(w.try_find("dialog-check").is_none());
        w.press("escape", cx);
    });
    assert!(on_remote(&t, &bare, "topic"));

    pick(
        cx,
        &o,
        label("remote", "origin/topic"),
        "Delete Remote Branch…",
    );
    act(cx, &o, |w, cx| w.press("enter", cx));
    wait_until(cx, &o, "the delete", |w, _| {
        w.try_find(label("remote", "origin/topic")).is_none()
    });
    assert!(!on_remote(&t, &bare, "topic"));
    assert!(
        branches(&t).contains(&"topic".to_string()),
        "the local stays"
    );
    act(cx, &o, |w, _| assert!(w.try_find("action-error").is_none()));
}

#[gpui_kit::test]
fn delete_branch_offers_its_upstream_unticked_every_time(cx: &mut TestAppContext) {
    let (t, _dir, bare) = tracked();
    t.branch("solo");
    t.git(&["branch", "other", "main"]);
    t.git(&["push", "-q", "-u", "origin", "other"]);
    let o = open_tracked(cx, &t);
    wait_for_label(cx, &o, "branch", "solo");

    // Without an upstream there is nothing to delete on the remote.
    pick(cx, &o, label("branch", "solo"), "Delete Branch…");
    act(cx, &o, |w, cx| {
        assert!(w.try_find("dialog-check-remote").is_none());
        w.press("escape", cx);
    });

    pick(cx, &o, label("branch", "topic"), "Delete Branch…");
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-check").checked(), Some(false), "Force");
        assert_eq!(w.find("dialog-check-remote").checked(), Some(false));
        w.click("dialog-check-remote", cx);
    });
    act(cx, &o, |w, cx| w.press("enter", cx));
    wait_until(cx, &o, "the delete", |_, _| {
        !branches(&t).contains(&"topic".to_string())
    });
    assert!(!on_remote(&t, &bare, "topic"), "deleted on the remote too");

    // Not remembered: unticked again, and unticked keeps the remote one.
    wait_for_label(cx, &o, "branch", "other");
    pick(cx, &o, label("branch", "other"), "Delete Branch…");
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-check-remote").checked(), Some(false));
        w.press("enter", cx);
    });
    wait_until(cx, &o, "the delete", |_, _| {
        !branches(&t).contains(&"other".to_string())
    });
    assert!(on_remote(&t, &bare, "other"));
}

#[gpui_kit::test]
fn fetch_into_local_branch_fast_forwards_and_only_force_fetch_overwrites(cx: &mut TestAppContext) {
    let (mut t, dir, bare) = tracked();
    let theirs = colleague_pushes(&t, dir.path(), &bare, "topic", 1);
    let o = open_tracked(cx, &t);

    pick(
        cx,
        &o,
        label("remote", "origin/topic"),
        "Fetch into local branch…",
    );
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-check").checked(), Some(false), "Force");
        w.press("enter", cx);
    });
    wait_until(cx, &o, "the fetch", |_, _| t.rev_parse("topic") == theirs);
    assert_eq!(head(&t), "main");

    // Diverged: refused without Force Fetch.
    t.checkout("topic");
    let mine = t.commit("mine");
    t.checkout("main");
    let again = colleague_pushes(&t, dir.path(), &bare, "topic", 1);
    refresh(cx, &o);
    pick(
        cx,
        &o,
        label("remote", "origin/topic"),
        "Fetch into local branch…",
    );
    act(cx, &o, |w, cx| w.press("enter", cx));
    wait_until(cx, &o, "the error", |w, _| {
        w.try_find("action-error").is_some()
    });
    assert_eq!(t.rev_parse("topic"), mine);

    // Unticked again, as it is destructive (story 47).
    pick(
        cx,
        &o,
        label("remote", "origin/topic"),
        "Fetch into local branch…",
    );
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-check").checked(), Some(false));
        w.click("dialog-check", cx);
    });
    act(cx, &o, |w, cx| w.press("enter", cx));
    wait_until(cx, &o, "the forced fetch", |_, _| {
        t.rev_parse("topic") == again
    });
}

#[gpui_kit::test]
fn pull_into_current_branch_remembers_no_fast_forward(cx: &mut TestAppContext) {
    let (t, dir, bare) = tracked();
    let theirs = colleague_pushes(&t, dir.path(), &bare, "main", 1);
    let o = open_tracked(cx, &t);

    pick(
        cx,
        &o,
        label("remote", "origin/main"),
        "Pull into current branch…",
    );
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-check").checked(), Some(false), "No ff");
        w.press("enter", cx);
    });
    wait_until(cx, &o, "the pull", |_, _| t.rev_parse("main") == theirs);

    let more = colleague_pushes(&t, dir.path(), &bare, "main", 1);
    refresh(cx, &o);
    pick(
        cx,
        &o,
        label("remote", "origin/main"),
        "Pull into current branch…",
    );
    act(cx, &o, |w, cx| w.click("dialog-check", cx));
    act(cx, &o, |w, cx| w.press("enter", cx));
    wait_until(cx, &o, "the merge commit", |_, _| {
        t.git(&["rev-parse", "main^2"]).trim() == more
    });
    assert_eq!(t.rev_parse("main^1"), theirs, "not a fast-forward");
    assert!(o.store.load().dialogs.pull_no_ff, "remembered");

    pick(
        cx,
        &o,
        label("remote", "origin/main"),
        "Pull into current branch…",
    );
    act(cx, &o, |w, _| {
        assert_eq!(w.find("dialog-check").checked(), Some(true));
    });
}

#[gpui_kit::test]
fn checkout_of_a_remote_branch_named_as_a_local_one_offers_checkout_and_pull(
    cx: &mut TestAppContext,
) {
    let (mut t, dir, bare) = tracked();
    let theirs = colleague_pushes(&t, dir.path(), &bare, "topic", 1);
    t.git(&["fetch", "-q", "origin"]);
    let o = open_tracked(cx, &t);

    act(cx, &o, |w, cx| {
        w.double_click(label("remote", "origin/topic"), cx)
    });
    wait_until(cx, &o, "the dialog", |w, _| w.try_find("dialog").is_some());
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-choice:0").checked(), Some(true));
        assert!(w.try_find("dialog-input").is_none(), "no name to type");
        // Another name, which must be free.
        w.click("dialog-choice:1", cx);
    });
    act(cx, &o, |w, cx| w.click("dialog-input", cx));
    act(cx, &o, |w, cx| w.input("main", cx));
    wait_until(cx, &o, "the warning", |w, _| {
        w.try_find("dialog-taken").is_some()
    });
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-ok").disabled(), Some(true));
        w.click("dialog-choice:0", cx);
    });
    act(cx, &o, |w, cx| w.press("enter", cx));
    wait_until(cx, &o, "the checkout and pull", |_, _| {
        head(&t) == "topic" && t.rev_parse("topic") == theirs
    });
    act(cx, &o, |w, _| assert!(w.try_find("action-error").is_none()));

    // Diverged: the checkout is done, nothing merges, and it says so.
    t.checkout("main");
    t.checkout("topic");
    let mine = t.commit("mine");
    t.checkout("main");
    colleague_pushes(&t, dir.path(), &bare, "topic", 1);
    t.git(&["fetch", "-q", "origin"]);
    refresh(cx, &o);
    wait_for_label(cx, &o, "remote", "origin/topic");
    settle(cx, &o);
    act(cx, &o, |w, cx| {
        w.double_click(label("remote", "origin/topic"), cx)
    });
    wait_until(cx, &o, "the dialog", |w, _| w.try_find("dialog").is_some());
    act(cx, &o, |w, cx| w.press("enter", cx));
    wait_until(cx, &o, "the warning", |w, _| {
        w.try_find("action-note").is_some()
    });
    assert_eq!(head(&t), "topic");
    assert_eq!(t.rev_parse("topic"), mine);
}

#[gpui_kit::test]
fn during_a_merge_pull_into_waits_and_deleting_on_the_remote_does_not(cx: &mut TestAppContext) {
    let (mut t, _dir, _bare) = tracked();
    t.write("f.txt", "main\n");
    t.commit_all("main f");
    t.checkout("topic");
    t.write("f.txt", "topic\n");
    t.commit_all("topic f");
    t.checkout("main");
    let mut cmd = t.git_exe().command(Some(t.path()));
    cmd.args(["merge", "topic"]);
    assert!(t.git_exe().run(cmd).is_err(), "the merge stops");

    let o = open_tracked(cx, &t);
    wait_until(cx, &o, "the operation bar", |w, _| {
        w.try_find("operation-bar").is_some()
    });
    settle(cx, &o);
    act(cx, &o, |w, cx| {
        w.right_click(label("remote", "origin/topic"), cx)
    });
    wait_for_menu(cx, &o);
    act(cx, &o, |w, cx| {
        let menu = w.within("popup-menu");
        let off = |l: &str| menu.find_by_label(l).disabled() == Some(true);
        assert!(off("Pull into current branch…"));
        assert!(off("Checkout Branch…"));
        assert!(!off("Delete Remote Branch…"));
        assert!(!off("Fetch into local branch…"));
        w.within("popup-menu").press("escape", cx);
    });
}
