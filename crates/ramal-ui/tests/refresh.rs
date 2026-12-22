//! Refreshing after changes made outside Ramal (#13, PRD stories 45-48):
//! the Refresh button and Ctrl/Cmd+R, the watcher, the view kept in place,
//! background tabs marked as pending and the fingerprint check.

use std::path::Path;
use std::time::{Duration, Instant};

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Entity, SharedString, TestAppContext, Window, WindowHandle, base::Root, px, size,
};
use ramal_core::state::StateFile;
use ramal_test_support::TestRepo;
use ramal_ui::{DetailTarget, RepoView, ViewConfig, Workspace, WorkspaceConfig};

struct Open {
    window: WindowHandle<Root>,
    ws: Entity<Workspace>,
    _state: tempfile::TempDir,
}

fn open(cx: &mut TestAppContext, watch: bool) -> Open {
    cx.executor().allow_parking();
    cx.update(|cx| {
        gpui_kit::init(cx);
        ramal_ui::init(cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let store = StateFile::at(dir.path().join("state.json"));
    let config = WorkspaceConfig {
        view: ViewConfig {
            watch,
            ..ViewConfig::default()
        },
        ..WorkspaceConfig::default()
    };
    let mut ws = None;
    let window = cx.open_window(size(px(1200.), px(800.)), |window, cx| {
        let w = cx.new(|cx| Workspace::new(store, config, window, cx));
        ws = Some(w.clone());
        Root::new(w, window, cx)
    });
    Open {
        window,
        ws: ws.unwrap(),
        _state: dir,
    }
}

fn open_paths(cx: &mut TestAppContext, o: &Open, paths: &[&Path]) {
    let paths = paths.iter().map(|p| p.to_path_buf()).collect();
    let ws = o.ws.clone();
    cx.update_window(o.window.into(), |_, window, cx| {
        ws.update(cx, |w, cx| w.open_paths(paths, window, cx));
    })
    .unwrap();
}

fn view(o: &Open, cx: &mut TestAppContext, tab: usize) -> Entity<RepoView> {
    o.ws.read_with(cx, |w, _| w.tab_view(tab).unwrap())
}

fn wait_until(
    cx: &mut TestAppContext,
    o: &Open,
    what: &str,
    mut done: impl FnMut(&mut Window, &Workspace, &gpui_kit::App) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        cx.run_until_parked();
        let ws = o.ws.clone();
        let ok = cx
            .update_window(o.window.into(), |_, window, cx| {
                window.render_frame(cx);
                done(window, ws.read(cx), cx)
            })
            .unwrap();
        if ok {
            return;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Waits until tab `tab` shows `n` commits.
fn wait_for_commits(cx: &mut TestAppContext, o: &Open, tab: usize, n: usize) {
    wait_until(cx, o, &format!("{n} commits"), |_, w, cx| {
        w.tab_view(tab)
            .is_some_and(|v| v.read(cx).history_len() == n)
    });
}

/// Lets time pass, as for a watcher that must not fire.
fn idle(cx: &mut TestAppContext, d: Duration) {
    let end = Instant::now() + d;
    while Instant::now() < end {
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn act(cx: &mut TestAppContext, o: &Open, f: impl FnOnce(&mut Window, &mut gpui_kit::App)) {
    cx.update_window(o.window.into(), |_, w, cx| f(w, cx))
        .unwrap();
}

fn linear(commits: usize) -> TestRepo {
    let mut r = TestRepo::new();
    for i in 0..commits {
        r.commit(&format!("c{i}"));
    }
    r
}

#[gpui_kit::test]
fn the_refresh_button_and_ctrl_r_pick_up_outside_commits(cx: &mut TestAppContext) {
    let mut r = linear(2);
    let o = open(cx, false);
    open_paths(cx, &o, &[r.path()]);
    wait_for_commits(cx, &o, 0, 2);

    r.commit("outside");
    idle(cx, Duration::from_millis(800));
    assert_eq!(view(&o, cx, 0).read_with(cx, |v, _| v.history_len()), 2);
    act(cx, &o, |w, cx| w.click("refresh", cx));
    wait_for_commits(cx, &o, 0, 3);

    r.commit("outside again");
    let key = if cfg!(target_os = "macos") {
        "cmd-r"
    } else {
        "ctrl-r"
    };
    act(cx, &o, |w, cx| w.press(key, cx));
    wait_for_commits(cx, &o, 0, 4);
}

#[gpui_kit::test]
fn an_outside_commit_appears_without_moving_the_view(cx: &mut TestAppContext) {
    let mut r = linear(80);
    let o = open(cx, true);
    open_paths(cx, &o, &[r.path()]);
    wait_for_commits(cx, &o, 0, 80);
    let v = view(&o, cx, 0);
    v.update(cx, |v, cx| v.scroll_to_row(30, cx));
    wait_until(cx, &o, "the scroll", |_, _, cx| {
        v.read(cx).scroll_top_row() == 30
    });
    let top = v.read_with(cx, |v, _| v.commit_id(30)).unwrap();

    r.commit("from the terminal");
    wait_for_commits(cx, &o, 0, 81);
    let (row, id) = v.read_with(cx, |v, _| {
        let row = v.scroll_top_row();
        (row, v.commit_id(row))
    });
    assert_eq!(row, 31);
    assert_eq!(id, Some(top));
}

#[gpui_kit::test]
fn the_open_detail_follows_its_commit_or_closes(cx: &mut TestAppContext) {
    let mut r = linear(5);
    let o = open(cx, true);
    open_paths(cx, &o, &[r.path()]);
    wait_until(cx, &o, "the rows", |w, _, _| {
        w.try_find(("row", 4usize)).is_some()
    });
    act(cx, &o, |w, cx| w.click(("row", 2usize), cx));
    let v = view(&o, cx, 0);
    assert_eq!(
        v.read_with(cx, |v, _| v.open_detail()),
        Some(DetailTarget::Commit(2))
    );

    r.commit("from the terminal");
    wait_for_commits(cx, &o, 0, 6);
    assert_eq!(
        v.read_with(cx, |v, _| v.open_detail()),
        Some(DetailTarget::Commit(3))
    );

    // The open commit is no longer reachable.
    r.git(&["reset", "-q", "--hard", "HEAD~4"]);
    wait_for_commits(cx, &o, 0, 2);
    assert_eq!(v.read_with(cx, |v, _| v.open_detail()), None);
}

#[gpui_kit::test]
fn editing_a_file_updates_the_uncommitted_row(cx: &mut TestAppContext) {
    let r = linear(2);
    let o = open(cx, true);
    open_paths(cx, &o, &[r.path()]);
    wait_until(cx, &o, "the count", |_, w, cx| {
        w.tab_view(0)
            .is_some_and(|v| v.read(cx).uncommitted() == Some(0))
    });
    r.write("notes.txt", "draft");
    wait_until(cx, &o, "the new count", |_, w, cx| {
        w.tab_view(0)
            .is_some_and(|v| v.read(cx).uncommitted() == Some(1))
    });
    assert_eq!(view(&o, cx, 0).read_with(cx, |v, _| v.loads()), 1);
}

#[gpui_kit::test]
fn a_background_tab_waits_and_refreshes_when_activated(cx: &mut TestAppContext) {
    let (mut a, b) = (linear(1), linear(1));
    let o = open(cx, true);
    open_paths(cx, &o, &[a.path(), b.path()]);
    wait_for_commits(cx, &o, 0, 1);
    wait_for_commits(cx, &o, 1, 1);

    a.commit("while in the background");
    wait_until(cx, &o, "the pending mark", |w, _, _| {
        w.try_find(SharedString::from("tab-pending:0")).is_some()
    });
    assert_eq!(view(&o, cx, 0).read_with(cx, |v, _| v.history_len()), 1);

    act(cx, &o, |w, cx| w.click("tab:0", cx));
    wait_for_commits(cx, &o, 0, 2);
    wait_until(cx, &o, "no pending mark", |w, _, _| {
        w.try_find(SharedString::from("tab-pending:0")).is_none()
    });
}

#[gpui_kit::test]
fn the_fingerprint_refreshes_only_when_something_changed(cx: &mut TestAppContext) {
    let mut r = linear(2);
    let o = open(cx, false);
    open_paths(cx, &o, &[r.path()]);
    wait_for_commits(cx, &o, 0, 2);
    let v = view(&o, cx, 0);

    v.update(cx, |v, cx| v.check_for_changes(cx));
    idle(cx, Duration::from_millis(500));
    assert_eq!(v.read_with(cx, |v, _| v.loads()), 1);

    r.commit("missed by the watcher");
    v.update(cx, |v, cx| v.check_for_changes(cx));
    wait_for_commits(cx, &o, 0, 3);
    assert_eq!(v.read_with(cx, |v, _| v.loads()), 2);
}
