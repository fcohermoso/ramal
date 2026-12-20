//! How the graph and the detail show (PRD 02, stories 27-34): the detail at
//! the bottom, the arrows and the links that move the selection, dimming,
//! combined labels and the list of files.

mod support;
use support::*;

use ramal_core::settings::{DetailPosition, FileView, Presentation};
use ramal_ui::DetailTarget;

/// Changes the presentation as Preferences or View do.
fn present(o: &Open, cx: &mut TestAppContext, f: impl FnOnce(&mut Presentation)) {
    let ws = o.ws.clone();
    cx.update_window(o.window.into(), |_, window, cx| {
        ws.update(cx, |w, cx| {
            let mut s = w.settings().clone();
            f(&mut s.presentation);
            w.set_settings(s, window, cx);
        });
    })
    .unwrap();
    cx.run_until_parked();
}

fn opened(o: &Open, cx: &mut TestAppContext) -> Option<DetailTarget> {
    view(o, cx).read_with(cx, |v, _| v.open_detail())
}

fn wait_for_rows(cx: &mut TestAppContext, o: &Open, rows: usize) {
    wait_until(cx, o, "the rows", |w, _| {
        w.try_find(("row", rows - 1)).is_some()
    });
}

/// Clicks a row and waits for its detail.
fn select(cx: &mut TestAppContext, o: &Open, row: usize) {
    act(cx, o, |w, cx| w.click(("row", row), cx));
    wait_until(cx, o, "the detail", |_, cx| {
        let v = o.ws.read(cx).tab_view(0).unwrap();
        v.read(cx).detail_loaded()
    });
}

fn key(mac: &'static str, other: &'static str) -> &'static str {
    if cfg!(target_os = "macos") {
        mac
    } else {
        other
    }
}

fn press(cx: &mut TestAppContext, o: &Open, keys: &str) {
    act(cx, o, |w, cx| w.press(keys, cx));
}

fn wait_for_open(cx: &mut TestAppContext, o: &Open, target: DetailTarget) {
    wait_until(cx, o, &format!("{target:?} selected"), |_, cx| {
        let v = o.ws.read(cx).tab_view(0).unwrap();
        v.read(cx).open_detail() == Some(target)
    });
}

#[gpui_kit::test]
fn at_the_bottom_the_detail_follows_the_selection_under_the_graph(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 3);
    present(&o, cx, |p| p.detail = DetailPosition::Bottom);
    wait_until(cx, &o, "the empty panel", |w, _| {
        w.try_find("detail-none").is_some()
    });

    select(cx, &o, 0);
    act(cx, &o, |w, _| {
        assert!(w.try_find("detail-none").is_none());
        let commits = w.find("commits").bounds();
        let detail = w.find("detail").bounds();
        assert!(
            commits.bottom() <= detail.top(),
            "the panel is under the graph"
        );
        let row = w.find(("row", 0usize)).bounds();
        let next = w.find(("row", 1usize)).bounds();
        assert!(
            row.bottom() <= next.top() + px(1.),
            "no detail between rows"
        );
    });
    // Another click on it keeps it selected; another row moves the panel.
    act(cx, &o, |w, cx| w.click(("row", 0usize), cx));
    assert_eq!(opened(&o, cx), Some(DetailTarget::Commit(0)));
    select(cx, &o, 2);
    assert_eq!(opened(&o, cx), Some(DetailTarget::Commit(2)));
    // Esc takes the selection away.
    press(cx, &o, "escape");
    assert_eq!(opened(&o, cx), None);
    act(cx, &o, |w, _| assert!(w.try_find("detail-none").is_some()));

    // Back in line, the detail goes under its row again.
    present(&o, cx, |p| p.detail = DetailPosition::Inline);
    select(cx, &o, 0);
    act(cx, &o, |w, _| {
        assert!(w.try_find("detail-bottom").is_none());
        let detail = w.find("detail").bounds();
        let next = w.find(("row", 1usize)).bounds();
        assert!(detail.bottom() <= next.top());
    });
}

#[gpui_kit::test]
fn arrows_move_the_selection_with_its_detail(cx: &mut TestAppContext) {
    // Rows: main work, topic work, first.
    let t = repo();
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 3);
    select(cx, &o, 0);

    press(cx, &o, "down");
    wait_for_open(cx, &o, DetailTarget::Commit(1));
    press(cx, &o, "up");
    wait_for_open(cx, &o, DetailTarget::Commit(0));

    // The first parent of "main work" is "first".
    press(cx, &o, key("cmd-down", "ctrl-down"));
    wait_for_open(cx, &o, DetailTarget::Commit(2));
    // Up to its nearest child, then to the other.
    press(cx, &o, key("cmd-up", "ctrl-up"));
    wait_for_open(cx, &o, DetailTarget::Commit(1));
    press(cx, &o, key("cmd-down", "ctrl-down"));
    wait_for_open(cx, &o, DetailTarget::Commit(2));
    press(cx, &o, key("cmd-shift-up", "ctrl-shift-up"));
    wait_for_open(cx, &o, DetailTarget::Commit(0));
}

#[gpui_kit::test]
fn the_second_parent_of_a_merge_is_a_key_away(cx: &mut TestAppContext) {
    // Rows: merge, main work, topic work, first.
    let mut t = repo();
    t.merge(&["topic"], "merge topic");
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 4);
    select(cx, &o, 0);
    press(cx, &o, key("cmd-shift-down", "ctrl-shift-down"));
    wait_for_open(cx, &o, DetailTarget::Commit(2));
    // Up from "topic work", the merge is its only child; then its first
    // parent.
    press(cx, &o, key("cmd-up", "ctrl-up"));
    wait_for_open(cx, &o, DetailTarget::Commit(0));
    press(cx, &o, key("cmd-down", "ctrl-down"));
    wait_for_open(cx, &o, DetailTarget::Commit(1));
}

#[gpui_kit::test]
fn a_parent_link_loads_until_its_commit_shows(cx: &mut TestAppContext) {
    // "late" is newest and its parent, the root, is the oldest of many.
    let mut t = TestRepo::new();
    t.commit("root");
    t.branch("old");
    for i in 0..80 {
        t.commit(&format!("work {i}"));
    }
    t.checkout("old");
    t.commit("late");
    // Small pages, from the start.
    let dir = tempfile::tempdir().unwrap();
    let pages = "initial_commits = 5\nmore_commits = 5\n";
    std::fs::write(dir.path().join("settings.toml"), pages).unwrap();
    let store = StateFile::at(dir.path().join("state.json"));
    let o = open_with(cx, t.path(), store, dir);
    wait_until(cx, &o, "a short page", |_, cx| {
        let v = o.ws.read(cx).tab_view(0).unwrap();
        let len = v.read(cx).history_len();
        len > 0 && len < 82
    });
    select(cx, &o, 0);
    wait_until(cx, &o, "the parent link", |w, _| {
        w.try_find(("detail-parent", 0usize)).is_some()
    });
    act(cx, &o, |w, cx| w.click(("detail-parent", 0usize), cx));
    wait_for_open(cx, &o, DetailTarget::Commit(81));
}

#[gpui_kit::test]
fn dimming_spares_head_and_its_ancestors_and_the_selection(cx: &mut TestAppContext) {
    // Rows: merge, main work, topic work, first; HEAD on the merge, with
    // "other" apart.
    let mut t = repo();
    t.merge(&["topic"], "merge topic");
    t.branch("other");
    t.checkout("other");
    t.commit("other work");
    t.checkout("main");
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 5);
    let dimmed = |o: &Open, cx: &mut TestAppContext| -> Vec<bool> {
        settle(cx, o);
        let v = view(o, cx);
        v.read_with(cx, |v, _| (0..5).map(|r| v.row_dimmed(r)).collect())
    };
    assert_eq!(dimmed(&o, cx), [false; 5]);

    present(&o, cx, |p| p.dim_not_head = true);
    // Row 0 is "other work".
    assert_eq!(dimmed(&o, cx), [true, false, false, false, false]);

    present(&o, cx, |p| {
        p.dim_not_head = false;
        p.dim_merges = true;
    });
    assert_eq!(dimmed(&o, cx), [false, true, false, false, false]);
    // The selected row shows as it is.
    select(cx, &o, 1);
    assert_eq!(dimmed(&o, cx), [false; 5]);
}

#[gpui_kit::test]
fn a_branch_and_its_upstream_on_one_commit_share_a_label(cx: &mut TestAppContext) {
    let t = repo();
    t.git(&["remote", "add", "origin", "/nowhere/ramal-no-such-repo"]);
    t.remote_branch("main", "HEAD");
    t.git(&["config", "branch.main.remote", "origin"]);
    t.git(&["config", "branch.main.merge", "refs/heads/main"]);
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "main");
    wait_until(cx, &o, "one label for both", |w, _| {
        w.try_find(label("remote", "origin/main")).is_none()
    });
    // Its menu has the local branch, and the remote one in a submenu.
    let found = menu_labels(
        cx,
        &o,
        label("branch", "main"),
        &["Copy Branch Name", "origin/main"],
    );
    assert_eq!(found, ["Copy Branch Name", "origin/main"]);

    present(&o, cx, |p| p.combine_labels = false);
    wait_for_label(cx, &o, "remote", "origin/main");
}

#[gpui_kit::test]
fn the_files_switch_between_a_compacted_tree_and_a_list(cx: &mut TestAppContext) {
    let mut t = TestRepo::new();
    t.write("README.md", "hello\n");
    t.write("crates/core/src/lib.rs", "pub fn a() {}\n");
    t.write("crates/core/Cargo.toml", "[package]\n");
    t.commit_all("files");
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 1);
    select(cx, &o, 0);
    wait_until(cx, &o, "the compacted tree", |w, _| {
        w.try_find("folder:crates/core").is_some() && w.try_find("folder:crates").is_none()
    });

    act(cx, &o, |w, cx| w.click("detail-files-list", cx));
    wait_until(cx, &o, "the list", |w, cx| {
        o.ws.read(cx).settings().presentation.files == FileView::List
            && w.try_find("folder:crates/core").is_none()
            && w.try_find("file:crates/core/src/lib.rs").is_some()
    });
    act(cx, &o, |w, cx| w.click("detail-files-tree", cx));
    wait_until(cx, &o, "the tree again", |w, cx| {
        o.ws.read(cx).settings().presentation.files == FileView::Tree
            && w.try_find("folder:crates/core").is_some()
    });
}

#[gpui_kit::test]
fn each_vertex_has_its_tooltip_area(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 3);
    act(cx, &o, |w, _| {
        let vertex = w.find(("vertex", 1usize)).bounds();
        let row = w.find(("row", 1usize)).bounds();
        assert!(row.top() <= vertex.top() && vertex.bottom() <= row.bottom());
    });
}
