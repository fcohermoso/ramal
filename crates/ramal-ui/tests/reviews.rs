//! Several code reviews at once, in a headless window (PRD 03, stories
//! 11-15): "Resume a Review…" from the palette, also of a commit the graph
//! does not have or that no longer exists, "End a Review…", "End All
//! Reviews" and the icon of the graph.

mod support;
use ramal_core::review::{Review, ReviewId};
use ramal_core::state::AppState;
use ramal_git::ObjectId;
use ramal_ui::commands::Command;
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

fn oid(hex: &str) -> ObjectId {
    ObjectId::from_hex(hex.trim().as_bytes()).unwrap()
}

/// A review of `id` over `files`, with `reviewed` marked.
fn review(id: ReviewId, files: &[&str], reviewed: &[&str]) -> Review {
    let files: Vec<String> = files.iter().map(|f| f.to_string()).collect();
    let mut r = Review::start(id, &files, vec!["subject".into()], 1_000);
    for f in reviewed {
        r.mark(f, 1_000);
    }
    // Recent enough not to be purged at startup.
    r.touch(ramal_core::review::now());
    r
}

/// Opens `t` with `reviews` already in `state.json`.
fn open_with_reviews(cx: &mut TestAppContext, t: &TestRepo, reviews: &[Review]) -> Open {
    let dir = tempfile::tempdir().unwrap();
    let store = StateFile::at(dir.path().join("state.json"));
    let mut state = AppState::default();
    let repo = state.repo_mut(t.path());
    for r in reviews {
        repo.reviews.insert(r.key(), r.clone());
    }
    store.save(&state).unwrap();
    open_with(cx, t.path(), store, dir)
}

fn wait_for_rows(cx: &mut TestAppContext, o: &Open, rows: usize) {
    wait_until(cx, o, "the rows", move |w, _| {
        w.try_find(("row", rows - 1)).is_some()
    });
}

/// The reviews `state.json` keeps for the repo of `t`.
fn saved(o: &Open, t: &TestRepo) -> Vec<Review> {
    o.store
        .load()
        .repo(t.path())
        .map(|r| r.reviews.values().cloned().collect())
        .unwrap_or_default()
}

/// Launches a command as the palette or a shortcut would.
fn run(cx: &mut TestAppContext, o: &Open, c: Command) {
    act(cx, o, |w, cx| w.dispatch_action(c.action(), cx));
}

/// Picks the review of `key` in the second step of the palette.
fn choose(cx: &mut TestAppContext, o: &Open, key: &str) {
    let item = id(format!("palette-review:{key}"));
    let wanted = item.clone();
    wait_until(cx, o, "the review in the palette", move |w, _| {
        w.try_find(wanted.clone()).is_some()
    });
    act(cx, o, |w, cx| w.click(item, cx));
}

/// Waits for the diff view with its patch read.
fn wait_for_diff(cx: &mut TestAppContext, o: &Open) {
    let v = view(o, cx);
    wait_until(cx, o, "the diff view", move |w, cx| {
        w.try_find("diff-view").is_some() && v.read(cx).diff().is_some_and(|d| d.read(cx).loaded())
    });
}

fn lines(n: usize, tag: &str) -> String {
    (0..n).map(|i| format!("{tag} {i}\n")).collect()
}

/// Rows: 0 "second" changes a.txt and z.txt, long, and m.txt, short;
/// 1 "first" adds them. The diff scrolls to any of them.
fn long() -> TestRepo {
    let mut t = TestRepo::new();
    t.git(&["config", "diff.tool", ""]);
    t.write("a.txt", lines(200, "a"));
    t.write("m.txt", "m\n");
    t.write("z.txt", lines(200, "z"));
    t.commit_all("first");
    t.write("a.txt", lines(200, "A"));
    t.write("m.txt", "m changed\n");
    t.write("z.txt", lines(200, "Z"));
    t.commit_all("second");
    t
}

const LONG: [&str; 3] = ["a.txt", "m.txt", "z.txt"];

/// The file at the top of the diff view, once it is laid out.
fn top_file(cx: &mut TestAppContext, o: &Open) -> Option<String> {
    let v = view(o, cx);
    let mut top = None;
    wait_until(cx, o, "a laid out diff", |_, cx| {
        top = v
            .read(cx)
            .diff()
            .cloned()
            .and_then(|d| d.read(cx).top_file(cx));
        top.is_some()
    });
    top
}

#[gpui_kit::test]
fn the_graph_marks_commits_and_stashes_with_a_review_of_their_own(cx: &mut TestAppContext) {
    let mut t = two();
    let head = oid(&t.rev_parse("HEAD"));
    let first = oid(&t.rev_parse("HEAD~1"));
    t.write("a.txt", "stashed\n");
    let stash = oid(&t.stash("work", false));
    let o = open_with_reviews(
        cx,
        &t,
        &[
            review(ReviewId::Commit(head), &["a.txt", "dir/c.txt"], &["a.txt"]),
            review(ReviewId::Commit(stash), &["a.txt"], &[]),
            // A comparison puts no icon on either end (story 14).
            review(
                ReviewId::Compare {
                    from: first,
                    to: head,
                },
                &["a.txt"],
                &[],
            ),
        ],
    );
    let v = view(&o, cx);
    let mut rows = (None, None, None);
    wait_until(cx, &o, "the rows", |w, cx| {
        let v = v.read(cx);
        let row = |id: ObjectId| (0..v.history_len()).find(|&r| v.commit_id(r) == Some(id));
        rows = (row(head), row(stash), row(first));
        w.try_find(("row", v.history_len().saturating_sub(1)))
            .is_some()
            && rows.0.is_some()
            && rows.1.is_some()
            && rows.2.is_some()
    });
    let (head_row, stash_row, first_row) = (rows.0.unwrap(), rows.1.unwrap(), rows.2.unwrap());
    act(cx, &o, |w, _| {
        assert!(w.try_find(("review-icon", head_row)).is_some());
        assert!(w.try_find(("review-icon", stash_row)).is_some());
        assert!(w.try_find(("review-icon", first_row)).is_none());
    });

    // Ending it from the palette takes its icon away at once (story 15).
    run(cx, &o, Command::EndReviewFrom);
    choose(cx, &o, &head.to_string());
    wait_until(cx, &o, "the icon gone", move |w, _| {
        w.try_find(("review-icon", head_row)).is_none()
    });
    act(cx, &o, |w, _| {
        assert!(w.try_find(("review-icon", stash_row)).is_some());
    });
    assert_eq!(saved(&o, &t).len(), 2);
}

#[gpui_kit::test]
fn resume_opens_the_first_pending_file_and_the_detail_under_it(cx: &mut TestAppContext) {
    let t = long();
    let head = oid(&t.rev_parse("HEAD"));
    let o = open_with_reviews(cx, &t, &[review(ReviewId::Commit(head), &LONG, &["a.txt"])]);
    wait_for_rows(cx, &o, 2);

    run(cx, &o, Command::ResumeReview);
    choose(cx, &o, &head.to_string());
    wait_for_diff(cx, &o);
    assert_eq!(top_file(cx, &o).as_deref(), Some("m.txt"));

    // Under it, the detail of the commit, with the review (story 15).
    act(cx, &o, |w, cx| w.press("escape", cx));
    wait_until(cx, &o, "the detail with the review", |w, _| {
        w.try_find("diff-view").is_none() && w.try_find("review-progress").is_some()
    });
    let pending = view(&o, cx).read_with(cx, |v, _| v.pending_files());
    assert_eq!(pending.unwrap(), ["m.txt", "z.txt"]);
}

#[gpui_kit::test]
fn resume_opens_a_commit_the_graph_does_not_have(cx: &mut TestAppContext) {
    let mut t = long();
    // A commit no branch reaches any more: still in the repo, not in the
    // graph.
    t.write("a.txt", lines(200, "lost a"));
    t.write("m.txt", "lost\n");
    t.write("z.txt", lines(200, "lost z"));
    t.commit_all("lost");
    let lost = oid(&t.rev_parse("HEAD"));
    t.git(&["reset", "--hard", "HEAD~1"]);

    let o = open_with_reviews(cx, &t, &[review(ReviewId::Commit(lost), &LONG, &["a.txt"])]);
    wait_for_rows(cx, &o, 2);
    let v = view(&o, cx);
    assert!(
        v.read_with(cx, |v, _| (0..v.history_len())
            .all(|r| v.commit_id(r) != Some(lost))),
        "not in the graph"
    );

    run(cx, &o, Command::ResumeReview);
    choose(cx, &o, &lost.to_string());
    wait_for_diff(cx, &o);
    assert_eq!(top_file(cx, &o).as_deref(), Some("m.txt"));
    // No detail under it: nothing marks another review.
    assert_eq!(v.read_with(cx, |v, _| v.open_detail()), None);
    // Resuming counts as activity.
    let r = &saved(&o, &t)[0];
    assert!(r.last_active > 1_000);
}

#[gpui_kit::test]
fn a_review_whose_commit_is_gone_offers_to_end_it(cx: &mut TestAppContext) {
    let t = two();
    let gone = oid(&"0123456789".repeat(4));
    let key = ReviewId::Commit(gone).key();
    let o = open_with_reviews(cx, &t, &[review(ReviewId::Commit(gone), &["x"], &[])]);
    wait_for_rows(cx, &o, 2);

    // Cancel keeps it.
    run(cx, &o, Command::ResumeReview);
    choose(cx, &o, &key);
    wait_until(cx, &o, "the dialog", |w, _| {
        w.try_find("review-gone").is_some()
    });
    act(cx, &o, |w, cx| w.click("review-gone-cancel", cx));
    wait_until(cx, &o, "the dialog closed", |w, _| {
        w.try_find("review-gone").is_none()
    });
    assert_eq!(saved(&o, &t).len(), 1);

    // End It ends it.
    run(cx, &o, Command::ResumeReview);
    choose(cx, &o, &key);
    wait_until(cx, &o, "the dialog", |w, _| {
        w.try_find("review-gone").is_some()
    });
    act(cx, &o, |w, cx| w.click("review-gone-end", cx));
    wait_until(cx, &o, "the review ended", |w, _| {
        w.try_find("review-gone").is_none()
    });
    assert!(saved(&o, &t).is_empty());
}

#[gpui_kit::test]
fn end_all_asks_and_the_open_detail_sees_it(cx: &mut TestAppContext) {
    let t = two();
    let head = oid(&t.rev_parse("HEAD"));
    let first = oid(&t.rev_parse("HEAD~1"));
    let o = open_with_reviews(
        cx,
        &t,
        &[
            review(ReviewId::Commit(head), &["a.txt", "dir/c.txt"], &[]),
            review(ReviewId::Commit(first), &["a.txt", "b.txt"], &[]),
        ],
    );
    wait_for_rows(cx, &o, 2);
    act(cx, &o, |w, cx| w.click(("row", 0usize), cx));
    wait_until(cx, &o, "the detail with its review", |w, _| {
        w.try_find("review-progress").is_some()
    });

    // Cancel: nothing ends.
    run(cx, &o, Command::EndAllReviews);
    wait_until(cx, &o, "the question", |w, _| {
        w.try_find("review-end-all-ask").is_some()
    });
    act(cx, &o, |w, cx| w.click("review-end-all-cancel", cx));
    wait_until(cx, &o, "the question closed", |w, _| {
        w.try_find("review-end-all-ask").is_none()
    });
    assert_eq!(saved(&o, &t).len(), 2);

    run(cx, &o, Command::EndAllReviews);
    wait_until(cx, &o, "the question", |w, _| {
        w.try_find("review-end-all-ask").is_some()
    });
    act(cx, &o, |w, cx| w.click("review-end-all-ok", cx));
    // The detail open shows it at once (story 15).
    wait_until(cx, &o, "Start Review again", |w, _| {
        w.try_find("review-start").is_some() && w.try_find("review-end-all-ask").is_none()
    });
    assert!(saved(&o, &t).is_empty());

    // Without reviews the three wait, with the reason.
    run(cx, &o, Command::EndAllReviews);
    wait_until(cx, &o, "the reason", |w, _| {
        w.try_find("command-blocked").is_some()
    });
    act(cx, &o, |w, _| {
        assert!(w.try_find("review-end-all-ask").is_none());
    });
}

#[gpui_kit::test]
fn resume_opens_a_comparison_and_a_stash_with_its_untracked_files(cx: &mut TestAppContext) {
    let mut t = two();
    let head = oid(&t.rev_parse("HEAD"));
    let first = oid(&t.rev_parse("HEAD~1"));
    t.write("a.txt", "stashed\n");
    t.write("new.txt", "new\n");
    let stash = oid(&t.stash("work", true));
    let compare = ReviewId::Compare {
        from: first,
        to: head,
    };
    let o = open_with_reviews(
        cx,
        &t,
        &[
            review(compare, &["a.txt", "dir/c.txt"], &[]),
            review(ReviewId::Commit(stash), &["a.txt", "new.txt"], &[]),
        ],
    );
    wait_for_rows(cx, &o, 2);
    let v = view(&o, cx);

    // The comparison as it started: from first to second.
    run(cx, &o, Command::ResumeReview);
    choose(cx, &o, &compare.key());
    wait_for_diff(cx, &o);
    act(cx, &o, |w, _| {
        assert!(w.try_find("diff-list:dir/c.txt").is_some());
        assert!(w.try_find("diff-list:b.txt").is_none());
    });
    assert_eq!(v.read_with(cx, |v, _| v.open_detail()), None);
    act(cx, &o, |w, cx| w.press("escape", cx));

    // The stash against its base, with its untracked file.
    run(cx, &o, Command::ResumeReview);
    choose(cx, &o, &stash.to_string());
    wait_until(cx, &o, "the untracked file of the stash", |w, _| {
        w.try_find("diff-list:new.txt").is_some()
    });
    act(cx, &o, |w, _| {
        assert!(w.try_find("diff-list:a.txt").is_some());
        assert!(w.try_find("diff-list:dir/c.txt").is_none());
    });
}
