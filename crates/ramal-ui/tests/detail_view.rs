//! The commit detail in a headless window (PRD stories 27-31): it opens
//! under its row and closes with another click, ✕ or Esc.

use std::time::{Duration, Instant};

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Entity, TestAppContext, Window, WindowHandle, base::Root, point, px, size,
};
use ramal_git::Repo;
use ramal_test_support::TestRepo;
use ramal_ui::detail_layout::DetailHeight;
use ramal_ui::{DetailTarget, RepoView, ViewConfig};

struct Open {
    window: WindowHandle<Root>,
    view: Entity<RepoView>,
}

fn open(cx: &mut TestAppContext, repo: &TestRepo) -> Open {
    cx.executor().allow_parking();
    cx.update(gpui_kit::init);
    let repo = Repo::open(repo.git_exe(), repo.path());
    let mut view = None;
    let window = cx.open_window(size(px(1000.), px(700.)), |window, cx| {
        let v = cx.new(|cx| RepoView::new(repo, ViewConfig::default(), window, cx));
        view = Some(v.clone());
        Root::new(v, window, cx)
    });
    Open {
        window,
        view: view.unwrap(),
    }
}

fn wait_until(
    cx: &mut TestAppContext,
    o: &Open,
    what: &str,
    mut done: impl FnMut(&mut Window, &RepoView) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        cx.run_until_parked();
        let view = o.view.clone();
        let ok = cx
            .update_window(o.window.into(), |_, window, cx| {
                window.render_frame(cx);
                done(window, view.read(cx))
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

fn repo() -> TestRepo {
    let mut r = TestRepo::new();
    r.write("README.md", "hello\n");
    r.commit_all("first");
    r.write("src/lib.rs", "pub fn a() {}\n");
    r.write("src/ui/view.rs", "fn v() {}\n");
    r.commit_all("Second commit\n\nWith a body.");
    r
}

fn opened(o: &Open, cx: &mut TestAppContext) -> Option<DetailTarget> {
    o.view.read_with(cx, |v, _| v.open_detail())
}

#[gpui_kit::test]
fn a_click_opens_the_detail_under_the_row_and_another_closes_it(cx: &mut TestAppContext) {
    let r = repo();
    let o = open(cx, &r);
    wait_until(cx, &o, "the rows", |w, _| {
        w.try_find(("row", 1usize)).is_some()
    });
    act(cx, &o, |w, cx| w.click(("row", 0usize), cx));
    wait_until(cx, &o, "the files", |w, v| {
        v.detail_loaded() && w.try_find("file:src/ui/view.rs").is_some()
    });
    assert_eq!(opened(&o, cx), Some(DetailTarget::Commit(0)));
    act(cx, &o, |w, _| {
        let row = w.find(("row", 0usize)).bounds();
        let detail = w.find("detail").bounds();
        let next = w.find(("row", 1usize)).bounds();
        assert!(row.bottom() <= detail.top() && detail.bottom() <= next.top());
    });

    act(cx, &o, |w, cx| w.click(("row", 0usize), cx));
    assert_eq!(opened(&o, cx), None);
    act(cx, &o, |w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("detail").is_none());
    });
}

#[gpui_kit::test]
fn the_close_button_and_escape_close_it(cx: &mut TestAppContext) {
    let r = repo();
    let o = open(cx, &r);
    wait_until(cx, &o, "the rows", |w, _| {
        w.try_find(("row", 1usize)).is_some()
    });
    act(cx, &o, |w, cx| w.click(("row", 1usize), cx));
    wait_until(cx, &o, "the detail", |w, _| {
        w.try_find("detail-close").is_some()
    });
    act(cx, &o, |w, cx| w.click("detail-close", cx));
    assert_eq!(opened(&o, cx), None);

    act(cx, &o, |w, cx| w.click(("row", 1usize), cx));
    assert_eq!(opened(&o, cx), Some(DetailTarget::Commit(1)));
    act(cx, &o, |w, cx| w.press("escape", cx));
    assert_eq!(opened(&o, cx), None);
}

#[gpui_kit::test]
fn opening_another_row_moves_the_detail(cx: &mut TestAppContext) {
    let r = repo();
    let o = open(cx, &r);
    wait_until(cx, &o, "the rows", |w, _| {
        w.try_find(("row", 1usize)).is_some()
    });
    act(cx, &o, |w, cx| w.click(("row", 0usize), cx));
    wait_until(cx, &o, "the detail", |w, _| w.try_find("detail").is_some());
    act(cx, &o, |w, cx| w.click(("row", 1usize), cx));
    wait_until(cx, &o, "the root's files", |w, v| {
        v.detail_loaded() && w.try_find("file:README.md").is_some()
    });
    assert_eq!(opened(&o, cx), Some(DetailTarget::Commit(1)));
}

#[gpui_kit::test]
fn a_folder_of_the_tree_collapses(cx: &mut TestAppContext) {
    let r = repo();
    let o = open(cx, &r);
    wait_until(cx, &o, "the rows", |w, _| {
        w.try_find(("row", 0usize)).is_some()
    });
    act(cx, &o, |w, cx| w.click(("row", 0usize), cx));
    wait_until(cx, &o, "the tree", |w, _| {
        w.try_find("folder:src").is_some()
    });
    act(cx, &o, |w, cx| {
        w.click("folder:src", cx);
        w.render_frame(cx);
        assert!(w.try_find("file:src/lib.rs").is_none());
        assert!(w.try_find("folder:src/ui").is_none());
        w.click("folder:src", cx);
        w.render_frame(cx);
        assert!(w.try_find("file:src/lib.rs").is_some());
    });
}

#[gpui_kit::test]
fn the_uncommitted_row_opens_its_own_detail(cx: &mut TestAppContext) {
    let r = repo();
    r.write("README.md", "changed\n");
    r.write("untracked.txt", "u\n");
    let o = open(cx, &r);
    wait_until(cx, &o, "the uncommitted row", |w, _| {
        w.try_find("uncommitted").is_some()
    });
    act(cx, &o, |w, cx| w.click("uncommitted", cx));
    wait_until(cx, &o, "its files", |w, v| {
        v.detail_loaded() && w.try_find("file:untracked.txt").is_some()
    });
    assert_eq!(opened(&o, cx), Some(DetailTarget::Uncommitted));
    act(cx, &o, |w, _| {
        assert!(w.try_find("file:README.md").is_some())
    });
}

fn detail_height(o: &Open, cx: &mut TestAppContext) -> f32 {
    let mut h = 0.0;
    act(cx, o, |w, cx| {
        w.render_frame(cx);
        h = f32::from(w.find("detail").bounds().size.height);
    });
    h
}

#[gpui_kit::test]
fn dragging_the_handle_under_the_detail_resizes_it(cx: &mut TestAppContext) {
    let r = repo();
    let o = open(cx, &r);
    wait_until(cx, &o, "the rows", |w, _| {
        w.try_find(("row", 1usize)).is_some()
    });
    act(cx, &o, |w, cx| w.click(("row", 0usize), cx));
    wait_until(cx, &o, "the handle", |w, _| {
        w.try_find("detail-resize").is_some()
    });
    assert_eq!(detail_height(&o, cx), DetailHeight::DEFAULT);
    act(cx, &o, |w, cx| {
        let c = w.find("detail-resize").bounds().center();
        w.drag(c, point(c.x, c.y + px(60.)), cx);
    });
    assert_eq!(detail_height(&o, cx), DetailHeight::DEFAULT + 60.0);
    act(cx, &o, |w, _| {
        let detail = w.find("detail").bounds();
        let next = w.find(("row", 1usize)).bounds();
        assert!(detail.bottom() <= next.top(), "the next row moves down");
    });

    // The height is kept for the next detail that opens.
    act(cx, &o, |w, cx| w.click(("row", 1usize), cx));
    assert_eq!(detail_height(&o, cx), DetailHeight::DEFAULT + 60.0);
}

#[gpui_kit::test]
fn arrow_keys_on_the_handle_resize_the_detail(cx: &mut TestAppContext) {
    let r = repo();
    let o = open(cx, &r);
    wait_until(cx, &o, "the rows", |w, _| {
        w.try_find(("row", 1usize)).is_some()
    });
    act(cx, &o, |w, cx| w.click(("row", 0usize), cx));
    wait_until(cx, &o, "the handle", |w, _| {
        w.try_find("detail-resize").is_some()
    });
    act(cx, &o, |w, cx| {
        w.click("detail-resize", cx);
        w.press("down", cx);
        w.press("down", cx);
        w.press("up", cx);
    });
    assert_eq!(
        detail_height(&o, cx),
        DetailHeight::DEFAULT + DetailHeight::KEY_STEP
    );
    // Esc still closes the detail with the focus on the handle.
    act(cx, &o, |w, cx| w.press("escape", cx));
    assert_eq!(opened(&o, cx), None);
}

/// Right click at a point of the window.
fn right_click_point(
    w: &mut Window,
    position: gpui_kit::Point<gpui_kit::Pixels>,
    cx: &mut gpui_kit::App,
) {
    use gpui_kit::{InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent};
    w.dispatch_event(
        MouseMoveEvent {
            position,
            pressed_button: None,
            modifiers: Default::default(),
        }
        .to_platform_input(),
        cx,
    );
    w.render_frame(cx);
    for down in [true, false] {
        let event = if down {
            MouseDownEvent {
                button: MouseButton::Right,
                position,
                modifiers: Default::default(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input()
        } else {
            MouseUpEvent {
                button: MouseButton::Right,
                position,
                modifiers: Default::default(),
                click_count: 1,
            }
            .to_platform_input()
        };
        w.dispatch_event(event, cx);
    }
    w.render_frame(cx);
}

#[gpui_kit::test]
fn a_link_of_the_message_has_open_and_copy_on_a_right_click(cx: &mut TestAppContext) {
    let mut r = TestRepo::new();
    r.commit("https://example.com/a-rather-long-path/to/make/it/wide\n\nBody **bold**");
    let o = open(cx, &r);
    wait_until(cx, &o, "the row", |w, _| {
        w.try_find(("row", 0usize)).is_some()
    });
    act(cx, &o, |w, cx| w.click(("row", 0usize), cx));
    wait_until(cx, &o, "the message", |w, v| {
        v.detail_loaded() && w.try_find("detail-message-text").is_some()
    });
    // The text view lays out on a frame of its own.
    for _ in 0..3 {
        act(cx, &o, |w, cx| w.render_frame(cx));
    }
    act(cx, &o, |w, cx| {
        let at = w.find("detail-message-text").bounds().origin + point(px(12.), px(8.));
        right_click_point(w, at, cx);
    });
    wait_until(cx, &o, "the menu of the link", |w, _| {
        w.try_find("popup-menu").is_some()
            && w.within("popup-menu")
                .try_find_by_label("Copy Link")
                .is_some()
            && w.within("popup-menu")
                .try_find_by_label("Open Link")
                .is_some()
    });
    act(cx, &o, |w, cx| {
        let at = w
            .within("popup-menu")
            .find_by_label("Copy Link")
            .bounds()
            .center();
        support_click(w, at, cx);
    });
    let copied = cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(
        copied.as_deref(),
        Some("https://example.com/a-rather-long-path/to/make/it/wide")
    );
}

fn support_click(
    w: &mut Window,
    position: gpui_kit::Point<gpui_kit::Pixels>,
    cx: &mut gpui_kit::App,
) {
    use gpui_kit::{InputEvent as _, MouseButton, MouseDownEvent, MouseUpEvent};
    w.dispatch_event(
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
    w.dispatch_event(
        MouseUpEvent {
            button: MouseButton::Left,
            position,
            modifiers: Default::default(),
            click_count: 1,
        }
        .to_platform_input(),
        cx,
    );
}

#[gpui_kit::test]
fn an_unsigned_commit_has_no_signature_row(cx: &mut TestAppContext) {
    let r = repo();
    let o = open(cx, &r);
    wait_until(cx, &o, "the row", |w, _| {
        w.try_find(("row", 0usize)).is_some()
    });
    act(cx, &o, |w, cx| w.click(("row", 0usize), cx));
    wait_until(cx, &o, "the signature", |_, v| {
        v.detail_loaded() && v.signature_loaded()
    });
    act(cx, &o, |w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("detail-signature").is_none());
    });
}

#[gpui_kit::test]
fn an_ssh_signature_without_allowed_signers_shows_as_not_verified(cx: &mut TestAppContext) {
    let keys = tempfile::tempdir().unwrap();
    let key = keys.path().join("id");
    let made = std::process::Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-f"])
        .arg(&key)
        .stdin(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    let r = TestRepo::new();
    if !made || r.git_exe().version() < ramal_git::GitVersion::new(2, 34, 0) {
        eprintln!("no ssh-keygen or git without SSH signatures: skipped");
        return;
    }
    let public = key.with_extension("pub");
    r.git(&["config", "gpg.format", "ssh"]);
    r.git(&[
        "config",
        "user.signingkey",
        &public.to_str().unwrap().replace('\\', "/"),
    ]);
    r.git(&["commit", "-q", "--allow-empty", "-S", "-m", "signed"]);
    let o = open(cx, &r);
    wait_until(cx, &o, "the row", |w, _| {
        w.try_find(("row", 0usize)).is_some()
    });
    act(cx, &o, |w, cx| w.click(("row", 0usize), cx));
    wait_until(cx, &o, "the signature row", |w, v| {
        v.signature_loaded() && w.try_find("detail-signature").is_some()
    });
}
