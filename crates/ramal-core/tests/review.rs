//! The model of the code review (PRD 03, ADR 0007): its key, marking,
//! pending files with renames and inversion, the end with Undo, and the
//! purge after 90 days.

use std::collections::BTreeMap;

use ramal_core::review::{
    EXPIRY_SECS, Review, ReviewId, by_activity, mark_file, purge, review_path, undo,
};
use ramal_git::ObjectId;

fn id(c: char) -> ObjectId {
    ObjectId::from_hex(c.to_string().repeat(40).as_bytes()).unwrap()
}

fn files(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| s.to_string()).collect()
}

const DAY: u64 = 24 * 60 * 60;

#[test]
fn the_key_is_the_hash_or_the_pair_in_either_order() {
    let (a, b) = (id('a'), id('b'));
    let cases = [
        (ReviewId::Commit(a), "a".repeat(40)),
        (
            ReviewId::Compare { from: a, to: b },
            format!("{}..{}", "a".repeat(40), "b".repeat(40)),
        ),
        (
            ReviewId::Compare { from: b, to: a },
            format!("{}..{}", "a".repeat(40), "b".repeat(40)),
        ),
    ];
    for (review, key) in cases {
        assert_eq!(review.key(), key, "{review:?}");
    }
}

#[test]
fn a_comparison_is_inverted_when_seen_from_its_other_end() {
    let (a, b) = (id('a'), id('b'));
    let cases = [
        (ReviewId::Compare { from: a, to: b }, a, false),
        (ReviewId::Compare { from: a, to: b }, b, true),
        (ReviewId::Commit(a), b, false),
    ];
    for (review, from, inverted) in cases {
        assert_eq!(review.inverted(from), inverted, "{review:?} from {from}");
    }
}

#[test]
fn a_renamed_file_keeps_the_path_of_the_side_that_was_new() {
    let cases = [
        // (path, old path, inverted, path in the review)
        ("new.txt", Some("old.txt"), false, "new.txt"),
        // Seen inverted, git calls the file by the other side's name.
        ("old.txt", Some("new.txt"), true, "new.txt"),
        ("same.txt", None, true, "same.txt"),
        ("same.txt", None, false, "same.txt"),
    ];
    for (path, old, inverted, expected) in cases {
        assert_eq!(review_path(path, old, inverted), expected, "{path} {old:?}");
    }
}

#[test]
fn starting_leaves_every_file_pending() {
    let all = files(&["a.txt", "b.txt", "c.txt"]);
    let r = Review::start(ReviewId::Commit(id('a')), &all, vec!["s".into()], 100);
    assert_eq!(r.total, 3);
    assert_eq!(r.pending(&all), ["a.txt", "b.txt", "c.txt"]);
    assert_eq!(r.progress(&all), (0, 3));
    assert_eq!(r.last_viewed, None);
    assert_eq!(r.last_active, 100);
    assert!(!r.is_done(&all));
}

#[test]
fn marking_unmarking_and_viewing() {
    let all = files(&["a.txt", "b.txt", "c.txt"]);
    let mut r = Review::start(ReviewId::Commit(id('a')), &all, vec![], 0);
    // (step, pending after it, last viewed)
    type Step = fn(&mut Review, u64);
    let steps: [(Step, &[&str], &str); 4] = [
        (|r, t| r.mark("b.txt", t), &["a.txt", "c.txt"], "b.txt"),
        (|r, t| r.viewed("c.txt", t), &["a.txt", "c.txt"], "c.txt"),
        (
            |r, t| r.unmark("b.txt", t),
            &["a.txt", "b.txt", "c.txt"],
            "b.txt",
        ),
        (|r, t| r.mark("a.txt", t), &["b.txt", "c.txt"], "a.txt"),
    ];
    for (i, (step, pending, viewed)) in steps.into_iter().enumerate() {
        let t = i as u64 + 1;
        step(&mut r, t);
        assert_eq!(r.pending(&all), pending, "step {i}");
        assert_eq!(r.last_viewed.as_deref(), Some(viewed), "step {i}");
        assert_eq!(r.last_active, t, "step {i}");
    }
    assert_eq!(r.progress(&all), (1, 3));
}

#[test]
fn files_that_leave_the_diff_are_ignored_and_new_ones_are_pending() {
    let before = files(&["a.txt", "b.txt"]);
    let mut r = Review::start(ReviewId::Commit(id('a')), &before, vec![], 0);
    r.mark("a.txt", 0);
    r.mark("b.txt", 0);
    // b.txt is gone; n.txt is new.
    let after = files(&["a.txt", "n.txt"]);
    assert_eq!(r.pending(&after), ["n.txt"]);
    assert_eq!(r.progress(&after), (1, 2));
    assert!(!r.is_done(&after));
    assert!(!r.sync_total(&after), "the same number of files");
    assert!(r.sync_total(&files(&["a.txt"])));
    assert_eq!(r.total, 1);
}

#[test]
fn the_last_mark_ends_the_review_and_undo_puts_it_back() {
    let all = files(&["a.txt", "b.txt"]);
    let start = Review::start(ReviewId::Commit(id('a')), &all, vec![], 0);
    let key = start.key();
    let mut reviews = BTreeMap::from([(key.clone(), start)]);

    assert_eq!(mark_file(&mut reviews, &key, "a.txt", &all, 1), None);
    let kept = reviews[&key].clone();
    let before = mark_file(&mut reviews, &key, "b.txt", &all, 2).expect("ended");
    assert!(reviews.is_empty());
    assert!(before.is_done(&files(&["a.txt"])));
    assert_eq!(before, kept, "as it was before the last mark");

    undo(&mut reviews, before);
    assert_eq!(reviews[&key].pending(&all), ["b.txt"]);
    // Marking where there is no review does nothing.
    assert_eq!(mark_file(&mut reviews, "nope", "a.txt", &all, 3), None);
}

#[test]
fn reviews_without_activity_for_90_days_are_purged() {
    let now = 1_000 * DAY;
    let cases = [(89, false), (90, false), (91, true)];
    for (days, gone) in cases {
        let mut r = Review::start(ReviewId::Commit(id('a')), &[], vec![], now - days * DAY);
        let mut reviews = BTreeMap::from([(r.key(), r.clone())]);
        assert_eq!(purge(&mut reviews, now), usize::from(gone), "{days} days");
        assert_eq!(r.expired(now), gone);
        // Any activity starts the count again.
        r.touch(now);
        assert!(!r.expired(now + EXPIRY_SECS));
    }
}

#[test]
fn a_review_reads_back_what_it_wrote() {
    let all = files(&["a.txt"]);
    for review_id in [
        ReviewId::Commit(id('a')),
        ReviewId::Compare {
            from: id('b'),
            to: id('a'),
        },
    ] {
        let mut r = Review::start(review_id, &all, vec!["one".into(), "two".into()], 5);
        r.mark("a.txt", 6);
        let text = serde_json::to_string(&r).unwrap();
        let back: Review = serde_json::from_str(&text).unwrap();
        assert_eq!(back, r);
    }
}

#[test]
fn the_next_and_previous_pending_go_round_the_end() {
    let all = files(&["a", "b", "c", "d"]);
    let mut r = Review::start(ReviewId::Commit(id('a')), &all, vec![], 0);
    r.mark("b", 0);
    r.mark("d", 0);
    let cases = [
        // (current, forward, expected)
        (Some("a"), true, Some("c")),
        (Some("c"), true, Some("a")),
        (Some("b"), true, Some("c")),
        (Some("d"), true, Some("a")),
        (Some("a"), false, Some("c")),
        (Some("c"), false, Some("a")),
        (Some("b"), false, Some("a")),
        (None, true, Some("a")),
        (None, false, Some("c")),
        // A last viewed no longer in the diff counts as none.
        (Some("gone"), true, Some("a")),
    ];
    for (current, forward, expected) in cases {
        assert_eq!(
            r.next_pending(&all, current, forward),
            expected,
            "{current:?} forward {forward}"
        );
    }

    // The only one pending is the next one, even from itself.
    r.mark("c", 0);
    assert_eq!(r.next_pending(&all, Some("a"), true), Some("a"));
    assert_eq!(r.next_pending(&all, Some("b"), false), Some("a"));
    // None pending: nothing.
    r.mark("a", 0);
    assert_eq!(r.next_pending(&all, Some("a"), true), None);
    assert_eq!(r.next_pending(&all, None, false), None);
}

#[test]
fn the_list_of_reviews_puts_the_most_recent_activity_first() {
    let commit = Review::start(ReviewId::Commit(id('a')), &files(&["x"]), vec![], 10);
    let compare = Review::start(
        ReviewId::Compare {
            from: id('b'),
            to: id('c'),
        },
        &files(&["x"]),
        vec![],
        30,
    );
    let stash = Review::start(ReviewId::Commit(id('d')), &files(&["x"]), vec![], 20);
    let reviews: BTreeMap<String, Review> = [commit, compare, stash]
        .into_iter()
        .map(|r| (r.key(), r))
        .collect();
    let order: Vec<ReviewId> = by_activity(&reviews).iter().map(|r| r.id).collect();
    assert_eq!(
        order,
        [
            ReviewId::Compare {
                from: id('b'),
                to: id('c')
            },
            ReviewId::Commit(id('d')),
            ReviewId::Commit(id('a')),
        ]
    );
    assert!(by_activity(&BTreeMap::new()).is_empty());
}

#[test]
fn saved_progress_first_pending_and_own_commit() {
    let all = files(&["a", "b", "c"]);
    let mut r = Review::start(ReviewId::Commit(id('a')), &all, vec![], 1);
    assert_eq!(r.saved_progress(), (0, 3));
    assert_eq!(r.first_pending(&all), Some("a"));
    r.mark("a", 2);
    r.mark("c", 3);
    assert_eq!(r.saved_progress(), (2, 3));
    assert_eq!(r.first_pending(&all), Some("b"));
    // Reviewed files no longer in the diff never count past the total.
    r.mark("gone-1", 4);
    r.mark("gone-2", 4);
    assert_eq!(r.saved_progress(), (3, 3));
    r.mark("b", 5);
    assert_eq!(r.first_pending(&all), None);
    assert_eq!(r.own_commit(), Some(id('a')));

    let c = Review::start(
        ReviewId::Compare {
            from: id('a'),
            to: id('b'),
        },
        &all,
        vec![],
        1,
    );
    // A comparison has no row of its own in the graph (story 14).
    assert_eq!(c.own_commit(), None);
}
