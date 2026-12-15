//! Menus and dialogs of branches and tags (PRD stories 26, 37-40, 42-44):
//! right click on a label, double click to check out, dialogs that keep
//! their last choice, the indicator while git works and its errors.

use std::path::Path;
use std::time::{Duration, Instant};

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    App, AppContext, Entity, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, SharedString, TestAppContext, Window, WindowHandle, base::Root, px, size,
};
use ramal_core::state::StateFile;
use ramal_test_support::TestRepo;
use ramal_ui::{RepoView, Workspace, WorkspaceConfig};

struct Open {
    window: WindowHandle<Root>,
    ws: Entity<Workspace>,
    store: StateFile,
    _state: tempfile::TempDir,
}

fn open(cx: &mut TestAppContext, repo: &Path) -> Open {
    let dir = tempfile::tempdir().unwrap();
    let store = StateFile::at(dir.path().join("state.json"));
    open_with(cx, repo, store, dir)
}

fn open_with(
    cx: &mut TestAppContext,
    repo: &Path,
    store: StateFile,
    dir: tempfile::TempDir,
) -> Open {
    cx.executor().allow_parking();
    cx.update(|cx| {
        gpui_kit::init(cx);
        ramal_ui::init(cx);
    });
    let mut ws = None;
    let s = store.clone();
    let window = cx.open_window(size(px(1200.), px(800.)), |window, cx| {
        let w = cx.new(|cx| Workspace::new(s, WorkspaceConfig::default(), window, cx));
        ws = Some(w.clone());
        Root::new(w, window, cx)
    });
    let o = Open {
        window,
        ws: ws.unwrap(),
        store,
        _state: dir,
    };
    let paths = vec![repo.to_path_buf()];
    let w = o.ws.clone();
    cx.update_window(o.window.into(), |_, window, cx| {
        w.update(cx, |w, cx| w.open_paths(paths, window, cx));
    })
    .unwrap();
    o
}

fn view(o: &Open, cx: &mut TestAppContext) -> Entity<RepoView> {
    o.ws.read_with(cx, |w, _| w.tab_view(0).unwrap())
}

fn wait_until(
    cx: &mut TestAppContext,
    o: &Open,
    what: &str,
    mut done: impl FnMut(&mut Window, &mut App) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        cx.run_until_parked();
        let ok = cx
            .update_window(o.window.into(), |_, window, cx| {
                window.render_frame(cx);
                done(window, cx)
            })
            .unwrap();
        if ok {
            return;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Acts on a settled window: after a change of layout (an indicator, a
/// refresh) elements need one more frame to know where they are, which
/// they always get in the app.
fn act(cx: &mut TestAppContext, o: &Open, f: impl FnOnce(&mut Window, &mut App)) {
    cx.update_window(o.window.into(), |_, w, cx| w.render_frame(cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(o.window.into(), |_, w, cx| {
        w.render_frame(cx);
        f(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn id(s: impl Into<String>) -> SharedString {
    SharedString::from(s.into())
}

fn label(kind: &str, name: &str) -> SharedString {
    id(format!("ref:{kind}:{name}"))
}

fn wait_for_label(cx: &mut TestAppContext, o: &Open, kind: &str, name: &str) {
    let l = label(kind, name);
    wait_until(cx, o, &format!("the label {l}"), move |w, _| {
        w.try_find(l.clone()).is_some()
    });
}

/// Left click at a point of the window.
fn click_point(window: &mut Window, position: gpui_kit::Point<gpui_kit::Pixels>, cx: &mut App) {
    window.dispatch_event(
        MouseMoveEvent {
            position,
            pressed_button: None,
            modifiers: Default::default(),
        }
        .to_platform_input(),
        cx,
    );
    window.render_frame(cx);
    window.dispatch_event(
        MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers: Default::default(),
            click_count: 1,
            first_mouse: false,
        }
        .to_platform_input(),
        cx,
    );
    window.dispatch_event(
        MouseUpEvent {
            button: MouseButton::Left,
            position,
            modifiers: Default::default(),
            click_count: 1,
        }
        .to_platform_input(),
        cx,
    );
    window.render_frame(cx);
}

/// After the layout changed (an indicator, a refresh) a menu needs one more
/// frame to know where its label is, as it always gets in the app.
fn settle(cx: &mut TestAppContext, o: &Open) {
    act(cx, o, |w, cx| w.render_frame(cx));
}

/// Menus open on the frame after the click.
fn wait_for_menu(cx: &mut TestAppContext, o: &Open) {
    wait_until(cx, o, "the menu", |w, _| {
        w.try_find("popup-menu").is_some()
            && w.within("popup-menu")
                .try_find_by_label("Copy Branch Name")
                .is_some()
            || w.try_find("popup-menu").is_some()
                && w.within("popup-menu")
                    .try_find_by_label("Copy Tag Name")
                    .is_some()
    });
}

/// The labels of the menu that a right click on `target` opens.
fn menu_labels(
    cx: &mut TestAppContext,
    o: &Open,
    target: SharedString,
    labels: &[&str],
) -> Vec<String> {
    settle(cx, o);
    act(cx, o, |w, cx| w.right_click(target, cx));
    wait_for_menu(cx, o);
    let mut found = Vec::new();
    act(cx, o, |w, cx| {
        for l in labels {
            if w.within("popup-menu").try_find_by_label(l).is_some() {
                found.push((*l).to_string());
            }
        }
        w.within("popup-menu").press("escape", cx);
    });
    found
}

/// Right clicks `target` and picks `item` from its menu.
fn pick(cx: &mut TestAppContext, o: &Open, target: SharedString, item: &str) {
    settle(cx, o);
    act(cx, o, |w, cx| w.right_click(target, cx));
    wait_for_menu(cx, o);
    act(cx, o, |w, cx| {
        let at = w.within("popup-menu").find_by_label(item).bounds().center();
        click_point(w, at, cx);
    });
}

fn head(t: &TestRepo) -> String {
    t.git(&["symbolic-ref", "--short", "HEAD"])
        .trim()
        .to_string()
}

fn branches(t: &TestRepo) -> Vec<String> {
    t.git(&["branch", "--format=%(refname:short)"])
        .lines()
        .map(str::to_string)
        .collect()
}

/// `main` and an unmerged `topic`.
fn repo() -> TestRepo {
    let mut t = TestRepo::new();
    t.commit("first");
    t.branch("topic");
    t.checkout("topic");
    t.commit("topic work");
    t.checkout("main");
    t.commit("main work");
    t
}

fn select_all() -> &'static str {
    if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    }
}

#[gpui_kit::test]
fn a_local_branch_has_its_menu(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    let all = [
        "Checkout Branch",
        "Rename Branch…",
        "Delete Branch…",
        "Merge into current branch…",
        "Copy Branch Name",
    ];
    assert_eq!(menu_labels(cx, &o, label("branch", "topic"), &all), all);
}

#[gpui_kit::test]
fn checkout_from_the_menu_and_with_a_double_click(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    pick(cx, &o, label("branch", "topic"), "Checkout Branch");
    wait_until(cx, &o, "the checkout", |_, _| head(&t) == "topic");

    wait_for_label(cx, &o, "branch", "main");
    act(cx, &o, |w, cx| w.double_click(label("branch", "main"), cx));
    wait_until(cx, &o, "the checkout", |_, _| head(&t) == "main");
    // One refresh shows it: HEAD's branch is in bold again.
    let v = view(&o, cx);
    wait_until(cx, &o, "the refresh", |_, cx| {
        v.read(cx).current_branch().as_deref() == Some("main")
    });
}

#[gpui_kit::test]
fn rename_validates_the_name_and_enter_and_escape_work(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");

    pick(cx, &o, label("branch", "topic"), "Rename Branch…");
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-input").value(), Some("topic"));
        w.press("escape", cx);
    });
    act(cx, &o, |w, _| assert!(w.try_find("dialog").is_none()));
    assert_eq!(branches(&t), ["main", "topic"]);

    pick(cx, &o, label("branch", "topic"), "Rename Branch…");
    act(cx, &o, |w, cx| {
        w.press(select_all(), cx);
        w.input("bad name", cx);
    });
    wait_until(cx, &o, "the warning", |w, _| {
        w.try_find("dialog-invalid").is_some()
    });
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-ok").disabled(), Some(true));
        w.press("enter", cx);
    });
    act(cx, &o, |w, _| {
        assert!(w.try_find("dialog").is_some(), "Enter does nothing")
    });

    act(cx, &o, |w, cx| {
        w.press(select_all(), cx);
        w.input("renamed", cx);
    });
    wait_until(cx, &o, "a valid name", |w, _| {
        w.try_find("dialog-invalid").is_none() && w.find("dialog-ok").disabled() != Some(true)
    });
    act(cx, &o, |w, cx| w.press("enter", cx));
    wait_until(cx, &o, "the rename", |_, _| {
        branches(&t) == ["main", "renamed"]
    });
    wait_for_label(cx, &o, "branch", "renamed");
}

#[gpui_kit::test]
fn a_failure_shows_the_command_and_force_delete_is_remembered(cx: &mut TestAppContext) {
    let t = repo();
    t.git(&["branch", "other", "topic"]);
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");

    pick(cx, &o, label("branch", "topic"), "Delete Branch…");
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-check").checked(), Some(false));
        w.press("enter", cx);
    });
    wait_until(cx, &o, "the error", |w, _| {
        w.try_find("action-error").is_some()
    });
    let e = view(&o, cx)
        .read_with(cx, |v, _| v.action_error().cloned())
        .unwrap();
    assert_eq!(e.command, "git branch -d topic");
    assert!(e.output.contains("not fully merged"), "{}", e.output);
    act(cx, &o, |w, cx| w.click("action-error-close", cx));
    act(cx, &o, |w, _| assert!(w.try_find("action-error").is_none()));

    pick(cx, &o, label("branch", "topic"), "Delete Branch…");
    act(cx, &o, |w, cx| w.click("dialog-check", cx));
    act(cx, &o, |w, cx| w.click("dialog-ok", cx));
    wait_until(cx, &o, "the delete", |_, _| {
        branches(&t) == ["main", "other"]
    });
    assert!(o.store.load().dialogs.force_delete);

    // Next time the box is already ticked.
    wait_for_label(cx, &o, "branch", "other");
    pick(cx, &o, label("branch", "other"), "Delete Branch…");
    act(cx, &o, |w, _| {
        assert_eq!(w.find("dialog-check").checked(), Some(true))
    });
}

#[gpui_kit::test]
fn merge_makes_a_merge_commit_by_default(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    pick(
        cx,
        &o,
        label("branch", "topic"),
        "Merge into current branch…",
    );
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-check").checked(), Some(true));
        w.press("enter", cx);
    });
    wait_until(cx, &o, "the merge", |_, _| {
        t.git(&["rev-list", "--parents", "-n1", "HEAD"])
            .split_whitespace()
            .count()
            == 3
    });
}

fn with_origin(t: &TestRepo) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let bare = dir.path().join("origin.git");
    t.git(&["init", "-q", "--bare", bare.to_str().unwrap()]);
    t.git(&["remote", "add", "origin", bare.to_str().unwrap()]);
    t.git(&["push", "-q", "origin", "--all"]);
    t.git(&["fetch", "-q", "origin"]);
    dir
}

#[gpui_kit::test]
fn a_remote_branch_is_checked_out_under_a_proposed_name(cx: &mut TestAppContext) {
    let t = repo();
    let _origin = with_origin(&t);
    // Only on the remote, at a commit that main reaches (remote branches
    // are not loaded on their own until slice 9).
    t.git(&["push", "-q", "origin", "main~1:refs/heads/feature"]);
    t.git(&["fetch", "-q", "origin"]);
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "remote", "origin/feature");
    let all = ["Checkout Branch…", "Copy Branch Name"];
    assert_eq!(
        menu_labels(cx, &o, label("remote", "origin/feature"), &all),
        all
    );

    act(cx, &o, |w, cx| {
        w.double_click(label("remote", "origin/feature"), cx)
    });
    wait_until(cx, &o, "the dialog", |w, _| {
        w.try_find("dialog-input").is_some()
    });
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-input").value(), Some("feature"));
        w.press("enter", cx);
    });
    wait_until(cx, &o, "the checkout", |_, _| head(&t) == "feature");
    assert_eq!(
        t.git(&["rev-parse", "--abbrev-ref", "feature@{upstream}"])
            .trim(),
        "origin/feature"
    );
}

#[gpui_kit::test]
fn tags_are_pushed_deleted_and_copied(cx: &mut TestAppContext) {
    let t = repo();
    let origin = with_origin(&t);
    t.tag("v1");
    t.git(&["tag", "v2", "HEAD~1"]);
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "tag", "v1");
    let all = ["Delete Tag…", "Push Tag…", "Copy Tag Name"];
    assert_eq!(menu_labels(cx, &o, label("tag", "v1"), &all), all);

    pick(cx, &o, label("tag", "v1"), "Push Tag…");
    act(cx, &o, |w, cx| w.press("enter", cx));
    let bare = origin.path().join("origin.git");
    wait_until(cx, &o, "the push", |_, _| {
        t.git(&["ls-remote", "--tags", bare.to_str().unwrap()])
            .contains("refs/tags/v1")
    });

    wait_for_label(cx, &o, "tag", "v2");
    pick(cx, &o, label("tag", "v2"), "Delete Tag…");
    act(cx, &o, |w, cx| w.press("enter", cx));
    wait_until(cx, &o, "the delete", |_, _| t.git(&["tag"]).trim() == "v1");

    pick(cx, &o, label("tag", "v1"), "Copy Tag Name");
    let copied = cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(copied.as_deref(), Some("v1"));
    pick(cx, &o, label("branch", "topic"), "Copy Branch Name");
    let copied = cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(copied.as_deref(), Some("topic"));
}

fn remote_tags(t: &TestRepo, bare: &Path) -> String {
    t.git(&["ls-remote", "--tags", bare.to_str().unwrap()])
}

#[gpui_kit::test]
fn a_tag_is_pushed_to_the_remotes_ticked(cx: &mut TestAppContext) {
    let t = repo();
    let origin = with_origin(&t);
    let backup = tempfile::tempdir().unwrap();
    let backup_bare = backup.path().join("backup.git");
    t.git(&["init", "-q", "--bare", backup_bare.to_str().unwrap()]);
    t.git(&["remote", "add", "backup", backup_bare.to_str().unwrap()]);
    t.tag("v1");
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "tag", "v1");

    pick(cx, &o, label("tag", "v1"), "Push Tag…");
    act(cx, &o, |w, _| {
        assert_eq!(w.find("dialog-remote:origin").checked(), Some(true));
        assert_eq!(w.find("dialog-remote:backup").checked(), Some(false));
    });
    // With none ticked there is nothing to push.
    act(cx, &o, |w, cx| w.click("dialog-remote:origin", cx));
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("dialog-ok").disabled(), Some(true));
        w.press("enter", cx);
    });
    act(cx, &o, |w, _| assert!(w.try_find("dialog").is_some()));

    act(cx, &o, |w, cx| w.click("dialog-remote:backup", cx));
    act(cx, &o, |w, cx| w.click("dialog-remote:origin", cx));
    act(cx, &o, |w, cx| w.press("enter", cx));
    let origin_bare = origin.path().join("origin.git");
    wait_until(cx, &o, "both pushes", |_, _| {
        remote_tags(&t, &origin_bare).contains("refs/tags/v1")
            && remote_tags(&t, &backup_bare).contains("refs/tags/v1")
    });
}

#[gpui_kit::test]
fn without_remotes_a_tag_cannot_be_pushed(cx: &mut TestAppContext) {
    let t = repo();
    t.tag("v1");
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "tag", "v1");
    settle(cx, &o);
    act(cx, &o, |w, cx| w.right_click(label("tag", "v1"), cx));
    wait_for_menu(cx, &o);
    act(cx, &o, |w, _| {
        let item = w.within("popup-menu").find_by_label("Push Tag…");
        assert_eq!(item.disabled(), Some(true));
    });
}

/// Makes every ref update take `secs` seconds.
fn slow_refs(t: &TestRepo, secs: u32) {
    let hook = t.path().join(".git/hooks/reference-transaction");
    std::fs::write(&hook, format!("#!/bin/sh\nsleep {secs}\n")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[gpui_kit::test]
fn while_an_action_runs_other_writes_wait(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    slow_refs(&t, 1);
    settle(cx, &o);
    // Without waiting for pending work, which would wait for the action.
    cx.update_window(o.window.into(), |_, w, cx| {
        w.double_click(label("branch", "topic"), cx);
        w.render_frame(cx);
        assert!(w.try_find("action-running").is_some(), "the indicator");
        // Another checkout meanwhile is refused.
        w.double_click(label("branch", "main"), cx);
    })
    .unwrap();
    assert!(view(&o, cx).read_with(cx, |v, _| v.is_busy()));

    wait_until(cx, &o, "the end of the action", |w, _| {
        w.try_find("action-running").is_none()
    });
    assert_eq!(head(&t), "topic");
}
