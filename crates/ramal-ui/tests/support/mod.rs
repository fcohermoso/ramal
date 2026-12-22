//! Helpers shared by the tests of menus and dialogs.
#![allow(dead_code, unused_imports)]

pub use std::path::Path;
pub use std::time::{Duration, Instant};

pub use gpui_kit::test::TestWindowExt;
pub use gpui_kit::{
    App, AppContext, Entity, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, SharedString, TestAppContext, Window, WindowHandle, base::Root, px, size,
};
pub use ramal_core::state::StateFile;
pub use ramal_test_support::TestRepo;
pub use ramal_ui::{RepoView, Workspace, WorkspaceConfig};

pub struct Open {
    pub window: WindowHandle<Root>,
    pub ws: Entity<Workspace>,
    pub store: StateFile,
    pub _state: tempfile::TempDir,
}

pub fn open(cx: &mut TestAppContext, repo: &Path) -> Open {
    let dir = tempfile::tempdir().unwrap();
    let store = StateFile::at(dir.path().join("state.json"));
    open_with(cx, repo, store, dir)
}

pub fn open_with(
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

pub fn view(o: &Open, cx: &mut TestAppContext) -> Entity<RepoView> {
    o.ws.read_with(cx, |w, _| w.tab_view(0).unwrap())
}

/// Waits for `done` with no action running: git shows its effects (a file, a
/// tag on the remote) before it ends, other writes wait until then, and on
/// Windows reading the config while git replaces it fails.
pub fn wait_until(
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
                let busy =
                    o.ws.read(cx)
                        .tab_view(0)
                        .is_some_and(|v| v.read(cx).is_busy());
                !busy && done(window, cx)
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
pub fn act(cx: &mut TestAppContext, o: &Open, f: impl FnOnce(&mut Window, &mut App)) {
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

pub fn id(s: impl Into<String>) -> SharedString {
    SharedString::from(s.into())
}

pub fn label(kind: &str, name: &str) -> SharedString {
    id(format!("ref:{kind}:{name}"))
}

pub fn wait_for_label(cx: &mut TestAppContext, o: &Open, kind: &str, name: &str) {
    let l = label(kind, name);
    wait_until(cx, o, &format!("the label {l}"), move |w, _| {
        w.try_find(l.clone()).is_some()
    });
}

/// Left click at a point of the window.
pub fn click_point(window: &mut Window, position: gpui_kit::Point<gpui_kit::Pixels>, cx: &mut App) {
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
pub fn settle(cx: &mut TestAppContext, o: &Open) {
    act(cx, o, |w, cx| w.render_frame(cx));
}

/// Menus open on the frame after the click.
pub fn wait_for_menu(cx: &mut TestAppContext, o: &Open) {
    wait_until(cx, o, "the menu", |w, _| {
        w.try_find("popup-menu").is_some()
            && [
                "Copy Branch Name",
                "Copy Tag Name",
                "Copy Commit Hash",
                "Copy Stash Hash",
                "Clean Untracked…",
                "Copy Relative Path",
            ]
            .iter()
            .any(|l| w.within("popup-menu").try_find_by_label(l).is_some())
    });
}

/// The labels of the menu that a right click on `target` opens.
pub fn menu_labels(
    cx: &mut TestAppContext,
    o: &Open,
    target: impl Into<gpui_kit::ElementId>,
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
pub fn pick(cx: &mut TestAppContext, o: &Open, target: impl Into<gpui_kit::ElementId>, item: &str) {
    settle(cx, o);
    act(cx, o, |w, cx| w.right_click(target, cx));
    wait_for_menu(cx, o);
    act(cx, o, |w, cx| {
        let at = w.within("popup-menu").find_by_label(item).bounds().center();
        click_point(w, at, cx);
    });
}

pub fn head(t: &TestRepo) -> String {
    t.git(&["symbolic-ref", "--short", "HEAD"])
        .trim()
        .to_string()
}

pub fn branches(t: &TestRepo) -> Vec<String> {
    t.git(&["branch", "--format=%(refname:short)"])
        .lines()
        .map(str::to_string)
        .collect()
}

/// `main` and an unmerged `topic`.
pub fn repo() -> TestRepo {
    let mut t = TestRepo::new();
    t.commit("first");
    t.branch("topic");
    t.checkout("topic");
    t.commit("topic work");
    t.checkout("main");
    t.commit("main work");
    t
}

pub fn select_all() -> &'static str {
    if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    }
}

/// A checker that answers `answer` and counts its calls (PRD 05).
pub fn fake_checker(
    answer: Result<Option<ramal_core::update::Update>, ramal_core::update::CheckError>,
) -> (
    ramal_ui::UpdateChecker,
    std::sync::Arc<std::sync::atomic::AtomicUsize>,
) {
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = calls.clone();
    let checker = ramal_ui::UpdateChecker::new(move || {
        counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        answer.clone()
    });
    (checker, calls)
}

/// A version newer than any.
pub fn newer() -> ramal_core::update::Update {
    ramal_core::update::Update {
        version: "99.1.0".parse().unwrap(),
        url: "https://example.org/ramal_99.1.0_x64-setup.exe".to_string(),
        signature: String::new(),
        notes: "https://example.org/v99.1.0".to_string(),
    }
}
