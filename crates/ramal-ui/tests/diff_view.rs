//! The diff view in a headless window (PRD stories 32-36): a file of the
//! detail opens it over the whole tab with that file in view; Esc goes back
//! to the graph; the mode is remembered; the difftool button.

use std::time::{Duration, Instant};

use gpui_kit::component::diff::DiffMode;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Entity, SharedString, TestAppContext, Window, WindowHandle, base::Root, px, size,
};
use ramal_git::Repo;
use ramal_test_support::TestRepo;
use ramal_ui::{DetailTarget, DiffView, RepoView, ViewConfig};

struct Open {
    window: WindowHandle<Root>,
    view: Entity<RepoView>,
}

fn open(cx: &mut TestAppContext, repo: &TestRepo) -> Open {
    cx.executor().allow_parking();
    cx.update(gpui_kit::init);
    let repo = Repo::open(repo.git_exe(), repo.path());
    let mut view = None;
    let window = cx.open_window(size(px(1200.), px(800.)), |window, cx| {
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
    mut done: impl FnMut(&mut Window, &RepoView, &gpui_kit::App) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        cx.run_until_parked();
        let view = o.view.clone();
        let ok = cx
            .update_window(o.window.into(), |_, window, cx| {
                window.render_frame(cx);
                done(window, view.read(cx), cx)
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

/// The diff view, once its patch is loaded.
fn diff<'a>(v: &RepoView, cx: &'a gpui_kit::App) -> Option<&'a DiffView> {
    v.diff().map(|d| d.read(cx)).filter(|d| d.loaded())
}

fn lines(n: usize, tag: &str) -> String {
    (0..n).map(|i| format!("{tag} {i}\n")).collect()
}

/// Row 0 changes three files; a.txt and z.txt are long, m.txt short.
fn repo() -> TestRepo {
    let mut r = TestRepo::new();
    r.git(&["config", "diff.tool", ""]);
    r.git(&["config", "merge.tool", ""]);
    r.write("a.txt", lines(200, "a"));
    r.write("m.txt", "m\n");
    r.write("z.txt", lines(200, "z"));
    r.commit_all("first");
    r.write("a.txt", lines(200, "A"));
    r.write("m.txt", "m changed\n");
    r.write("z.txt", lines(200, "Z"));
    r.commit_all("second");
    r
}

/// Opens the detail of row 0 and, from it, the diff of `file`.
fn open_diff(cx: &mut TestAppContext, o: &Open, file: &str) {
    wait_until(cx, o, "the rows", |w, _, _| {
        w.try_find(("row", 0usize)).is_some()
    });
    if o.view.read_with(cx, |v, _| v.open_detail()).is_none() {
        act(cx, o, |w, cx| w.click(("row", 0usize), cx));
    }
    let id = SharedString::from(format!("file:{file}"));
    wait_until(cx, o, "the file in the detail", |w, _, _| {
        w.try_find(id.clone()).is_some()
    });
    act(cx, o, |w, cx| w.click(id, cx));
    wait_until(cx, o, "the diff", |_, v, cx| diff(v, cx).is_some());
}

fn top_file(o: &Open, cx: &mut TestAppContext) -> Option<String> {
    let mut top = None;
    wait_until(cx, o, "a laid out diff", |_, v, cx| {
        top = diff(v, cx).and_then(|d| d.top_file(cx));
        top.is_some()
    });
    top
}

#[gpui_kit::test]
fn a_file_of_the_detail_opens_the_diff_view_and_escape_goes_back(cx: &mut TestAppContext) {
    let r = repo();
    let o = open(cx, &r);
    open_diff(cx, &o, "m.txt");
    act(cx, &o, |w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("diff-view").is_some());
        assert!(w.try_find("commits").is_none(), "the view takes the tab");
        for f in ["a.txt", "m.txt", "z.txt"] {
            assert!(
                w.try_find(SharedString::from(format!("diff-list:{f}")))
                    .is_some()
            );
        }
    });
    assert_eq!(top_file(&o, cx).as_deref(), Some("m.txt"));

    act(cx, &o, |w, cx| w.press("escape", cx));
    act(cx, &o, |w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("diff-view").is_none());
        assert!(w.try_find("commits").is_some());
    });
    // The detail it came from is still open.
    assert_eq!(
        o.view.read_with(cx, |v, _| v.open_detail()),
        Some(DetailTarget::Commit(0))
    );
}

#[gpui_kit::test]
fn the_file_list_scrolls_to_a_file(cx: &mut TestAppContext) {
    let r = repo();
    let o = open(cx, &r);
    open_diff(cx, &o, "a.txt");
    assert_eq!(top_file(&o, cx).as_deref(), Some("a.txt"));
    act(cx, &o, |w, cx| w.click("diff-list:m.txt", cx));
    assert_eq!(top_file(&o, cx).as_deref(), Some("m.txt"));
}

#[gpui_kit::test]
fn the_first_diff_is_side_by_side_and_then_the_last_mode_is_kept(cx: &mut TestAppContext) {
    let r = repo();
    let o = open(cx, &r);
    open_diff(cx, &o, "m.txt");
    let mode = |o: &Open, cx: &mut TestAppContext| {
        o.view
            .read_with(cx, |v, cx| v.diff().map(|d| d.read(cx).mode(cx)))
    };
    assert_eq!(mode(&o, cx), Some(DiffMode::Split));
    act(cx, &o, |w, cx| w.click("diff-mode-unified", cx));
    assert_eq!(mode(&o, cx), Some(DiffMode::Unified));

    act(cx, &o, |w, cx| w.press("escape", cx));
    open_diff(cx, &o, "a.txt");
    assert_eq!(mode(&o, cx), Some(DiffMode::Unified));
}

#[gpui_kit::test]
fn files_with_many_changed_lines_start_collapsed(cx: &mut TestAppContext) {
    let mut r = TestRepo::new();
    r.write("big.txt", lines(1001, "old"));
    r.write("small.txt", "s\n");
    r.commit_all("first");
    r.write("big.txt", lines(1001, "new"));
    r.write("small.txt", "s2\n");
    r.commit_all("second");
    let o = open(cx, &r);
    open_diff(cx, &o, "small.txt");
    let collapsed = |path: &'static str, o: &Open, cx: &mut TestAppContext| {
        o.view.read_with(cx, |v, cx| {
            v.diff().unwrap().read(cx).is_collapsed(path, cx)
        })
    };
    assert!(collapsed("big.txt", &o, cx), "1001 + 1001 changed lines");
    assert!(!collapsed("small.txt", &o, cx));
}

#[gpui_kit::test]
fn without_a_difftool_its_button_is_disabled(cx: &mut TestAppContext) {
    let r = repo();
    let o = open(cx, &r);
    open_diff(cx, &o, "m.txt");
    wait_until(cx, &o, "the header button", |w, _, _| {
        w.try_find("difftool:m.txt").is_some()
    });
    act(cx, &o, |w, _| {
        assert_eq!(w.find("difftool:m.txt").disabled(), Some(true));
    });
}

#[gpui_kit::test]
fn the_difftool_button_opens_the_file_in_the_tool(cx: &mut TestAppContext) {
    let r = repo();
    let copy = r.path().join("remote-copy");
    let target = copy.to_string_lossy().replace('\\', "/");
    r.git(&["config", "diff.tool", "fake"]);
    r.git(&[
        "config",
        "difftool.fake.cmd",
        &format!("cp \"$REMOTE\" \"{target}\""),
    ]);
    let o = open(cx, &r);
    open_diff(cx, &o, "m.txt");
    wait_until(cx, &o, "the header button", |w, _, _| {
        w.try_find("difftool:m.txt")
            .is_some_and(|b| b.disabled() != Some(true))
    });
    act(cx, &o, |w, cx| w.click("difftool:m.txt", cx));
    let deadline = Instant::now() + Duration::from_secs(30);
    while std::fs::read_to_string(&copy).unwrap_or_default() != "m changed\n" {
        assert!(Instant::now() < deadline, "the difftool never ran");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[gpui_kit::test]
fn the_uncommitted_changes_open_with_untracked_files(cx: &mut TestAppContext) {
    let r = repo();
    r.git(&["config", "diff.tool", "fake"]);
    r.write("m.txt", "edited\n");
    r.write("new.txt", "brand new\n");
    let o = open(cx, &r);
    wait_until(cx, &o, "the uncommitted row", |w, _, _| {
        w.try_find("uncommitted").is_some()
    });
    act(cx, &o, |w, cx| w.click("uncommitted", cx));
    wait_until(cx, &o, "the untracked file", |w, _, _| {
        w.try_find("file:new.txt").is_some()
    });
    act(cx, &o, |w, cx| w.click("file:new.txt", cx));
    wait_until(cx, &o, "the diff", |_, v, cx| diff(v, cx).is_some());
    wait_until(cx, &o, "the header buttons", |w, _, _| {
        w.try_find("difftool:new.txt").is_some()
    });
    act(cx, &o, |w, _| {
        assert_eq!(
            w.find("difftool:new.txt").disabled(),
            Some(true),
            "an untracked file has nothing to compare with"
        );
        assert!(w.try_find("diff-list:m.txt").is_some());
    });
}

#[gpui_kit::test]
fn a_large_untracked_file_opens_when_asked(cx: &mut TestAppContext) {
    let r = repo();
    let line = "y".repeat(99) + "\n";
    let n = ramal_core::UNTRACKED_LIMIT as usize / line.len() + 1;
    r.write("big.txt", line.repeat(n));
    let o = open(cx, &r);
    wait_until(cx, &o, "the uncommitted row", |w, _, _| {
        w.try_find("uncommitted").is_some()
    });
    act(cx, &o, |w, cx| w.click("uncommitted", cx));
    wait_until(cx, &o, "the big file", |w, _, _| {
        w.try_find("file:big.txt").is_some()
    });
    act(cx, &o, |w, cx| w.click("file:big.txt", cx));
    wait_until(cx, &o, "the diff", |_, v, cx| diff(v, cx).is_some());
    let additions = |o: &Open, cx: &mut TestAppContext| {
        o.view.read_with(cx, |v, cx| {
            v.diff().unwrap().read(cx).additions("big.txt", cx)
        })
    };
    assert_eq!(additions(&o, cx), Some(0), "not read yet");
    wait_until(cx, &o, "the button", |w, _, _| {
        w.try_find("diff-large:big.txt").is_some()
    });
    act(cx, &o, |w, cx| w.click("diff-large:big.txt", cx));
    wait_until(cx, &o, "the whole file", |_, v, cx| {
        v.diff().unwrap().read(cx).additions("big.txt", cx) == Some(n)
    });
    let collapsed = o.view.read_with(cx, |v, cx| {
        v.diff().unwrap().read(cx).is_collapsed("big.txt", cx)
    });
    assert!(!collapsed, "a file opened on purpose is not collapsed");
}
