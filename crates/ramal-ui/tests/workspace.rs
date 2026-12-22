//! The window with its tabs (PRD stories 1-9, 14, 25): the welcome screen
//! with recent repos, a tab per repo, the picker for a folder with several
//! repos, and what is remembered in `state.json` between sessions.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Entity, SharedString, TestAppContext, Window, WindowHandle, base::Root, point, px,
    size,
};
use ramal_core::state::{AppState, StateFile};
use ramal_test_support::TestRepo;
use ramal_ui::columns::Column;
use ramal_ui::{ViewConfig, Workspace, WorkspaceConfig};

struct Open {
    window: WindowHandle<Root>,
    ws: Entity<Workspace>,
}

fn open(cx: &mut TestAppContext, store: &StateFile, config: WorkspaceConfig) -> Open {
    cx.executor().allow_parking();
    cx.update(gpui_kit::init);
    let mut ws = None;
    let store = store.clone();
    let window = cx.open_window(size(px(1200.), px(800.)), |window, cx| {
        let w = cx.new(|cx| Workspace::new(store, config, window, cx));
        ws = Some(w.clone());
        Root::new(w, window, cx)
    });
    Open {
        window,
        ws: ws.unwrap(),
    }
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

fn act(cx: &mut TestAppContext, o: &Open, f: impl FnOnce(&mut Window, &mut gpui_kit::App)) {
    cx.update_window(o.window.into(), |_, w, cx| f(w, cx))
        .unwrap();
}

fn open_paths(cx: &mut TestAppContext, o: &Open, paths: &[&Path]) {
    let paths: Vec<PathBuf> = paths.iter().map(|p| p.to_path_buf()).collect();
    let ws = o.ws.clone();
    cx.update_window(o.window.into(), |_, window, cx| {
        ws.update(cx, |w, cx| w.open_paths(paths, window, cx));
    })
    .unwrap();
}

fn canonical(p: &Path) -> PathBuf {
    dunce::canonicalize(p).unwrap()
}

fn tabs(o: &Open, cx: &mut TestAppContext) -> Vec<PathBuf> {
    o.ws.read_with(cx, |w, _| w.tabs())
}

fn id(s: String) -> SharedString {
    SharedString::from(s)
}

fn repo(commits: usize) -> TestRepo {
    let mut r = TestRepo::new();
    for i in 0..commits {
        r.commit(&format!("c{i}"));
    }
    r
}

fn store() -> (tempfile::TempDir, StateFile) {
    let dir = tempfile::tempdir().unwrap();
    let f = StateFile::at(dir.path().join("state.json"));
    (dir, f)
}

#[gpui_kit::test]
fn without_tabs_the_welcome_screen_shows(cx: &mut TestAppContext) {
    let (_d, store) = store();
    let o = open(cx, &store, WorkspaceConfig::default());
    wait_until(cx, &o, "the welcome screen", |w, _, _| {
        w.try_find("welcome").is_some() && w.try_find("welcome-open").is_some()
    });
}

#[gpui_kit::test]
fn a_folder_inside_a_repo_opens_a_tab_for_its_root_once(cx: &mut TestAppContext) {
    let (_d, store) = store();
    let r = repo(2);
    std::fs::create_dir_all(r.path().join("src")).unwrap();
    let o = open(cx, &store, WorkspaceConfig::default());
    open_paths(cx, &o, &[&r.path().join("src")]);
    open_paths(cx, &o, &[r.path()]);
    assert_eq!(tabs(&o, cx), [canonical(r.path())]);
    wait_until(cx, &o, "the graph", |w, _, _| {
        w.try_find("commits").is_some() && w.try_find("welcome").is_none()
    });
    let saved = store.load();
    assert_eq!(saved.tabs, [canonical(r.path())]);
    assert_eq!(
        saved.recents.list().next().unwrap().path,
        canonical(r.path())
    );
}

#[gpui_kit::test]
fn tabs_switch_and_close_back_to_the_welcome_screen(cx: &mut TestAppContext) {
    let (_d, store) = store();
    let (a, b) = (repo(1), repo(1));
    let o = open(cx, &store, WorkspaceConfig::default());
    open_paths(cx, &o, &[a.path(), b.path()]);
    assert_eq!(tabs(&o, cx), [canonical(a.path()), canonical(b.path())]);
    assert_eq!(o.ws.read_with(cx, |w, _| w.active_tab()), Some(1));

    wait_until(cx, &o, "the tab bar", |w, _, _| {
        w.try_find("tab:0").is_some()
    });
    act(cx, &o, |w, cx| w.click("tab:0", cx));
    assert_eq!(o.ws.read_with(cx, |w, _| w.active_tab()), Some(0));
    assert_eq!(store.load().active_tab, 0);

    act(cx, &o, |w, cx| w.click("tab-close:0", cx));
    assert_eq!(tabs(&o, cx), [canonical(b.path())]);
    act(cx, &o, |w, cx| {
        w.render_frame(cx);
        w.click("tab-close:0", cx);
    });
    assert!(tabs(&o, cx).is_empty());
    wait_until(cx, &o, "the welcome screen", |w, _, _| {
        w.try_find("welcome").is_some()
    });
    assert!(store.load().tabs.is_empty());
}

/// A folder holding repos `one`, `two` and `group/three`.
fn folder_of_repos() -> (tempfile::TempDir, Vec<PathBuf>) {
    let dir = tempfile::tempdir().unwrap();
    let mut roots = Vec::new();
    for rel in ["one", "two", "group/three"] {
        let to = dir.path().join(rel);
        std::fs::create_dir_all(&to).unwrap();
        for args in [
            &["init", "-q"][..],
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "x",
            ],
        ] {
            let ok = std::process::Command::new("git")
                .arg("-C")
                .arg(&to)
                .args(args)
                .status()
                .unwrap()
                .success();
            assert!(ok, "git {args:?}");
        }
        roots.push(canonical(&to));
    }
    roots.sort();
    (dir, roots)
}

#[gpui_kit::test]
fn a_folder_of_repos_offers_to_open_one_or_all(cx: &mut TestAppContext) {
    let (_d, store) = store();
    let (dir, roots) = folder_of_repos();
    let o = open(cx, &store, WorkspaceConfig::default());
    open_paths(cx, &o, &[dir.path()]);
    wait_until(cx, &o, "the picker", |w, _, _| {
        w.try_find("picker").is_some()
    });
    act(cx, &o, |w, _| {
        for r in &roots {
            assert!(w.try_find(id(format!("picker:{}", r.display()))).is_some());
        }
    });
    act(cx, &o, |w, cx| w.click("picker-all", cx));
    assert_eq!(tabs(&o, cx), roots);

    open_paths(cx, &o, &[dir.path()]);
    wait_until(cx, &o, "the picker", |w, _, _| {
        w.try_find("picker").is_some()
    });
    act(cx, &o, |w, cx| w.click("picker-cancel", cx));
    act(cx, &o, |w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("picker").is_none());
    });
}

#[gpui_kit::test]
fn one_repo_of_the_picker_can_be_opened(cx: &mut TestAppContext) {
    let (_d, store) = store();
    let (dir, roots) = folder_of_repos();
    let o = open(cx, &store, WorkspaceConfig::default());
    open_paths(cx, &o, &[dir.path()]);
    wait_until(cx, &o, "the picker", |w, _, _| {
        w.try_find("picker").is_some()
    });
    act(cx, &o, |w, cx| {
        w.click(id(format!("picker:{}", roots[1].display())), cx)
    });
    assert_eq!(tabs(&o, cx), [roots[1].clone()]);
}

#[gpui_kit::test]
fn a_folder_without_repos_says_so(cx: &mut TestAppContext) {
    let (_d, store) = store();
    let empty = tempfile::tempdir().unwrap();
    let o = open(cx, &store, WorkspaceConfig::default());
    open_paths(cx, &o, &[empty.path()]);
    wait_until(cx, &o, "the message", |w, _, _| {
        w.try_find("open-error").is_some()
    });
    assert!(tabs(&o, cx).is_empty());
}

#[gpui_kit::test]
fn the_last_session_is_restored(cx: &mut TestAppContext) {
    let (_d, store) = store();
    let (a, b) = (repo(1), repo(1));
    let gone = tempfile::tempdir().unwrap().path().join("gone");
    store
        .save(&AppState {
            tabs: vec![canonical(a.path()), gone, canonical(b.path())],
            active_tab: 2,
            ..AppState::default()
        })
        .unwrap();
    let o = open(cx, &store, WorkspaceConfig::default());
    assert_eq!(tabs(&o, cx), [canonical(a.path()), canonical(b.path())]);
    assert_eq!(o.ws.read_with(cx, |w, _| w.active_tab()), Some(1));
}

#[gpui_kit::test]
fn recent_repos_open_pin_and_go_away(cx: &mut TestAppContext) {
    let (_d, store) = store();
    let (a, b) = (repo(1), repo(1));
    let mut s = AppState::default();
    s.recents.opened(&canonical(a.path()));
    s.recents.opened(&canonical(b.path()));
    store.save(&s).unwrap();
    let o = open(cx, &store, WorkspaceConfig::default());
    let (ka, kb) = (canonical(a.path()), canonical(b.path()));
    wait_until(cx, &o, "the recents", |w, _, _| {
        w.try_find(id(format!("recent:{}", ka.display()))).is_some()
    });
    let top =
        |w: &mut Window, k: &Path| w.find(id(format!("recent:{}", k.display()))).bounds().top();
    act(cx, &o, |w, cx| {
        assert!(top(w, &kb) < top(w, &ka), "newest first");
        w.click(id(format!("recent-pin:{}", ka.display())), cx);
        w.render_frame(cx);
        assert!(top(w, &ka) < top(w, &kb), "pinned first");
        w.click(id(format!("recent-remove:{}", kb.display())), cx);
        w.render_frame(cx);
        assert!(w.try_find(id(format!("recent:{}", kb.display()))).is_none());
    });
    let saved: Vec<_> = store.load().recents.list().cloned().collect();
    assert_eq!(saved.len(), 1);
    assert!(saved[0].pinned);

    act(cx, &o, |w, cx| {
        w.click(id(format!("recent:{}", ka.display())), cx)
    });
    assert_eq!(tabs(&o, cx), [ka]);
}

fn graph_width(o: &Open, cx: &mut TestAppContext) -> f32 {
    o.ws.read_with(cx, |w, cx| {
        w.tab_view(0)
            .unwrap()
            .read(cx)
            .columns()
            .width(Column::Graph)
    })
}

#[gpui_kit::test]
fn column_widths_are_remembered_per_repo(cx: &mut TestAppContext) {
    let (_d, store) = store();
    let r = repo(3);
    let o = open(cx, &store, WorkspaceConfig::default());
    open_paths(cx, &o, &[r.path()]);
    wait_until(cx, &o, "the rows", |w, _, _| {
        w.try_find(("row", 2usize)).is_some()
    });
    let before = graph_width(&o, cx);
    act(cx, &o, |w, cx| {
        let c = w.find("sep-graph").bounds().center();
        w.drag(c, point(c.x + px(40.), c.y), cx);
    });
    let after = graph_width(&o, cx);
    assert_eq!(after, before + 40.0);
    let saved = store.load();
    assert_eq!(saved.repo(r.path()).unwrap().columns.unwrap().graph, after);

    // A new window, as after restarting Ramal.
    let o2 = open(cx, &store, WorkspaceConfig::default());
    wait_until(cx, &o2, "the rows", |w, _, _| {
        w.try_find(("row", 2usize)).is_some()
    });
    assert_eq!(graph_width(&o2, cx), after);
}

#[gpui_kit::test]
fn a_dismissed_speed_up_advice_stays_dismissed(cx: &mut TestAppContext) {
    let (_d, store) = store();
    let r = repo(10);
    let config = WorkspaceConfig {
        view: ViewConfig {
            large_repo: 5,
            ..ViewConfig::default()
        },
        ..WorkspaceConfig::default()
    };
    let o = open(cx, &store, config.clone());
    open_paths(cx, &o, &[r.path()]);
    wait_until(cx, &o, "the advice", |w, _, _| {
        w.try_find("speed-up-dismiss").is_some()
    });
    act(cx, &o, |w, cx| w.click("speed-up-dismiss", cx));
    assert!(
        store
            .load()
            .repo(r.path())
            .unwrap()
            .commit_graph_advice_dismissed
    );

    let o2 = open(cx, &store, config);
    wait_until(cx, &o2, "the rows", |w, _, _| {
        w.try_find(("row", 9usize)).is_some()
    });
    // Give the advice check time to come back.
    for _ in 0..20 {
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(10));
    }
    act(cx, &o2, |w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("speed-up").is_none());
    });
}
