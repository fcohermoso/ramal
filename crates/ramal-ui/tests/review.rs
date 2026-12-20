//! The code review in the detail and the comparison, in a headless window
//! (PRD 03, stories 1-6, 8, 9 and 16): "Start Review" over the files, the
//! files that mark it, the end with Undo, a comparison seen both ways and
//! what `state.json` keeps.

mod support;
use gpui_kit::Modifiers;
use ramal_core::review::{Review, ReviewId};
use ramal_core::state::AppState;
use ramal_git::ObjectId;
use support::*;

/// Rows: 0 "second" changes a.txt and adds dir/c.txt; 1 "first" adds
/// a.txt and b.txt.
fn two() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("a.txt", "1\n");
    t.write("b.txt", "b\n");
    t.commit_all("first");
    t.write("a.txt", "2\n");
    t.write("dir/c.txt", "c\n");
    t.commit_all("second");
    t
}

fn wait_for_rows(cx: &mut TestAppContext, o: &Open, rows: usize) {
    wait_until(cx, o, "the rows", move |w, _| {
        w.try_find(("row", rows - 1)).is_some()
    });
}

/// Opens the detail of `row` and waits for `file` in it.
fn detail(cx: &mut TestAppContext, o: &Open, row: usize, file: &str) {
    act(cx, o, |w, cx| w.click(("row", row), cx));
    let file = id(format!("file:{file}"));
    wait_until(cx, o, "the files of the detail", move |w, _| {
        w.try_find(file.clone()).is_some()
    });
}

fn pending(cx: &mut TestAppContext, o: &Open) -> Option<Vec<String>> {
    view(o, cx).read_with(cx, |v, _| v.pending_files())
}

fn progress(cx: &mut TestAppContext, o: &Open) -> (usize, usize) {
    wait_until(cx, o, "the progress", |w, _| {
        w.try_find("review-progress").is_some()
    });
    view(o, cx)
        .read_with(cx, |v, _| v.review_progress())
        .unwrap()
}

fn start(cx: &mut TestAppContext, o: &Open) {
    wait_until(cx, o, "Start Review", |w, _| {
        w.try_find("review-start").is_some()
    });
    act(cx, o, |w, cx| w.click("review-start", cx));
}

/// The reviews `state.json` keeps for the repo of `t`.
fn saved(o: &Open, t: &TestRepo) -> Vec<Review> {
    o.store
        .load()
        .repo(t.path())
        .map(|r| r.reviews.values().cloned().collect())
        .unwrap_or_default()
}

/// Back from the diff view to the detail.
fn close_diff(cx: &mut TestAppContext, o: &Open) {
    wait_until(cx, o, "the diff view", |w, _| {
        w.try_find("diff-view").is_some()
    });
    act(cx, o, |w, cx| w.press("escape", cx));
    wait_until(cx, o, "the detail again", |w, _| {
        w.try_find("diff-view").is_none() && w.try_find("review-line").is_some()
    });
}

#[gpui_kit::test]
fn start_review_leaves_every_file_pending_and_a_click_reviews_one(cx: &mut TestAppContext) {
    let t = two();
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 2);
    detail(cx, &o, 0, "dir/c.txt");
    assert_eq!(pending(cx, &o), None);

    start(cx, &o);
    assert_eq!(
        pending(cx, &o).unwrap(),
        ["a.txt", "dir/c.txt"],
        "every file pending"
    );
    assert_eq!(progress(cx, &o), (0, 2));
    assert_eq!(saved(&o, &t).len(), 1, "state.json keeps it");

    // A click opens the diff view and reviews it, with the eye on it.
    act(cx, &o, |w, cx| w.click("file:dir/c.txt", cx));
    close_diff(cx, &o);
    assert_eq!(pending(cx, &o).unwrap(), ["a.txt"]);
    assert_eq!(progress(cx, &o), (1, 2));
    act(cx, &o, |w, _| {
        assert!(w.try_find("viewed:dir/c.txt").is_some());
        assert!(w.try_find("viewed:a.txt").is_none());
    });
    let r = &saved(&o, &t)[0];
    assert!(r.is_reviewed("dir/c.txt"));
    assert_eq!(r.last_viewed.as_deref(), Some("dir/c.txt"));

    // It stays when the detail closes and opens again.
    act(cx, &o, |w, cx| w.click(("row", 0usize), cx));
    wait_until(cx, &o, "the detail closed", |w, _| {
        w.try_find("review-line").is_none()
    });
    detail(cx, &o, 1, "b.txt");
    start(cx, &o);
    assert_eq!(saved(&o, &t).len(), 2, "one per commit");
    detail(cx, &o, 0, "a.txt");
    assert_eq!(progress(cx, &o), (1, 2));

    // End: no review, Start Review again.
    act(cx, &o, |w, cx| w.click("review-end", cx));
    assert_eq!(pending(cx, &o), None);
    act(cx, &o, |w, _| assert!(w.try_find("review-start").is_some()));
    assert_eq!(saved(&o, &t).len(), 1);
}

#[gpui_kit::test]
fn there_is_no_review_of_the_uncommitted_changes(cx: &mut TestAppContext) {
    let t = two();
    t.write("a.txt", "working\n");
    let o = open(cx, t.path());
    wait_until(cx, &o, "the uncommitted row", |w, _| {
        w.try_find("uncommitted").is_some()
    });
    act(cx, &o, |w, cx| w.click("uncommitted", cx));
    wait_until(cx, &o, "the files", |w, _| {
        w.try_find("file:a.txt").is_some()
    });
    act(cx, &o, |w, _| {
        assert!(w.try_find("review-line").is_none());
        assert!(w.try_find("review-start").is_none());
    });
}

#[gpui_kit::test]
fn the_menu_marks_views_and_unmarks(cx: &mut TestAppContext) {
    let t = two();
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 2);
    detail(cx, &o, 0, "a.txt");
    let marks = ["Mark as Reviewed", "Mark as Not Reviewed"];
    // Not without a review.
    assert!(menu_labels(cx, &o, "file:a.txt", &marks).is_empty());

    start(cx, &o);
    assert_eq!(
        menu_labels(cx, &o, "file:a.txt", &marks),
        ["Mark as Reviewed"]
    );
    pick(cx, &o, "file:a.txt", "Mark as Reviewed");
    assert_eq!(pending(cx, &o).unwrap(), ["dir/c.txt"]);
    assert_eq!(
        menu_labels(cx, &o, "file:a.txt", &marks),
        ["Mark as Not Reviewed"]
    );
    pick(cx, &o, "file:a.txt", "Mark as Not Reviewed");
    assert_eq!(pending(cx, &o).unwrap(), ["a.txt", "dir/c.txt"]);

    // Diff with Working File only makes it the last viewed.
    pick(cx, &o, "file:dir/c.txt", "Diff with Working File");
    close_diff(cx, &o);
    assert_eq!(pending(cx, &o).unwrap(), ["a.txt", "dir/c.txt"]);
    let last = view(&o, cx).read_with(cx, |v, _| {
        v.current_review().and_then(|r| r.last_viewed.clone())
    });
    assert_eq!(last.as_deref(), Some("dir/c.txt"));

    // View File at this Revision reviews it.
    pick(cx, &o, "file:a.txt", "View File at this Revision");
    wait_until(cx, &o, "the file view", |w, _| {
        w.try_find("file-view").is_some()
    });
    assert_eq!(pending(cx, &o).unwrap(), ["dir/c.txt"]);
}

#[gpui_kit::test]
fn the_last_file_ends_the_review_with_undo_for_a_while(cx: &mut TestAppContext) {
    let t = two();
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 2);
    detail(cx, &o, 0, "a.txt");
    start(cx, &o);
    pick(cx, &o, "file:a.txt", "Mark as Reviewed");
    pick(cx, &o, "file:dir/c.txt", "Mark as Reviewed");
    wait_until(cx, &o, "Review finished", |w, _| {
        w.try_find("review-done").is_some()
    });
    act(cx, &o, |w, _| {
        assert!(w.try_find("review-start").is_some(), "no review now");
    });
    assert_eq!(pending(cx, &o), None);
    assert!(saved(&o, &t).is_empty());

    // Undo: as it was before the last mark, once the note has slid in.
    cx.executor().advance_clock(Duration::from_secs(1));
    act(cx, &o, |w, cx| w.click("review-undo", cx));
    assert_eq!(pending(cx, &o).unwrap(), ["dir/c.txt"]);
    assert_eq!(saved(&o, &t).len(), 1);
    note_gone(cx, &o);

    // Without Undo, the note goes by itself after 8 s.
    pick(cx, &o, "file:dir/c.txt", "Mark as Reviewed");
    wait_until(cx, &o, "Review finished", |w, _| {
        w.try_find("review-done").is_some()
    });
    cx.executor().advance_clock(Duration::from_secs(9));
    note_gone(cx, &o);
    assert_eq!(pending(cx, &o), None);
}

/// Waits for "Review finished" to slide out.
fn note_gone(cx: &mut TestAppContext, o: &Open) {
    // Its slide-out runs on the clock.
    for _ in 0..50 {
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
        let gone = cx
            .update_window(o.window.into(), |_, w, cx| {
                w.render_frame(cx);
                w.try_find("review-done").is_none()
            })
            .unwrap();
        if gone {
            return;
        }
    }
    panic!("Review finished is still there");
}

/// Ctrl+click (Cmd on macOS) on an element.
fn secondary_click(cx: &mut TestAppContext, o: &Open, target: impl Into<gpui_kit::ElementId>) {
    let target = target.into();
    let modifiers = if cfg!(target_os = "macos") {
        Modifiers::command()
    } else {
        Modifiers::control()
    };
    act(cx, o, |w, cx| {
        let position = w.find(target).bounds().center();
        w.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position,
                modifiers,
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
                modifiers,
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
        w.dispatch_event(
            gpui_kit::ModifiersChangedEvent {
                modifiers: Modifiers::default(),
                capslock: Default::default(),
            }
            .to_platform_input(),
            cx,
        );
    });
}

#[gpui_kit::test]
fn a_comparison_is_one_review_both_ways_with_its_renames(cx: &mut TestAppContext) {
    let mut t = TestRepo::new();
    let text = "one\ntwo\nthree\nfour\nfive\nsix\n";
    t.write("a.txt", "1\n");
    t.write("old.txt", text);
    t.commit_all("first");
    t.git(&["mv", "old.txt", "new.txt"]);
    t.write("a.txt", "2\n");
    t.commit_all("second");

    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 2);
    detail(cx, &o, 1, "a.txt");
    secondary_click(cx, &o, ("row", 0usize));
    wait_until(cx, &o, "the comparison", |w, _| {
        w.try_find("compare:file:new.txt").is_some()
    });
    start(cx, &o);
    pick(cx, &o, "compare:file:new.txt", "Mark as Reviewed");
    assert_eq!(pending(cx, &o).unwrap(), ["a.txt"]);

    // ⇄: the same review; the rename goes by its other name.
    act(cx, &o, |w, cx| w.click("compare-swap", cx));
    wait_until(cx, &o, "the comparison swapped", |w, _| {
        w.try_find("compare:file:old.txt").is_some()
    });
    assert_eq!(pending(cx, &o).unwrap(), ["a.txt"]);
    assert_eq!(progress(cx, &o), (1, 2));
    assert_eq!(
        menu_labels(
            cx,
            &o,
            "compare:file:old.txt",
            &["Mark as Reviewed", "Mark as Not Reviewed"]
        ),
        ["Mark as Not Reviewed"]
    );
    let r = saved(&o, &t);
    assert_eq!(r.len(), 1);
    assert!(r[0].is_reviewed("new.txt"));
    assert!(matches!(r[0].id, ReviewId::Compare { .. }));

    // Back to the detail: the commit has no review of its own.
    act(cx, &o, |w, cx| w.click("compare-close", cx));
    wait_until(cx, &o, "the detail", |w, _| {
        w.try_find("review-start").is_some()
    });
}

#[gpui_kit::test]
fn a_review_saved_before_shows_when_ramal_opens_again(cx: &mut TestAppContext) {
    let t = two();
    let head = t.git(&["rev-parse", "HEAD"]).trim().to_string();
    let hash = ObjectId::from_hex(head.as_bytes()).unwrap();
    let files = ["a.txt".to_string(), "dir/c.txt".to_string()];
    let mut r = Review::start(
        ReviewId::Commit(hash),
        &files,
        vec!["second".into()],
        ramal_core::review::now(),
    );
    r.mark("a.txt", r.last_active);
    // One that expired goes at startup.
    let gone = Review::start(ReviewId::Commit(ObjectId::default()), &files, vec![], 0);
    let dir = tempfile::tempdir().unwrap();
    let store = StateFile::at(dir.path().join("state.json"));
    let mut state = AppState::default();
    let repo = state.repo_mut(t.path());
    repo.reviews.insert(r.key(), r);
    repo.reviews.insert(gone.key(), gone);
    store.save(&state).unwrap();

    let o = open_with(cx, t.path(), store, dir);
    wait_for_rows(cx, &o, 2);
    assert_eq!(saved(&o, &t).len(), 1, "the old one is purged");
    detail(cx, &o, 0, "a.txt");
    assert_eq!(progress(cx, &o), (1, 2));
    assert_eq!(pending(cx, &o).unwrap(), ["dir/c.txt"]);
    act(cx, &o, |w, _| assert!(w.try_find("viewed:a.txt").is_some()));
}

#[gpui_kit::test]
fn a_stash_is_reviewed_with_its_untracked_files(cx: &mut TestAppContext) {
    let mut t = TestRepo::new();
    t.write("a.txt", "a\n");
    t.commit_all("first");
    t.write("a.txt", "a\nmore\n");
    t.write("new.txt", "new\n");
    let hash = t.stash("work", true);
    let o = open(cx, t.path());
    let v = view(&o, cx);
    let mut row = None;
    wait_until(cx, &o, "the stash row", |w, cx| {
        let v = v.read(cx);
        row =
            (0..v.history_len()).find(|&r| v.commit_id(r).is_some_and(|id| id.to_string() == hash));
        row.is_some_and(|r| w.try_find(("row", r)).is_some())
    });
    act(cx, &o, |w, cx| w.click(("row", row.unwrap()), cx));
    wait_until(cx, &o, "the untracked group", |w, _| {
        w.try_find("untracked:file:new.txt").is_some()
    });
    start(cx, &o);
    assert_eq!(pending(cx, &o).unwrap(), ["a.txt", "new.txt"]);
    pick(cx, &o, "untracked:file:new.txt", "Mark as Reviewed");
    assert_eq!(pending(cx, &o).unwrap(), ["a.txt"]);
    let r = saved(&o, &t);
    assert!(matches!(r[0].id, ReviewId::Commit(id) if id.to_string() == hash));
}
