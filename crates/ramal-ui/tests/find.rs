//! The finder and Go to HEAD in a window (PRD 02, stories 1-8): Ctrl+F
//! opens the bar, it searches as one types, Enter and Shift+Enter go from
//! match to match and wrap, an invalid regex searches nothing, a refresh
//! keeps the current match, "Search the whole history" loads the rest, and
//! Ctrl+H selects HEAD.

mod support;
use support::*;

use ramal_ui::DetailTarget;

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

/// Rows, top first: "fix: tres", "fix: dos", "otra cosa", "fix: uno".
fn repo() -> TestRepo {
    let mut t = TestRepo::new();
    t.commit("fix: uno");
    t.commit("otra cosa");
    t.commit("fix: dos");
    t.commit("fix: tres");
    t
}

/// A window whose tabs load `initial` commits, then `more` at a time.
fn small_pages(cx: &mut TestAppContext, t: &TestRepo, initial: usize, more: usize) -> Open {
    let dir = tempfile::tempdir().unwrap();
    let text = format!("initial_commits = {initial}\nmore_commits = {more}\n");
    std::fs::write(dir.path().join("settings.toml"), text).unwrap();
    let store = StateFile::at(dir.path().join("state.json"));
    open_with(cx, t.path(), store, dir)
}

fn wait_for_rows(cx: &mut TestAppContext, o: &Open, rows: usize) {
    wait_until(cx, o, "the rows", |w, _| {
        w.try_find(("row", rows - 1)).is_some()
    });
}

fn matches(o: &Open, cx: &mut TestAppContext) -> Option<Vec<usize>> {
    view(o, cx).read_with(cx, |v, _| v.finder_matches())
}

fn current(o: &Open, cx: &mut TestAppContext) -> Option<usize> {
    view(o, cx).read_with(cx, |v, _| v.finder_current())
}

fn wait_for_current(cx: &mut TestAppContext, o: &Open, row: usize) {
    wait_until(cx, o, &format!("the match on row {row}"), |_, cx| {
        let v = o.ws.read(cx).tab_view(0).unwrap();
        v.read(cx).finder_current() == Some(row)
    });
}

/// Opens the bar with Ctrl+F and types `text`.
fn find(cx: &mut TestAppContext, o: &Open, text: &str) {
    press(cx, o, key("cmd-f", "ctrl-f"));
    wait_until(cx, o, "the bar", |w, _| w.try_find("find-bar").is_some());
    type_in(cx, o, text);
}

/// Types in the focused field and lets the wait before searching pass.
fn type_in(cx: &mut TestAppContext, o: &Open, text: &str) {
    act(cx, o, |w, cx| w.input(text, cx));
    cx.executor().advance_clock(Duration::from_millis(200));
}

#[gpui_kit::test]
fn it_finds_as_one_types_and_enter_goes_down_and_wraps(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 4);

    find(cx, &o, "fix");
    // The first match from the top, selected without its detail.
    wait_for_current(cx, &o, 0);
    assert_eq!(matches(&o, cx), Some(vec![0, 1, 3]));
    let v = view(&o, cx);
    v.read_with(cx, |v, _| {
        assert_eq!(v.selected_row(), Some(DetailTarget::Commit(0)));
        assert_eq!(v.open_detail(), None);
    });

    press(cx, &o, "enter");
    wait_for_current(cx, &o, 1);
    press(cx, &o, "enter");
    wait_for_current(cx, &o, 3);
    act(cx, &o, |w, _| assert!(w.try_find("find-note").is_none()));
    // Past the last one, back to the first, with a note.
    press(cx, &o, "enter");
    wait_for_current(cx, &o, 0);
    act(cx, &o, |w, _| assert!(w.try_find("find-note").is_some()));
    // Shift+Enter goes up, and round to the last.
    press(cx, &o, "shift-enter");
    wait_for_current(cx, &o, 3);
    v.read_with(cx, |v, _| {
        assert_eq!(v.selected_row(), Some(DetailTarget::Commit(3)));
    });

    // Ctrl+F again keeps the bar and its text.
    press(cx, &o, key("cmd-f", "ctrl-f"));
    assert_eq!(matches(&o, cx), Some(vec![0, 1, 3]));

    // Esc with the focus in the bar closes it; the selection stays.
    press(cx, &o, "escape");
    wait_until(cx, &o, "the bar to close", |w, _| {
        w.try_find("find-bar").is_none()
    });
    assert_eq!(matches(&o, cx), None);
    v.read_with(cx, |v, _| {
        assert_eq!(v.selected_row(), Some(DetailTarget::Commit(3)));
    });
}

#[gpui_kit::test]
fn match_case_and_regex_are_remembered_and_a_bad_regex_searches_nothing(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 4);

    find(cx, &o, "FIX");
    wait_for_current(cx, &o, 0);
    act(cx, &o, |w, cx| w.click("find-case", cx));
    wait_until(cx, &o, "no match with case", |_, cx| {
        let v = o.ws.read(cx).tab_view(0).unwrap();
        v.read(cx).finder_matches() == Some(Vec::new())
    });
    act(cx, &o, |w, cx| w.click("find-case", cx));
    act(cx, &o, |w, cx| w.click("find-regex", cx));
    assert!(o.store.load().find.regex);
    assert!(!o.store.load().find.match_case);

    // "FIX(" does not compile: nothing is searched, and the field says so.
    type_in(cx, &o, "(");
    wait_until(cx, &o, "the invalid regex", |_, cx| {
        let v = o.ws.read(cx).tab_view(0).unwrap();
        v.read(cx).finder_invalid()
    });
    assert_eq!(matches(&o, cx), Some(Vec::new()));

    // As a regex, "^fix: (dos|uno)$".
    press(cx, &o, key("cmd-a", "ctrl-a"));
    type_in(cx, &o, "^fix: (dos|uno)$");
    wait_until(cx, &o, "the regex matches", |_, cx| {
        let v = o.ws.read(cx).tab_view(0).unwrap();
        v.read(cx).finder_matches() == Some(vec![1, 3])
    });
}

#[gpui_kit::test]
fn open_detail_opens_the_detail_of_each_match(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 4);

    find(cx, &o, "fix");
    wait_for_current(cx, &o, 0);
    act(cx, &o, |w, cx| w.click("find-open-detail", cx));
    assert!(o.store.load().find.open_detail);
    press(cx, &o, "enter");
    wait_for_current(cx, &o, 1);
    let v = view(&o, cx);
    v.read_with(cx, |v, _| {
        assert_eq!(v.open_detail(), Some(DetailTarget::Commit(1)));
    });
}

#[gpui_kit::test]
fn a_refresh_keeps_the_search_and_the_current_match(cx: &mut TestAppContext) {
    let mut t = repo();
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 4);

    find(cx, &o, "fix");
    wait_for_current(cx, &o, 0);
    press(cx, &o, "enter");
    wait_for_current(cx, &o, 1);
    let dos = t.rev_parse("HEAD~1");

    // A new match on top: the current one is still "fix: dos", a row down.
    t.commit("fix: cuatro");
    let v = view(&o, cx);
    cx.update_window(o.window.into(), |_, _, cx| {
        v.update(cx, |v, cx| v.refresh(cx))
    })
    .unwrap();
    wait_until(cx, &o, "the new rows", |_, cx| {
        let v = o.ws.read(cx).tab_view(0).unwrap();
        v.read(cx).finder_matches() == Some(vec![0, 1, 2, 4])
    });
    assert_eq!(current(&o, cx), Some(2));
    v.read_with(cx, |v, _| {
        assert_eq!(v.commit_id(2).map(|id| id.to_string()), Some(dos));
        assert_eq!(v.selected_row(), Some(DetailTarget::Commit(2)));
    });
}

/// A history longer than the first pages, and its root, the oldest row.
fn long() -> (TestRepo, String) {
    let t = TestRepo::new();
    ramal_test_support::generate_history(&t, 400, 7);
    let roots = t.git(&["rev-list", "--max-parents=0", "--all"]);
    let root = roots.lines().next().unwrap().to_string();
    (t, root)
}

#[gpui_kit::test]
fn past_what_is_loaded_it_offers_to_search_the_whole_history(cx: &mut TestAppContext) {
    let (t, root) = long();
    // Small pages, so the history is not all loaded.
    let o = small_pages(cx, &t, 100, 100);
    let v = view(&o, cx);
    wait_for_rows(cx, &o, 3);
    let loaded = v.read_with(cx, |v, _| v.history_len());
    assert!(loaded < 400, "only some pages are loaded ({loaded})");

    // The root, by a prefix of its hash: not among the rows loaded, and
    // nothing loads by itself.
    find(cx, &o, &root[..10]);
    wait_until(cx, &o, "the offer", |w, _| {
        w.try_find("find-search-all").is_some()
    });
    assert_eq!(current(&o, cx), None);
    assert_eq!(v.read_with(cx, |v, _| v.history_len()), loaded);

    act(cx, &o, |w, cx| w.click("find-search-all", cx));
    wait_until(cx, &o, "the root", |_, cx| {
        let v = o.ws.read(cx).tab_view(0).unwrap();
        v.read(cx).finder_current().is_some()
    });
    let row = current(&o, cx).unwrap();
    assert!(row >= loaded);
    v.read_with(cx, |v, _| {
        assert_eq!(v.commit_id(row).map(|id| id.to_string()), Some(root));
        assert_eq!(v.selected_row(), Some(DetailTarget::Commit(row)));
    });
    act(cx, &o, |w, _| {
        assert!(w.try_find("find-search-all").is_none())
    });
}

/// HEAD on `main`, a row under `topic`: rows "topic 2", "topic 1", "main".
fn behind() -> TestRepo {
    let mut t = TestRepo::new();
    t.commit("main");
    t.branch("topic");
    t.checkout("topic");
    t.commit("topic 1");
    t.commit("topic 2");
    t.checkout("main");
    t
}

#[gpui_kit::test]
fn ctrl_h_selects_head_with_its_detail_if_one_was_open(cx: &mut TestAppContext) {
    let t = behind();
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 3);
    let v = view(&o, cx);
    assert_eq!(v.read_with(cx, |v, _| v.head_row()), Some(2));

    press(cx, &o, key("cmd-shift-h", "ctrl-h"));
    wait_until(cx, &o, "HEAD selected", |_, cx| {
        let v = o.ws.read(cx).tab_view(0).unwrap();
        v.read(cx).selected_row() == Some(DetailTarget::Commit(2))
    });
    assert_eq!(v.read_with(cx, |v, _| v.open_detail()), None);
    // Esc takes the selection away.
    press(cx, &o, "escape");
    assert_eq!(v.read_with(cx, |v, _| v.selected_row()), None);

    // With a detail open, HEAD gets the detail.
    act(cx, &o, |w, cx| w.click(("row", 0usize), cx));
    wait_until(cx, &o, "the detail", |_, cx| {
        let v = o.ws.read(cx).tab_view(0).unwrap();
        v.read(cx).open_detail() == Some(DetailTarget::Commit(0))
    });
    press(cx, &o, key("cmd-shift-h", "ctrl-h"));
    wait_until(cx, &o, "the detail of HEAD", |_, cx| {
        let v = o.ws.read(cx).tab_view(0).unwrap();
        v.read(cx).open_detail() == Some(DetailTarget::Commit(2))
    });
}

#[gpui_kit::test]
fn go_to_head_loads_until_it_finds_it(cx: &mut TestAppContext) {
    let (t, root) = long();
    t.git(&["checkout", "-q", &root]);
    let o = small_pages(cx, &t, 100, 100);
    let v = view(&o, cx);
    wait_for_rows(cx, &o, 3);
    assert_eq!(v.read_with(cx, |v, _| v.head_row()), None);

    press(cx, &o, key("cmd-shift-h", "ctrl-h"));
    wait_until(cx, &o, "HEAD selected", |_, cx| {
        let v = o.ws.read(cx).tab_view(0).unwrap();
        let v = v.read(cx);
        v.head_row().is_some() && v.selected_row() == v.head_row().map(DetailTarget::Commit)
    });
}
