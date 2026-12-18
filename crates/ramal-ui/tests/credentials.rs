//! Credentials and network errors in the window (PRD 01, stories 25-30):
//! the dialogs of git's questions in the tab that started the action, the
//! mark of a background tab, Cancel ending as "Cancelled", and the red
//! strip with a message, a button and the details folded. The questions
//! come as Ramal's askpass delivers them; the remotes are local.

mod support;
use support::*;

use ramal_core::askpass::Question;
use std::sync::mpsc::Receiver;

/// Makes `origin` hang until cancelled; the repo returned is `origin`.
fn slow_origin(t: &TestRepo) -> TestRepo {
    let mut up = TestRepo::new();
    up.commit("up");
    t.git(&["remote", "add", "origin", up.path().to_str().unwrap()]);
    t.git(&[
        "config",
        "remote.origin.uploadpack",
        "while true; do sleep 0.1; done; git-upload-pack",
    ]);
    up
}

/// Waits for `done`, whether an action runs or not.
fn wait_for(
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

/// Acts without waiting for the action to end.
fn now(cx: &mut TestAppContext, o: &Open, f: impl FnOnce(&mut Window, &mut App)) {
    cx.run_until_parked();
    cx.update_window(o.window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
        f(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// Git asks the tab `i` through the askpass.
fn ask(cx: &mut TestAppContext, o: &Open, i: usize, prompt: &str) -> Receiver<Option<String>> {
    let (q, rx) = Question::new(prompt);
    let v = o.ws.read_with(cx, |w, _| w.tab_view(i).unwrap());
    cx.update_window(o.window.into(), |_, window, cx| {
        v.update(cx, |v, cx| v.ask(q, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    rx
}

/// Starts a fetch of the slow `origin` in the tab on screen.
fn start_fetch(cx: &mut TestAppContext, o: &Open) {
    act(cx, o, |w, cx| w.click("fetch-all", cx));
    wait_for(cx, o, "the fetch", |w, _| {
        w.try_find("action-running").is_some()
    });
}

#[gpui_kit::test]
fn questions_are_asked_in_the_tab_and_their_answers_go_back(cx: &mut TestAppContext) {
    let t = repo();
    let _up = slow_origin(&t);
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "main");
    start_fetch(cx, &o);

    // A password, hidden.
    let rx = ask(cx, &o, 0, "Password for 'https://me@example.com': ");
    wait_for(cx, &o, "the dialog", |w, _| {
        w.try_find("credentials-dialog").is_some()
    });
    now(cx, &o, |w, cx| {
        w.within("credentials-dialog").input("s3cret", cx);
        w.within("credentials-dialog").press("enter", cx);
    });
    assert_eq!(rx.try_recv().unwrap(), Some("s3cret".into()));
    now(cx, &o, |w, _| {
        assert!(w.try_find("credentials-dialog").is_none())
    });
    assert!(
        view(&o, cx).read_with(cx, |v, _| v.is_busy()),
        "the fetch goes on"
    );

    // An unknown host, with its fingerprint: Accept answers yes.
    let rx = ask(
        cx,
        &o,
        0,
        "The authenticity of host 'example.com (10.0.0.1)' can't be established.\n\
         ED25519 key fingerprint is SHA256:abc.\n\
         Are you sure you want to continue connecting (yes/no/[fingerprint])? ",
    );
    now(cx, &o, |w, cx| {
        assert!(w.try_find("credentials-fingerprint").is_some());
        assert!(w.try_find("credentials-input").is_none());
        w.click("credentials-ok", cx);
    });
    assert_eq!(rx.try_recv().unwrap(), Some("yes".into()));

    // Cancel ends the action as "Cancelled", without a red strip.
    let rx = ask(cx, &o, 0, "Enter passphrase for key '/k': ");
    now(cx, &o, |w, cx| w.click("credentials-cancel", cx));
    assert_eq!(rx.try_recv().unwrap(), None);
    wait_until(cx, &o, "the end of the fetch", |w, _| {
        w.try_find("credentials-cancelled").is_some()
    });
    act(cx, &o, |w, _| {
        assert!(w.try_find("action-error").is_none());
        assert!(w.try_find("credentials-dialog").is_none());
    });
    assert!(view(&o, cx).read_with(cx, |v, _| v.cancelled_notice()));
}

#[gpui_kit::test]
fn a_question_in_a_background_tab_marks_it_without_switching(cx: &mut TestAppContext) {
    let t = repo();
    let _up = slow_origin(&t);
    let other = repo();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "main");
    start_fetch(cx, &o);
    let paths = vec![other.path().to_path_buf()];
    let ws = o.ws.clone();
    cx.update_window(o.window.into(), |_, window, cx| {
        ws.update(cx, |w, cx| w.open_paths(paths, window, cx));
    })
    .unwrap();
    wait_for(cx, &o, "the second tab", |_, cx| {
        o.ws.read(cx).tab_view(1).is_some()
    });

    let rx = ask(cx, &o, 0, "Username for 'https://example.com': ");
    wait_for(cx, &o, "the mark", |w, _| {
        w.try_find("tab-attention:0").is_some()
    });
    let first = view(&o, cx);
    assert!(first.read_with(cx, |v, _| v.needs_attention()));
    // Still on the second tab, whose screen has no dialog.
    now(cx, &o, |w, _| {
        assert!(w.try_find("credentials-dialog").is_none())
    });

    // Back on the first tab, the dialog waits there.
    now(cx, &o, |w, cx| w.click("tab:0", cx));
    wait_for(cx, &o, "the dialog", |w, _| {
        w.try_find("credentials-dialog").is_some()
    });
    now(cx, &o, |w, cx| {
        w.within("credentials-dialog").input("alice", cx);
        w.click("credentials-ok", cx);
    });
    assert_eq!(rx.try_recv().unwrap(), Some("alice".into()));
    assert!(!first.read_with(cx, |v, _| v.needs_attention()));
    first.update(cx, |v, cx| v.cancel_action(cx));
}

#[gpui_kit::test]
fn a_rejected_push_says_why_and_offers_pull(cx: &mut TestAppContext) {
    let mut t = repo();
    let dir = tempfile::tempdir().unwrap();
    let bare = dir.path().join("origin.git");
    t.git(&["init", "-q", "--bare", bare.to_str().unwrap()]);
    t.git(&["remote", "add", "origin", bare.to_str().unwrap()]);
    t.git(&["push", "-q", "-u", "origin", "main"]);
    // Another clone pushes first.
    let other = dir.path().join("other");
    let other_s = other.to_str().unwrap();
    t.git(&["clone", "-q", "-b", "main", bare.to_str().unwrap(), other_s]);
    t.git(&["-C", other_s, "config", "user.name", "Colleague"]);
    t.git(&["-C", other_s, "config", "user.email", "c@ramal.invalid"]);
    t.git(&[
        "-C",
        other_s,
        "commit",
        "-q",
        "--allow-empty",
        "-m",
        "theirs",
    ]);
    t.git(&["-C", other_s, "push", "-q", "origin", "main"]);
    t.commit("mine");

    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "main");
    wait_until(cx, &o, "Push", |w, _| {
        w.try_find("push")
            .is_some_and(|b| b.disabled() != Some(true))
    });
    act(cx, &o, |w, cx| w.click("push", cx));
    wait_until(cx, &o, "the error", |w, _| {
        w.try_find("action-error").is_some()
    });
    let failure = view(&o, cx).read_with(cx, |v, _| v.network_failure().cloned());
    assert_eq!(failure, Some(ramal_git::NetworkFailure::NonFastForward));
    act(cx, &o, |w, cx| {
        assert!(w.try_find("action-error-message").is_some());
        assert_eq!(w.find("action-error-remedy").label(), Some("Pull"));
        // Git's output, folded.
        assert!(w.try_find("action-error-output").is_none());
        w.click("action-error-details", cx);
    });
    act(cx, &o, |w, cx| {
        assert!(w.try_find("action-error-output").is_some());
        w.click("action-error-remedy", cx);
    });
    wait_until(cx, &o, "the pull", |w, _| {
        w.try_find("action-error").is_none()
    });
    let theirs = t.git(&["-C", other_s, "rev-parse", "main"]);
    assert!(
        t.git(&["merge-base", "--is-ancestor", theirs.trim(), "main"])
            .is_empty()
    );
}

#[gpui_kit::test]
fn an_unknown_failure_shows_git_as_before(cx: &mut TestAppContext) {
    let t = repo();
    t.git(&["remote", "add", "origin", "/nowhere/ramal-no-such-repo"]);
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "main");
    act(cx, &o, |w, cx| w.click("fetch-all", cx));
    wait_until(cx, &o, "the error", |w, _| {
        w.try_find("action-error").is_some()
    });
    assert!(view(&o, cx).read_with(cx, |v, _| v.network_failure().is_none()));
    act(cx, &o, |w, _| {
        assert!(w.try_find("action-error-output").is_some());
        assert!(w.try_find("action-error-remedy").is_none());
    });
}

#[gpui_kit::test]
fn the_periodic_fetch_that_needs_credentials_waits_for_a_manual_fetch(cx: &mut TestAppContext) {
    let t = repo();
    let mut up = TestRepo::new();
    up.commit("up");
    t.git(&["remote", "add", "origin", up.path().to_str().unwrap()]);
    // As git ends when its askpass cancels.
    t.git(&[
        "config",
        "remote.origin.uploadpack",
        "echo \"fatal: could not read Username for 'https://h': terminal prompts disabled\" >&2; exit 128",
    ]);
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "main");
    view(&o, cx).update(cx, |v, _| v.set_window_focused(true));
    cx.executor()
        .advance_clock(Duration::from_secs(5 * 60 + 15));
    cx.run_until_parked();
    wait_for(cx, &o, "the periodic fetch to fail", |w, _| {
        w.try_find("periodic-fetch-failed").is_some()
    });
    let v = view(&o, cx);
    assert!(v.read_with(cx, |v, _| v.periodic_fetch_needs_credentials()));
    // Neither a question nor a red strip.
    now(cx, &o, |w, _| {
        assert!(w.try_find("credentials-dialog").is_none());
        assert!(w.try_find("action-error").is_none());
    });
}
