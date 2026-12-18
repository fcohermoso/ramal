//! Fetch in the window (PRD 01, stories 10-13): the button and its menu,
//! the options remembered by repo, and the periodic fetch, which only
//! shows an icon, yields to the user and stops after a failure until a
//! manual fetch succeeds. Remotes are `file://` URLs.

mod support;
use support::*;

/// More than the 5 minutes between periodic fetches.
const TURN: Duration = Duration::from_secs(5 * 60 + 15);

fn file_url(p: &Path) -> String {
    let p = p.to_string_lossy().replace('\\', "/");
    if p.starts_with('/') {
        format!("file://{p}")
    } else {
        format!("file:///{p}")
    }
}

/// A repo with `main` and `topic`, and a repo it calls `name`, not yet
/// fetched.
fn add_remote(t: &TestRepo, name: &str) -> TestRepo {
    let mut up = TestRepo::new();
    up.commit(&format!("{name} work"));
    t.git(&["remote", "add", name, &file_url(up.path())]);
    up
}

/// Makes `origin` hang until cancelled, writing a heartbeat meanwhile.
fn slow_origin(t: &TestRepo) {
    let beat = sh(&beat_file(t));
    t.git(&[
        "config",
        "remote.origin.uploadpack",
        &format!("while true; do echo x >> '{beat}'; sleep 0.1; done; git-upload-pack"),
    ]);
}

fn beat_file(t: &TestRepo) -> std::path::PathBuf {
    t.path().join(".git/beat.txt")
}

fn sh(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn beat_len(t: &TestRepo) -> u64 {
    std::fs::metadata(beat_file(t)).map_or(0, |m| m.len())
}

fn has_ref(t: &TestRepo, name: &str) -> bool {
    !t.git(&["for-each-ref", name]).trim().is_empty()
}

/// Moves the clock of the views on and lets them act.
fn advance(cx: &mut TestAppContext, by: Duration) {
    cx.executor().advance_clock(by);
    cx.run_until_parked();
}

/// Moves the clock on `secs` seconds, ten at a time, letting each periodic
/// fetch end before the clock goes on, as it does in real time.
fn step(cx: &mut TestAppContext, o: &Open, secs: u64) {
    for _ in 0..secs.div_ceil(10) {
        advance(cx, Duration::from_secs(10));
        settled(cx, o, "the periodic fetch", |_, _| true);
    }
}

fn focus(o: &Open, cx: &mut TestAppContext, focused: bool) {
    view(o, cx).update(cx, |v, _| v.set_window_focused(focused));
}

/// Waits for `done` with no action and no periodic fetch running.
fn settled(
    cx: &mut TestAppContext,
    o: &Open,
    what: &str,
    mut done: impl FnMut(&mut Window, &mut App) -> bool,
) {
    let v = view(o, cx);
    wait_until(cx, o, what, move |w, cx| {
        !v.read(cx).is_fetching_periodically() && done(w, cx)
    });
}

/// Opens the menu next to Fetch and clicks `item`.
fn fetch_menu(cx: &mut TestAppContext, o: &Open, item: &str) {
    settle(cx, o);
    act(cx, o, |w, cx| w.within("fetch").click("popup", cx));
    let label = item.to_string();
    wait_until(cx, o, "the fetch menu", move |w, _| {
        w.try_find("popup-menu").is_some()
            && w.within("popup-menu").try_find_by_label(&label).is_some()
    });
    act(cx, o, |w, cx| {
        let at = w.within("popup-menu").find_by_label(item).bounds().center();
        click_point(w, at, cx);
    });
}

#[gpui_kit::test]
fn fetch_brings_every_remote_without_a_dialog(cx: &mut TestAppContext) {
    let t = repo();
    let _origin = add_remote(&t, "origin");
    let _backup = add_remote(&t, "backup");
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "main");
    act(cx, &o, |w, cx| w.click("fetch-all", cx));
    wait_for_label(cx, &o, "remote", "origin/main");
    wait_for_label(cx, &o, "remote", "backup/main");
    act(cx, &o, |w, _| {
        assert!(w.try_find("dialog").is_none());
        assert!(w.try_find("action-error").is_none());
    });
}

#[gpui_kit::test]
fn the_menu_fetches_one_remote_and_remembers_prune_by_repo(cx: &mut TestAppContext) {
    let t = repo();
    let _origin = add_remote(&t, "origin");
    let backup = add_remote(&t, "backup");
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "main");
    let v = view(&o, cx);
    // Prune and Prune tags start unticked; the periodic fetch on.
    let c = v.read_with(cx, |v, _| v.fetch_choices());
    assert!(!c.prune && !c.prune_tags && c.periodic);

    fetch_menu(cx, &o, "Fetch from backup");
    wait_for_label(cx, &o, "remote", "backup/main");
    assert!(!has_ref(&t, "refs/remotes/origin"));

    fetch_menu(cx, &o, "Prune");
    fetch_menu(cx, &o, "Prune tags");
    let c = v.read_with(cx, |v, _| v.fetch_choices());
    assert!(c.prune && c.prune_tags);
    let saved = o.store.load();
    let saved = saved.repo(t.path()).expect("the repo state");
    assert!(saved.fetch.prune && saved.fetch.prune_tags);

    // With Prune, a branch gone from the remote goes away here too.
    backup.branch("gone");
    act(cx, &o, |w, cx| w.click("fetch-all", cx));
    wait_for_label(cx, &o, "remote", "backup/gone");
    backup.git(&["branch", "-D", "gone"]);
    act(cx, &o, |w, cx| w.click("fetch-all", cx));
    wait_until(cx, &o, "the prune", |w, _| {
        w.try_find(label("remote", "backup/gone")).is_none()
    });
}

#[gpui_kit::test]
fn the_periodic_fetch_runs_every_five_minutes_with_the_window_focused(cx: &mut TestAppContext) {
    let t = repo();
    let mut origin = add_remote(&t, "origin");
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "main");

    // Not with the window in the background.
    step(cx, &o, 400);
    assert!(!has_ref(&t, "refs/remotes/origin"));

    // Focused, it is overdue: it runs within the next check.
    focus(&o, cx, true);
    step(cx, &o, 10);
    wait_for_label(cx, &o, "remote", "origin/main");
    act(cx, &o, |w, _| {
        assert!(w.try_find("action-running").is_none(), "never the strip");
        assert!(w.try_find("periodic-fetch-failed").is_none());
    });

    // Every five minutes, not before.
    let first = origin.commit("more");
    step(cx, &o, 270);
    assert_ne!(t.rev_parse("origin/main"), first);
    step(cx, &o, 60);
    assert_eq!(t.rev_parse("origin/main"), first);

    // Off for this repo, it does not run, and the repo remembers it.
    fetch_menu(cx, &o, "Periodic fetch (every 5 minutes)");
    assert!(!view(&o, cx).read_with(cx, |v, _| v.fetch_choices().periodic));
    let saved = o.store.load();
    assert!(!saved.repo(t.path()).unwrap().fetch.periodic);
    let second = origin.commit("even more");
    advance(cx, TURN);
    advance(cx, TURN);
    settled(cx, &o, "nothing", |_, _| true);
    assert_ne!(t.rev_parse("origin/main"), second);
}

#[gpui_kit::test]
fn the_periodic_fetch_shows_an_icon_and_yields_to_the_user(cx: &mut TestAppContext) {
    let t = repo();
    let _origin = add_remote(&t, "origin");
    slow_origin(&t);
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "main");
    focus(&o, cx, true);
    advance(cx, TURN);
    wait_until(cx, &o, "the periodic fetch", |w, _| {
        w.try_find("periodic-fetch-running").is_some() && beat_len(&t) >= 4
    });
    act(cx, &o, |w, _| {
        assert!(w.try_find("action-running").is_none(), "never the strip");
    });

    // A checkout cancels it and runs at once.
    act(cx, &o, |w, cx| w.double_click(label("branch", "topic"), cx));
    settled(cx, &o, "the checkout", |w, _| {
        head(&t) == "topic" && w.try_find("periodic-fetch-running").is_none()
    });
    let before = beat_len(&t);
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(beat_len(&t), before, "the fetch is still running");
    // Cancelled is not a failure.
    act(cx, &o, |w, _| {
        assert!(w.try_find("periodic-fetch-failed").is_none());
        assert!(w.try_find("action-error").is_none());
    });
}

#[gpui_kit::test]
fn after_a_failure_the_periodic_fetch_waits_for_a_manual_fetch(cx: &mut TestAppContext) {
    let t = repo();
    let mut origin = add_remote(&t, "origin");
    let tries = t.path().join(".git/tries.txt");
    t.git(&[
        "config",
        "remote.origin.uploadpack",
        &format!("echo x >> '{}'; exit 1", sh(&tries)),
    ]);
    let count = || std::fs::read_to_string(&tries).map_or(0, |s| s.lines().count());
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "main");
    focus(&o, cx, true);
    advance(cx, TURN);
    settled(cx, &o, "the failure", |w, _| {
        w.try_find("periodic-fetch-failed").is_some()
    });
    assert_eq!(count(), 1);
    // Only the icon: no red strip.
    act(cx, &o, |w, _| assert!(w.try_find("action-error").is_none()));
    let reason = view(&o, cx).read_with(cx, |v, _| v.periodic_fetch_failure().cloned());
    assert!(reason.is_some_and(|r| !r.is_empty()));

    // It waits.
    advance(cx, TURN);
    advance(cx, TURN);
    settled(cx, &o, "nothing", |_, _| true);
    assert_eq!(count(), 1);

    // A manual fetch that fails keeps it stopped; one that works resumes it.
    act(cx, &o, |w, cx| w.click("fetch-all", cx));
    wait_until(cx, &o, "the error", |w, _| {
        w.try_find("action-error").is_some()
    });
    assert_eq!(count(), 2);
    act(cx, &o, |w, _| {
        assert!(w.try_find("periodic-fetch-failed").is_some())
    });
    t.git(&["config", "--unset", "remote.origin.uploadpack"]);
    act(cx, &o, |w, cx| w.click("fetch-all", cx));
    wait_for_label(cx, &o, "remote", "origin/main");
    act(cx, &o, |w, _| {
        assert!(w.try_find("periodic-fetch-failed").is_none())
    });
    let next = origin.commit("next");
    advance(cx, TURN);
    settled(cx, &o, "the periodic fetch again", |_, _| {
        t.rev_parse("origin/main") == next
    });
}
