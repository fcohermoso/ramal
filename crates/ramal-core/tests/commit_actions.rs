//! The commit menu's actions against real git (PRD story 41): tags,
//! branches, checkout, cherry-pick and revert (with the side of a merge),
//! merge and the three resets.

use std::sync::mpsc;
use std::time::Duration;

use ramal_core::ActionQueue;
use ramal_git::{Action, ActionError, Repo, ResetMode};
use ramal_test_support::TestRepo;

fn run(t: &TestRepo, action: Action) -> Result<String, ActionError> {
    let q = ActionQueue::new(Repo::open(t.git_exe(), t.path()).unwrap());
    let (tx, rx) = mpsc::channel();
    q.start(action, move |r| {
        let _ = tx.send(r);
    })
    .expect("the queue was busy");
    rx.recv_timeout(Duration::from_secs(30)).expect("no result")
}

fn git(t: &TestRepo, args: &[&str]) -> String {
    t.git(args).trim().to_string()
}

/// `base`, then `side` (adds s.txt) and `main` (adds m.txt) merged into
/// `main`; `target` stays at `base`.
fn merged() -> (TestRepo, String) {
    let mut t = TestRepo::new();
    t.write("base.txt", "base\n");
    t.commit_all("base");
    t.branch("target");
    t.branch("side");
    t.checkout("side");
    t.write("s.txt", "side\n");
    t.commit_all("side work");
    t.checkout("main");
    t.write("m.txt", "main\n");
    t.commit_all("main work");
    // A real merge (TestRepo::merge keeps only main's tree).
    t.git(&["merge", "-q", "--no-ff", "-m", "merge side", "side"]);
    let m = t.rev_parse("HEAD");
    (t, m)
}

#[test]
fn tags_are_annotated_with_a_message_or_lightweight() {
    let (t, m) = merged();
    run(
        &t,
        Action::AddTag {
            name: "light".into(),
            commit: m.clone(),
            message: None,
        },
    )
    .unwrap();
    assert_eq!(git(&t, &["cat-file", "-t", "light"]), "commit");

    run(
        &t,
        Action::AddTag {
            name: "v1".into(),
            commit: m.clone(),
            message: Some("first release".into()),
        },
    )
    .unwrap();
    assert_eq!(git(&t, &["cat-file", "-t", "v1"]), "tag");
    assert_eq!(
        git(&t, &["tag", "-l", "--format=%(contents:subject)", "v1"]),
        "first release"
    );
    assert_eq!(git(&t, &["rev-parse", "v1^{commit}"]), m);

    // Annotated without a message, as neo allows.
    run(
        &t,
        Action::AddTag {
            name: "v2".into(),
            commit: m,
            message: Some(String::new()),
        },
    )
    .unwrap();
    assert_eq!(git(&t, &["cat-file", "-t", "v2"]), "tag");
}

#[test]
fn a_branch_is_created_at_a_commit_and_a_commit_is_checked_out_detached() {
    let (t, _) = merged();
    let base = git(&t, &["rev-parse", "target"]);
    run(
        &t,
        Action::CreateBranch {
            name: "from-base".into(),
            commit: base.clone(),
        },
    )
    .unwrap();
    assert_eq!(git(&t, &["rev-parse", "from-base"]), base);
    assert_eq!(git(&t, &["symbolic-ref", "--short", "HEAD"]), "main");

    run(
        &t,
        Action::CheckoutCommit {
            commit: base.clone(),
        },
    )
    .unwrap();
    assert_eq!(git(&t, &["rev-parse", "HEAD"]), base);
    assert_eq!(
        git(&t, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "HEAD",
        "detached"
    );
}

#[test]
fn cherry_pick_and_revert_take_one_side_of_a_merge() {
    let (t, m) = merged();
    // A merge needs its side; without -m git refuses.
    t.checkout("target");
    let e = run(
        &t,
        Action::CherryPick {
            commit: m.clone(),
            parent: None,
            no_commit: false,
            record_origin: false,
        },
    )
    .unwrap_err();
    assert!(e.output.contains("-m"), "{}", e.output);

    // Against its first parent the merge brings in the side's work.
    run(
        &t,
        Action::CherryPick {
            commit: m.clone(),
            parent: Some(1),
            no_commit: false,
            record_origin: false,
        },
    )
    .unwrap();
    assert!(t.path().join("s.txt").exists());
    assert!(!t.path().join("m.txt").exists());

    t.checkout("main");
    run(
        &t,
        Action::Revert {
            commit: m.clone(),
            parent: Some(1),
        },
    )
    .unwrap();
    assert!(!t.path().join("s.txt").exists());
    assert!(t.path().join("m.txt").exists());
    assert_eq!(
        git(&t, &["log", "-1", "--format=%s"]),
        "Revert \"merge side\"",
        "--no-edit keeps git's message"
    );
}

#[test]
fn a_commit_is_merged_into_the_current_branch() {
    let (t, _) = merged();
    let side = git(&t, &["rev-parse", "side"]);
    t.checkout("target");
    run(
        &t,
        Action::Merge {
            rev: side,
            no_ff: true,
            no_commit: false,
        },
    )
    .unwrap();
    let parents = git(&t, &["rev-list", "--parents", "-n1", "HEAD"]);
    assert_eq!(parents.split_whitespace().count(), 3);
}

#[test]
fn reset_keeps_what_its_mode_says() {
    let reset = |mode| {
        let mut t = TestRepo::new();
        t.write("f.txt", "one\n");
        t.commit_all("one");
        let one = git(&t, &["rev-parse", "HEAD"]);
        t.write("f.txt", "two\n");
        t.commit_all("two");
        run(
            &t,
            Action::Reset {
                commit: one.clone(),
                mode,
            },
        )
        .unwrap();
        assert_eq!(git(&t, &["rev-parse", "HEAD"]), one);
        let staged = git(&t, &["diff", "--cached", "--name-only"]);
        let unstaged = git(&t, &["diff", "--name-only"]);
        (staged, unstaged)
    };
    assert_eq!(reset(ResetMode::Soft), ("f.txt".into(), String::new()));
    assert_eq!(reset(ResetMode::Mixed), (String::new(), "f.txt".into()));
    assert_eq!(reset(ResetMode::Hard), (String::new(), String::new()));
}
