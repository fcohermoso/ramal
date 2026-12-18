//! Network actions in the window (PRD 01, stories 1-9): the strip with its
//! progress and Cancel, the warning of a cancelled push, background tabs
//! and what closing a tab or the app asks while a push runs.

mod support;
use support::*;

/// A bare `origin` with `t`'s branches, whose `pre-receive` hook runs
/// `body`. Returns the folder and the path of the bare repo.
fn origin_with_hook(t: &TestRepo, body: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let bare = dir.path().join("origin.git");
    t.git(&["init", "-q", "--bare", bare.to_str().unwrap()]);
    t.git(&["remote", "add", "origin", bare.to_str().unwrap()]);
    t.git(&["push", "-q", "origin", "--all"]);
    t.git(&["fetch", "-q", "origin"]);
    let hook = bare.join("hooks/pre-receive");
    std::fs::write(&hook, format!("#!/bin/sh\ncat > /dev/null\n{body}\n")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    (dir, bare)
}

/// A server that never ends and writes a heartbeat to `beat`.
fn endless(beat: &Path) -> String {
    let beat = beat.to_string_lossy().replace('\\', "/");
    format!("while true; do echo x >> '{beat}'; sleep 0.1; done")
}

fn beat_len(beat: &Path) -> u64 {
    std::fs::metadata(beat).map_or(0, |m| m.len())
}

/// No process of the action is left: the heartbeat stops.
fn assert_stopped(beat: &Path) {
    let before = beat_len(beat);
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(beat_len(beat), before, "the server hook is still running");
}

/// Waits for `done`, also while an action runs.
fn poll(
    cx: &mut TestAppContext,
    o: &Open,
    what: &str,
    mut done: impl FnMut(&mut Window, &mut App) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        // Timers of the view run on the test clock.
        cx.executor().advance_clock(Duration::from_millis(50));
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

/// Opens the push dialog of `v1` and confirms it.
fn push_v1(cx: &mut TestAppContext, o: &Open) {
    wait_for_label(cx, o, "tag", "v1");
    pick(cx, o, label("tag", "v1"), "Push Tag…");
    act(cx, o, |w, cx| w.press("enter", cx));
}

/// Waits until the server hook runs.
fn wait_for_server(cx: &mut TestAppContext, o: &Open, beat: &Path) {
    poll(cx, o, "the server hook", |_, _| beat_len(beat) >= 4);
}

#[gpui_kit::test]
fn a_push_shows_its_progress_and_cancel_warns_that_it_may_have_arrived(cx: &mut TestAppContext) {
    let t = repo();
    let beat = t.path().join("beat.txt");
    let (_dir, bare) = origin_with_hook(&t, &endless(&beat));
    t.tag("v1");
    let o = open(cx, t.path());
    push_v1(cx, &o);
    wait_for_server(cx, &o, &beat);
    act(cx, &o, |w, _| {
        assert!(w.try_find("action-running").is_some(), "the strip");
        assert!(w.try_find("action-phase").is_some(), "the phase");
        assert_ne!(w.find("action-cancel").disabled(), Some(true));
    });
    act(cx, &o, |w, cx| w.click("action-cancel", cx));
    wait_until(cx, &o, "the warning", |w, _| {
        w.try_find("action-running").is_none() && w.try_find("push-cancelled").is_some()
    });
    assert_stopped(&beat);
    // Not an error: no red strip.
    act(cx, &o, |w, _| assert!(w.try_find("action-error").is_none()));
    let tags = t.git(&["ls-remote", "--tags", bare.to_str().unwrap()]);
    assert!(tags.is_empty(), "{tags}");

    // It stays until closed, also after another action.
    act(cx, &o, |w, cx| w.double_click(label("branch", "topic"), cx));
    wait_until(cx, &o, "the checkout", |_, _| head(&t) == "topic");
    act(cx, &o, |w, cx| w.click("push-cancelled-close", cx));
    act(cx, &o, |w, _| {
        assert!(w.try_find("push-cancelled").is_none())
    });
}

#[gpui_kit::test]
fn before_any_progress_the_strip_says_it_is_connecting(cx: &mut TestAppContext) {
    let t = repo();
    let (_dir, _bare) = origin_with_hook(&t, "true");
    t.tag("v1");
    // A remote that never answers: a hook of the local side that waits.
    let beat = t.path().join("beat.txt");
    let hook = t.path().join(".git/hooks/pre-push");
    std::fs::write(&hook, format!("#!/bin/sh\n{}\n", endless(&beat))).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let o = open(cx, t.path());
    let v = view(&o, cx);
    push_v1(cx, &o);
    wait_for_server(cx, &o, &beat);
    act(cx, &o, |w, _| {
        // "Connecting to origin…", without a percent.
        assert!(w.try_find("action-phase").is_some());
        assert!(w.try_find("action-percent").is_none());
        assert!(w.try_find("action-credentials-hint").is_none());
        assert_ne!(w.find("action-cancel").disabled(), Some(true));
    });
    // After 5 s, the hint of a credentials window that may be waiting.
    poll(cx, &o, "the hint", |w, _| {
        w.try_find("action-credentials-hint").is_some()
    });
    v.update(cx, |v, cx| v.cancel_action(cx));
    wait_until(cx, &o, "the end", |w, _| {
        w.try_find("action-running").is_none()
    });
    assert_stopped(&beat);
}

#[gpui_kit::test]
fn closing_a_tab_with_a_push_running_asks_first(cx: &mut TestAppContext) {
    let t = repo();
    let beat = t.path().join("beat.txt");
    let (_dir, _bare) = origin_with_hook(&t, &endless(&beat));
    t.tag("v1");
    let o = open(cx, t.path());
    push_v1(cx, &o);
    wait_for_server(cx, &o, &beat);

    act(cx, &o, |w, cx| w.click("tab-close:0", cx));
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert_eq!(o.ws.read_with(cx, |w, _| w.tabs().len()), 1);
    assert!(view(&o, cx).read_with(cx, |v, _| v.is_busy()));

    act(cx, &o, |w, cx| w.click("tab-close:0", cx));
    cx.simulate_prompt_answer("Cancel it and close");
    cx.run_until_parked();
    assert!(o.ws.read_with(cx, |w, _| w.tabs().is_empty()));
    std::thread::sleep(Duration::from_millis(300));
    assert_stopped(&beat);
}

#[gpui_kit::test]
fn quitting_with_a_push_running_asks_first(cx: &mut TestAppContext) {
    let t = repo();
    let beat = t.path().join("beat.txt");
    let (_dir, _bare) = origin_with_hook(&t, &endless(&beat));
    t.tag("v1");
    let o = open(cx, t.path());
    push_v1(cx, &o);
    wait_for_server(cx, &o, &beat);

    act(cx, &o, |w, cx| {
        w.dispatch_action(Box::new(ramal_ui::Quit), cx)
    });
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert!(
        view(&o, cx).read_with(cx, |v, _| v.is_busy()),
        "still running"
    );

    view(&o, cx).update(cx, |v, cx| v.cancel_action(cx));
    wait_until(cx, &o, "the end", |w, _| {
        w.try_find("action-running").is_none()
    });
    assert_stopped(&beat);
}

#[gpui_kit::test]
fn a_background_tab_shows_its_action_and_whether_it_failed(cx: &mut TestAppContext) {
    let t = repo();
    let (_dir, _bare) = origin_with_hook(&t, "sleep 2\nexit 1");
    t.tag("v1");
    let other = repo();
    let o = open(cx, t.path());
    push_v1(cx, &o);
    let paths = vec![other.path().to_path_buf()];
    let ws = o.ws.clone();
    cx.update_window(o.window.into(), |_, window, cx| {
        ws.update(cx, |w, cx| w.open_paths(paths, window, cx));
    })
    .unwrap();
    poll(cx, &o, "the spinner", |w, _| {
        w.try_find("tab-running:0").is_some()
    });
    poll(cx, &o, "the red dot", |w, _| {
        w.try_find("tab-running:0").is_none() && w.try_find("tab-error:0").is_some()
    });
    // The tab on screen shows neither.
    act(cx, &o, |w, _| {
        assert!(w.try_find("tab-running:1").is_none());
        assert!(w.try_find("tab-error:1").is_none());
    });
    act(cx, &o, |w, cx| w.click("tab:0", cx));
    act(cx, &o, |w, _| {
        assert!(w.try_find("tab-error:0").is_none());
        assert!(w.try_find("action-error").is_some());
    });
}
