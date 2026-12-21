//! The code review in the diff view, in a headless window (PRD 03, stories
//! 1, 2, 6, 7, 9 and 10): the toolbar, the box "Reviewed" that folds, the
//! list in bold with the eye, Alt+R and Alt+↑/↓, and what is marked there
//! showing in the detail and back.

mod support;
use gpui_kit::Modifiers;
use ramal_ui::commands::{Availability, Command, availability};
use ramal_ui::palette::{Heading, sections};
use ramal_ui::{DiffReview, Workspace};
use support::*;

/// Row 0 "second" changes a.txt, b.txt, c.txt and d.txt.
fn four() -> TestRepo {
    let mut t = TestRepo::new();
    for f in ["a", "b", "c", "d"] {
        t.write(&format!("{f}.txt"), "1\n");
    }
    t.commit_all("first");
    for f in ["a", "b", "c", "d"] {
        t.write(&format!("{f}.txt"), "2\n");
    }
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

/// Clicks `target` and waits for the diff view with its patch read.
fn open_diff(cx: &mut TestAppContext, o: &Open, target: &str) {
    let target = id(target);
    act(cx, o, |w, cx| w.click(target, cx));
    let v = view(o, cx);
    wait_until(cx, o, "the diff view", move |w, cx| {
        w.try_find("diff-view").is_some() && v.read(cx).diff().is_some_and(|d| d.read(cx).loaded())
    });
}

fn shown(o: &Open, cx: &mut TestAppContext) -> DiffReview {
    view(o, cx).read_with(cx, |v, cx| v.diff().unwrap().read(cx).review().clone())
}

fn last_viewed(o: &Open, cx: &mut TestAppContext) -> Option<String> {
    match shown(o, cx) {
        DiffReview::Active(r) => r.last_viewed,
        other => panic!("no review in the diff view: {other:?}"),
    }
}

fn collapsed(o: &Open, cx: &mut TestAppContext, path: &str) -> bool {
    view(o, cx).read_with(cx, |v, cx| {
        v.diff().unwrap().read(cx).is_collapsed(path, cx)
    })
}

fn pending(o: &Open, cx: &mut TestAppContext) -> Option<Vec<String>> {
    view(o, cx).read_with(cx, |v, _| v.pending_files())
}

fn progress(o: &Open, cx: &mut TestAppContext) -> Option<(usize, usize)> {
    view(o, cx).read_with(cx, |v, _| v.review_progress())
}

fn press(cx: &mut TestAppContext, o: &Open, key: &str) {
    act(cx, o, |w, cx| w.press(key, cx));
}

fn availability_now(o: &Open, cx: &mut TestAppContext, c: Command) -> Availability {
    o.ws.read_with(cx, |ws: &Workspace, cx| {
        availability(c, &ws.command_facts(cx))
    })
}

#[gpui_kit::test]
fn the_toolbar_starts_it_and_the_list_and_the_box_mark(cx: &mut TestAppContext) {
    let t = four();
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 2);
    detail(cx, &o, 0, "a.txt");
    // Without a review a click only opens it.
    open_diff(cx, &o, "file:a.txt");
    assert_eq!(shown(&o, cx), DiffReview::Startable);
    act(cx, &o, |w, _| {
        assert!(w.try_find("diff-review-start").is_some());
        assert!(w.try_find("reviewed:a.txt").is_none(), "no box yet");
    });

    act(cx, &o, |w, cx| w.click("diff-review-start", cx));
    wait_until(cx, &o, "the progress", |w, _| {
        w.try_find("diff-review-progress").is_some()
    });
    assert_eq!(progress(&o, cx), Some((0, 4)));
    assert_eq!(
        pending(&o, cx).unwrap(),
        ["a.txt", "b.txt", "c.txt", "d.txt"]
    );

    // A click in the list reviews it and selects it, with the eye.
    act(cx, &o, |w, cx| w.click("diff-list:b.txt", cx));
    assert_eq!(pending(&o, cx).unwrap(), ["a.txt", "c.txt", "d.txt"]);
    assert_eq!(last_viewed(&o, cx).as_deref(), Some("b.txt"));
    act(cx, &o, |w, _| {
        assert!(w.try_find("diff-viewed:b.txt").is_some())
    });
    assert!(!collapsed(&o, cx, "b.txt"), "a click does not fold");

    // The box marks and folds; unticked, it unmarks and unfolds.
    wait_until(cx, &o, "the box of c.txt", |w, _| {
        w.try_find("reviewed:c.txt").is_some()
    });
    act(cx, &o, |w, cx| w.click("reviewed:c.txt", cx));
    assert_eq!(pending(&o, cx).unwrap(), ["a.txt", "d.txt"]);
    assert!(collapsed(&o, cx, "c.txt"));
    assert_eq!(progress(&o, cx), Some((2, 4)));
    act(cx, &o, |w, cx| w.click("reviewed:c.txt", cx));
    assert_eq!(pending(&o, cx).unwrap(), ["a.txt", "c.txt", "d.txt"]);
    assert!(!collapsed(&o, cx, "c.txt"));

    // Back in the detail it shows the same, with the eye on the last box
    // used.
    press(cx, &o, "escape");
    wait_until(cx, &o, "the detail again", |w, _| {
        w.try_find("diff-view").is_none() && w.try_find("review-progress").is_some()
    });
    assert_eq!(progress(&o, cx), Some((1, 4)));
    act(cx, &o, |w, _| assert!(w.try_find("viewed:c.txt").is_some()));

    // And what the detail marks shows in the diff view: the reviewed ones
    // start folded, but not the one it opens on.
    pick(cx, &o, "file:d.txt", "Mark as Reviewed");
    open_diff(cx, &o, "file:a.txt");
    assert_eq!(pending(&o, cx).unwrap(), ["c.txt"]);
    assert!(collapsed(&o, cx, "b.txt"));
    assert!(collapsed(&o, cx, "d.txt"));
    assert!(!collapsed(&o, cx, "a.txt"), "the one clicked");
    assert!(!collapsed(&o, cx, "c.txt"));

    // End, from the toolbar.
    act(cx, &o, |w, cx| w.click("diff-review-end", cx));
    assert_eq!(shown(&o, cx), DiffReview::Startable);
    assert_eq!(pending(&o, cx), None);
}

#[gpui_kit::test]
fn alt_r_and_alt_arrows_walk_the_pending_files(cx: &mut TestAppContext) {
    let t = four();
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 2);
    detail(cx, &o, 0, "a.txt");
    act(cx, &o, |w, cx| w.click("review-start", cx));
    // The click reviews b.txt and opens the diff view on it.
    open_diff(cx, &o, "file:b.txt");
    assert_eq!(pending(&o, cx).unwrap(), ["a.txt", "c.txt", "d.txt"]);
    assert_eq!(last_viewed(&o, cx).as_deref(), Some("b.txt"));
    assert_eq!(
        availability_now(&o, cx, Command::NextPendingFile),
        Availability::Available
    );

    // Alt+↓ and Alt+↑ select without marking, round the end.
    for (key, file) in [
        ("alt-down", "c.txt"),
        ("alt-down", "d.txt"),
        ("alt-down", "a.txt"),
        ("alt-up", "d.txt"),
    ] {
        press(cx, &o, key);
        assert_eq!(last_viewed(&o, cx).as_deref(), Some(file), "{key}");
    }
    assert_eq!(pending(&o, cx).unwrap(), ["a.txt", "c.txt", "d.txt"]);
    act(cx, &o, |w, _| {
        assert!(w.try_find("diff-viewed:d.txt").is_some())
    });

    // Alt+R marks and folds it, and goes to the next pending one.
    press(cx, &o, "alt-r");
    assert_eq!(pending(&o, cx).unwrap(), ["a.txt", "c.txt"]);
    assert!(collapsed(&o, cx, "d.txt"));
    assert_eq!(last_viewed(&o, cx).as_deref(), Some("a.txt"));

    // On a reviewed one, Alt+R unmarks and unfolds it, and stays.
    act(cx, &o, |w, cx| w.click("diff-list:d.txt", cx));
    assert!(collapsed(&o, cx, "d.txt"));
    press(cx, &o, "alt-r");
    assert_eq!(pending(&o, cx).unwrap(), ["a.txt", "c.txt", "d.txt"]);
    assert!(!collapsed(&o, cx, "d.txt"));
    assert_eq!(last_viewed(&o, cx).as_deref(), Some("d.txt"));

    // To the end: d, then a, then c; the last one finishes it, with its
    // note.
    press(cx, &o, "alt-r");
    assert_eq!(last_viewed(&o, cx).as_deref(), Some("a.txt"));
    press(cx, &o, "alt-r");
    assert_eq!(last_viewed(&o, cx).as_deref(), Some("c.txt"));
    press(cx, &o, "alt-r");
    wait_until(cx, &o, "Review finished", |w, _| {
        w.try_find("review-done").is_some()
    });
    assert_eq!(shown(&o, cx), DiffReview::Startable);
    // Without a review the keys do nothing.
    press(cx, &o, "alt-down");
    assert_eq!(
        availability_now(&o, cx, Command::ToggleReviewedAndNext),
        Availability::NotApplicable
    );
}

#[gpui_kit::test]
fn the_palette_starts_and_ends_it_in_the_diff_view(cx: &mut TestAppContext) {
    let t = four();
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 2);
    detail(cx, &o, 0, "a.txt");
    open_diff(cx, &o, "file:c.txt");
    let facts = o.ws.read_with(cx, |ws, cx| ws.command_facts(cx));
    let review = sections(&facts, &[])
        .into_iter()
        .find(|s| s.heading == Heading::Group(ramal_ui::commands::Group::Review))
        .expect("the group Review");
    let listed: Vec<Command> = review.rows.iter().map(|r| r.command).collect();
    // Resume, End One and End All (slice 3) stay listed, dimmed without reviews.
    assert_eq!(
        listed,
        [
            Command::StartReview,
            Command::ResumeReview,
            Command::EndReviewFrom,
            Command::EndAllReviews
        ]
    );

    act(cx, &o, |w, cx| {
        w.dispatch_action(Command::StartReview.action(), cx)
    });
    assert_eq!(progress(&o, cx), Some((0, 4)));
    assert!(matches!(shown(&o, cx), DiffReview::Active(_)));
    act(cx, &o, |w, cx| {
        w.dispatch_action(Command::EndReview.action(), cx)
    });
    assert_eq!(shown(&o, cx), DiffReview::Startable);
}

#[gpui_kit::test]
fn there_is_no_review_of_the_uncommitted_changes_nor_against_the_working_tree(
    cx: &mut TestAppContext,
) {
    let t = four();
    t.write("a.txt", "working\n");
    let o = open(cx, t.path());
    wait_until(cx, &o, "the uncommitted row", |w, _| {
        w.try_find("uncommitted").is_some()
    });
    act(cx, &o, |w, cx| w.click("uncommitted", cx));
    wait_until(cx, &o, "the files", |w, _| {
        w.try_find("file:a.txt").is_some()
    });
    open_diff(cx, &o, "file:a.txt");
    assert_eq!(shown(&o, cx), DiffReview::None);
    act(cx, &o, |w, _| assert!(w.try_find("diff-review").is_none()));
    assert_eq!(
        availability_now(&o, cx, Command::StartReview),
        Availability::NotApplicable
    );
    press(cx, &o, "alt-down");
    press(cx, &o, "escape");

    // Diff with Working File of a commit under review: not its review.
    let v = view(&o, cx);
    let row = v.read_with(cx, |v, _| {
        (0..v.history_len())
            .find(|&r| v.commit_id(r).is_some())
            .unwrap()
    });
    detail(cx, &o, row, "b.txt");
    act(cx, &o, |w, cx| w.click("review-start", cx));
    pick(cx, &o, "file:a.txt", "Diff with Working File");
    let v = view(&o, cx);
    wait_until(cx, &o, "the diff view", move |w, cx| {
        w.try_find("diff-view").is_some() && v.read(cx).diff().is_some_and(|d| d.read(cx).loaded())
    });
    assert_eq!(shown(&o, cx), DiffReview::None);
    for c in [Command::EndReview, Command::NextPendingFile] {
        assert_eq!(availability_now(&o, cx, c), Availability::NotApplicable);
    }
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
fn a_comparison_is_reviewed_in_its_diff_view(cx: &mut TestAppContext) {
    let t = four();
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 2);
    detail(cx, &o, 1, "a.txt");
    secondary_click(cx, &o, ("row", 0usize));
    wait_until(cx, &o, "the comparison", |w, _| {
        w.try_find("compare:file:a.txt").is_some()
    });
    open_diff(cx, &o, "compare:file:a.txt");
    act(cx, &o, |w, cx| w.click("diff-review-start", cx));
    act(cx, &o, |w, cx| w.click("diff-list:c.txt", cx));
    assert_eq!(progress(&o, cx), Some((1, 4)));
    assert_eq!(last_viewed(&o, cx).as_deref(), Some("c.txt"));
}
