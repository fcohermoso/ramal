//! The repo view in a headless gpui window (Estrategia de tests, #20): the
//! wiring between the view and the session, not how it looks. git runs for
//! real on its own threads, so the executor may park and the helpers wait
//! in real time.

use std::time::{Duration, Instant};

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Entity, ScrollDelta, TestAppContext, Window, WindowHandle, base::Root, point, px,
    size,
};
use ramal_core::HistoryConfig;
use ramal_git::Repo;
use ramal_test_support::TestRepo;
use ramal_ui::columns::Column;
use ramal_ui::{RepoView, ViewConfig};

fn repo_with(commits: usize) -> TestRepo {
    let mut r = TestRepo::new();
    for i in 0..commits {
        r.commit(&format!("commit {i}"));
    }
    r
}

fn config(initial: usize, more: usize, large_repo: usize) -> ViewConfig {
    ViewConfig {
        history: HistoryConfig {
            initial,
            more,
            ..HistoryConfig::default()
        },
        large_repo,
        ..ViewConfig::default()
    }
}

struct Open {
    window: WindowHandle<Root>,
    view: Entity<RepoView>,
}

fn open(cx: &mut TestAppContext, repo: &TestRepo, config: ViewConfig) -> Open {
    cx.executor().allow_parking();
    cx.update(gpui_kit::init);
    let repo = Repo::open(repo.git_exe(), repo.path());
    let mut view = None;
    let window = cx.open_window(size(px(900.), px(400.)), |window, cx| {
        let v = cx.new(|cx| RepoView::new(repo, config, window, cx));
        view = Some(v.clone());
        Root::new(v, window, cx)
    });
    Open {
        window,
        view: view.unwrap(),
    }
}

/// Renders frames until `done` holds, letting git's threads run.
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

fn with_window<R>(
    cx: &mut TestAppContext,
    o: &Open,
    f: impl FnOnce(&mut Window, &mut gpui_kit::App) -> R,
) -> R {
    cx.update_window(o.window.into(), |_, window, cx| f(window, cx))
        .unwrap()
}

#[gpui_kit::test]
fn shows_a_row_per_commit_and_the_head_row(cx: &mut TestAppContext) {
    let repo = repo_with(3);
    let o = open(cx, &repo, ViewConfig::default());
    wait_until(cx, &o, "the rows", |w, v| {
        v.history_len() == 3 && w.try_find(("row", 2usize)).is_some()
    });
    assert_eq!(o.view.read_with(cx, |v, _| v.head_row()), Some(0));
    with_window(cx, &o, |w, _| assert!(w.find(("row", 0usize)).visible()));
}

#[gpui_kit::test]
fn a_repo_without_commits_has_its_own_view(cx: &mut TestAppContext) {
    let repo = TestRepo::new();
    let o = open(cx, &repo, ViewConfig::default());
    wait_until(cx, &o, "the empty view", |w, _| {
        w.try_find("empty-repo").is_some()
    });
}

#[gpui_kit::test]
fn scrolling_to_the_end_loads_more_without_moving_rows(cx: &mut TestAppContext) {
    let repo = repo_with(150);
    let o = open(cx, &repo, config(60, 20, usize::MAX));
    wait_until(cx, &o, "the first page", |_, v| v.history_len() == 60);
    // The list only scrolls as far as it has measured, so the wheel turns
    // several times, as a user's would, until row 50 is on screen.
    let top_before = with_window(cx, &o, |w, cx| {
        for _ in 0..20 {
            if w.try_find(("row", 50usize)).is_some() {
                break;
            }
            w.scroll("commits", ScrollDelta::Pixels(point(px(0.), px(-300.))), cx);
            w.render_frame(cx);
        }
        w.find(("row", 50usize)).bounds()
    });
    wait_until(cx, &o, "another page", |_, v| v.history_len() > 60);
    let top_after = with_window(cx, &o, |w, cx| {
        w.render_frame(cx);
        w.find(("row", 50usize)).bounds()
    });
    assert_eq!(top_before, top_after);
}

#[gpui_kit::test]
fn arrow_keys_on_a_separator_resize_its_column(cx: &mut TestAppContext) {
    let repo = repo_with(3);
    let o = open(cx, &repo, ViewConfig::default());
    wait_until(cx, &o, "the rows", |_, v| v.history_len() == 3);
    let before = o
        .view
        .read_with(cx, |v, _| v.columns().width(Column::Graph));
    with_window(cx, &o, |w, cx| {
        w.click("sep-graph", cx);
        w.press("right", cx);
        w.press("right", cx);
        w.press("left", cx);
    });
    let after = o
        .view
        .read_with(cx, |v, _| v.columns().width(Column::Graph));
    assert_eq!(after, before + ramal_ui::columns::Columns::KEY_STEP);
    let header = with_window(cx, &o, |w, cx| {
        w.render_frame(cx);
        w.find("col-graph").bounds().size.width
    });
    assert_eq!(header, px(after));
}

#[gpui_kit::test]
fn dragging_a_separator_resizes_its_column(cx: &mut TestAppContext) {
    let repo = repo_with(3);
    let o = open(cx, &repo, ViewConfig::default());
    wait_until(cx, &o, "the rows", |_, v| v.history_len() == 3);
    let before = o
        .view
        .read_with(cx, |v, _| v.columns().width(Column::Graph));
    with_window(cx, &o, |w, cx| {
        let c = w.find("sep-graph").bounds().center();
        w.drag(c, point(c.x + px(40.), c.y), cx);
    });
    let after = o
        .view
        .read_with(cx, |v, _| v.columns().width(Column::Graph));
    assert_eq!(after, before + 40.0);
}

#[gpui_kit::test]
fn the_speed_up_advice_writes_the_commit_graph_only_when_accepted(cx: &mut TestAppContext) {
    let repo = repo_with(10);
    let o = open(cx, &repo, config(300, 100, 5));
    wait_until(cx, &o, "the advice", |w, _| {
        w.try_find("speed-up").is_some()
    });
    let graph = || {
        Repo::open(repo.git_exe(), repo.path())
            .unwrap()
            .commit_graph()
            .unwrap()
            .present
    };
    assert!(!graph());
    with_window(cx, &o, |w, cx| w.click("speed-up-accept", cx));
    wait_until(cx, &o, "the advice to go", |w, _| {
        w.try_find("speed-up").is_none()
    });
    assert!(graph());
}

#[gpui_kit::test]
fn the_speed_up_advice_can_be_dismissed(cx: &mut TestAppContext) {
    let repo = repo_with(10);
    let o = open(cx, &repo, config(300, 100, 5));
    wait_until(cx, &o, "the advice", |w, _| {
        w.try_find("speed-up").is_some()
    });
    with_window(cx, &o, |w, cx| {
        w.click("speed-up-dismiss", cx);
        w.render_frame(cx);
        assert!(w.try_find("speed-up").is_none());
    });
    let present = Repo::open(repo.git_exe(), repo.path())
        .unwrap()
        .commit_graph()
        .unwrap()
        .present;
    assert!(!present);
}

#[gpui_kit::test]
fn no_advice_for_a_small_repo(cx: &mut TestAppContext) {
    let repo = repo_with(3);
    let o = open(cx, &repo, config(300, 100, 5));
    wait_until(cx, &o, "the rows and the check", |_, v| {
        v.history_len() == 3 && v.advice_checked()
    });
    with_window(cx, &o, |w, _| assert!(w.try_find("speed-up").is_none()));
}

#[gpui_kit::test]
fn uncommitted_changes_get_a_row_above_the_commits(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    std::fs::write(repo.path().join("new.txt"), "x\n").unwrap();
    let o = open(cx, &repo, ViewConfig::default());
    wait_until(cx, &o, "the uncommitted row", |w, v| {
        v.uncommitted() == Some(1) && w.try_find("uncommitted").is_some()
    });
    with_window(cx, &o, |w, _| {
        let row = w.find("uncommitted").bounds();
        let first = w.find(("row", 0usize)).bounds();
        assert!(row.origin.y < first.origin.y);
    });
}

#[gpui_kit::test]
fn a_folder_that_is_not_a_repo_shows_the_error(cx: &mut TestAppContext) {
    let dir = tempfile_dir();
    let git = TestRepo::new().git_exe().clone();
    cx.executor().allow_parking();
    cx.update(gpui_kit::init);
    let err = Repo::open(&git, dir.path());
    let window = cx.open_window(size(px(600.), px(300.)), |window, cx| {
        let v = cx.new(|cx| RepoView::new(err, ViewConfig::default(), window, cx));
        Root::new(v, window, cx)
    });
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("open-error").visible());
    })
    .unwrap();
}

fn tempfile_dir() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

#[gpui_kit::test]
fn dragging_the_scrollbar_to_the_bottom_shows_the_last_rows(cx: &mut TestAppContext) {
    use gpui_kit::{InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent};

    let repo = repo_with(150);
    let o = open(cx, &repo, config(150, 20, usize::MAX));
    wait_until(cx, &o, "every row", |_, v| v.history_len() == 150);
    let list = with_window(cx, &o, |w, cx| {
        w.render_frame(cx);
        w.find("commits").bounds()
    });
    // The thumb starts at the top of the track, 4 px in from the right
    // edge and 6 px wide.
    let x = list.right() - px(7.);
    let from = point(x, list.top() + px(6.));
    let to = point(x, list.bottom() + px(50.));
    with_window(cx, &o, |w, cx| {
        let modifiers = Default::default();
        w.dispatch_event(
            MouseMoveEvent {
                position: from,
                pressed_button: None,
                modifiers,
            }
            .to_platform_input(),
            cx,
        );
        w.render_frame(cx);
        w.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position: from,
                modifiers,
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        // The bar takes at most one move per frame time, so the hand moves
        // as slowly as a user's.
        for step in 1..=10 {
            std::thread::sleep(Duration::from_millis(20));
            let y = from.y + (to.y - from.y) * (step as f32 / 10.);
            w.dispatch_event(
                MouseMoveEvent {
                    position: point(x, y),
                    pressed_button: Some(MouseButton::Left),
                    modifiers,
                }
                .to_platform_input(),
                cx,
            );
            w.render_frame(cx);
        }
        w.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position: to,
                modifiers,
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
    });
    wait_until(cx, &o, "the last row", |w, _| {
        w.try_find(("row", 149usize)).is_some_and(|r| r.visible())
    });
    with_window(cx, &o, |w, _| {
        assert!(w.try_find(("row", 0usize)).is_none_or(|r| !r.visible()));
    });
}
