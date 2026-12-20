//! The operation in progress (PRD stories 31-35): a merge, cherry-pick or
//! revert that git stopped on a conflict, read from `.git` with real
//! conflicts, and the commands that continue, skip or abort it.

use ramal_git::{
    Action, Operation, OperationKind, Repo, Reword, Step, has_conflict_markers, parse_conflicts,
    parse_merge_msg,
};
use ramal_test_support::TestRepo;

/// `main` and `topic` change `f.txt` each their own way.
fn diverged() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("f.txt", "base\n");
    t.commit_all("base");
    t.git(&["checkout", "-q", "-b", "topic"]);
    t.write("f.txt", "topic\n");
    t.commit_all("topic work");
    t.git(&["checkout", "-q", "main"]);
    t.write("f.txt", "main\n");
    t.commit_all("main work");
    t
}

fn open(t: &TestRepo) -> Repo {
    Repo::open(t.git_exe(), t.path()).unwrap()
}

/// Runs `action` and expects git to stop.
fn stops(r: &Repo, action: &Action) {
    let e = r.run_action(action).unwrap_err();
    assert!(e.output.contains("CONFLICT"), "{}", e.output);
}

fn short(t: &TestRepo, rev: &str) -> String {
    t.rev_parse(rev)[..7].to_string()
}

#[test]
fn nothing_is_in_progress_in_a_clean_repo() {
    let t = diverged();
    let r = open(&t);
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(r.conflicts().unwrap(), Vec::<String>::new());
}

#[test]
fn a_merge_with_conflicts_says_what_goes_into_what() {
    let t = diverged();
    let r = open(&t);
    stops(
        &r,
        &Action::Merge {
            rev: "topic".into(),
            no_ff: false,
            no_commit: false,
        },
    );
    assert_eq!(
        r.operation().unwrap(),
        Some(Operation {
            kind: OperationKind::Merge,
            subject: Some("topic".into()),
            target: Some("main".into()),
            step: None,
            editing: None,
            abort_only: false,
            reword: Some(Reword::Editor),
        })
    );
    assert_eq!(r.conflicts().unwrap(), ["f.txt"]);
}

#[test]
fn continue_commits_the_merge_with_the_message_git_proposes() {
    let t = diverged();
    let r = open(&t);
    stops(
        &r,
        &Action::Merge {
            rev: "topic".into(),
            no_ff: false,
            no_commit: false,
        },
    );
    let go_on = Action::Continue {
        kind: OperationKind::Merge,
    };
    // Not while there are conflicts.
    assert!(r.run_action(&go_on).is_err());
    t.write("f.txt", "both\n");
    r.run_action(&Action::MarkResolved {
        path: "f.txt".into(),
    })
    .unwrap();
    assert_eq!(r.conflicts().unwrap(), Vec::<String>::new());
    // No editor opens: the test would hang.
    r.run_action(&go_on).unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(
        t.git(&["log", "-1", "--format=%B"]).trim(),
        "Merge branch 'topic'"
    );
    let parents = t.git(&["log", "-1", "--format=%P"]);
    assert_eq!(parents.split_whitespace().count(), 2);
}

#[test]
fn abort_puts_the_merge_back() {
    let t = diverged();
    let r = open(&t);
    let before = t.rev_parse("HEAD");
    stops(
        &r,
        &Action::Merge {
            rev: "topic".into(),
            no_ff: false,
            no_commit: false,
        },
    );
    r.run_action(&Action::Abort {
        kind: OperationKind::Merge,
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(t.rev_parse("HEAD"), before);
    assert_eq!(t.git(&["status", "--porcelain"]), "");
}

#[test]
fn a_merge_started_from_the_terminal_is_found_too() {
    let t = diverged();
    t.git(&["update-ref", "refs/remotes/origin/main", "topic"]);
    t.git(&["checkout", "-q", "-b", "work"]);
    let mut merge = t.git_exe().command(Some(t.path()));
    merge.args(["merge", "origin/main"]);
    assert!(t.git_exe().run(merge).is_err());
    let op = open(&t).operation().unwrap().unwrap();
    assert_eq!(op.subject.as_deref(), Some("origin/main"));
    assert_eq!(op.target.as_deref(), Some("work"));
}

#[test]
fn a_cherry_pick_names_its_commit_and_can_be_skipped() {
    let t = diverged();
    let r = open(&t);
    let picked = t.rev_parse("topic");
    let head = t.rev_parse("HEAD");
    stops(
        &r,
        &Action::CherryPick {
            commit: picked,
            parent: None,
            no_commit: false,
            record_origin: false,
        },
    );
    assert_eq!(
        r.operation().unwrap(),
        Some(Operation {
            kind: OperationKind::CherryPick,
            subject: Some(short(&t, "topic")),
            target: None,
            step: None,
            editing: None,
            abort_only: false,
            reword: Some(Reword::Editor),
        })
    );
    r.run_action(&Action::Skip {
        kind: OperationKind::CherryPick,
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(t.rev_parse("HEAD"), head);
}

#[test]
fn a_revert_names_its_commit_and_continues() {
    let mut t = diverged();
    t.write("f.txt", "later\n");
    t.commit_all("later");
    let r = open(&t);
    stops(
        &r,
        &Action::Revert {
            commit: t.rev_parse("HEAD~1"),
            parent: None,
        },
    );
    let op = r.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::Revert);
    assert_eq!(op.subject, Some(short(&t, "HEAD~1")));
    assert_eq!(r.conflicts().unwrap(), ["f.txt"]);

    t.write("f.txt", "reverted\n");
    r.run_action(&Action::MarkResolved {
        path: "f.txt".into(),
    })
    .unwrap();
    r.run_action(&Action::Continue {
        kind: OperationKind::Revert,
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert!(
        t.git(&["log", "-1", "--format=%s"])
            .starts_with("Revert \"main work\"")
    );
}

/// Five commits on `topic`, each changing `f.txt`, cherry-picked onto a
/// `main` that changed it too: every pick conflicts.
fn sequence() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("f.txt", "base\n");
    t.commit_all("base");
    t.git(&["checkout", "-q", "-b", "topic"]);
    for i in 1..=5 {
        t.write("f.txt", format!("topic {i}\n"));
        t.write(&format!("g{i}.txt"), "new\n");
        t.commit_all(&format!("topic {i}"));
    }
    t.git(&["checkout", "-q", "main"]);
    t.write("f.txt", "main\n");
    t.commit_all("main work");
    t
}

#[test]
fn a_sequence_of_cherry_picks_counts_its_steps() {
    let t = sequence();
    let r = open(&t);
    let mut pick = t.git_exe().command(Some(t.path()));
    pick.args(["cherry-pick", "main..topic"]);
    assert!(t.git_exe().run(pick).is_err());
    let op = r.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::CherryPick);
    assert_eq!(op.subject, Some(short(&t, "topic~4")));
    assert_eq!(
        op.step,
        Some(Step {
            current: 1,
            total: 5
        })
    );

    // Resolved with other text, so the next pick conflicts again.
    t.write("f.txt", "resolved\n");
    r.run_action(&Action::MarkResolved {
        path: "f.txt".into(),
    })
    .unwrap();
    let go_on = Action::Continue {
        kind: OperationKind::CherryPick,
    };
    assert!(r.run_action(&go_on).is_err(), "the second pick conflicts");
    let op = r.operation().unwrap().unwrap();
    assert_eq!(op.subject, Some(short(&t, "topic~3")));
    assert_eq!(
        op.step,
        Some(Step {
            current: 2,
            total: 5
        })
    );

    r.run_action(&Action::Abort {
        kind: OperationKind::CherryPick,
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(t.git(&["log", "-1", "--format=%s"]).trim(), "main work");
}

#[test]
fn a_sequence_waiting_after_a_commit_from_the_terminal_is_still_in_progress() {
    let t = sequence();
    let r = open(&t);
    let mut pick = t.git_exe().command(Some(t.path()));
    pick.args(["cherry-pick", "main..topic"]);
    assert!(t.git_exe().run(pick).is_err());
    t.write("f.txt", "resolved\n");
    t.git(&["add", "f.txt"]);
    let mut commit = t.git_exe().command(Some(t.path()));
    commit
        .args(["commit", "--no-edit"])
        .env("GIT_EDITOR", "true");
    t.git_exe().run(commit).unwrap();
    let op = r.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::CherryPick);
    assert_eq!(op.subject, None);
}

#[test]
fn a_sequence_of_reverts_is_a_revert() {
    let mut t = TestRepo::new();
    t.write("f.txt", "1\n");
    t.commit_all("one");
    t.write("f.txt", "2\n");
    t.commit_all("two");
    t.write("f.txt", "3\n");
    t.commit_all("three");
    let r = open(&t);
    let mut revert = t.git_exe().command(Some(t.path()));
    revert.args(["revert", "--no-edit", "HEAD~2", "HEAD~1"]);
    assert!(t.git_exe().run(revert).is_err());
    let op = r.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::Revert);
    assert_eq!(
        op.step,
        Some(Step {
            current: 1,
            total: 2
        })
    );
}

#[test]
fn the_merge_message_names_the_branch_and_where_it_goes() {
    let cases = [
        ("Merge branch 'topic'", Some("topic"), None),
        (
            "Merge branch 'topic' into work",
            Some("topic"),
            Some("work"),
        ),
        (
            "Merge remote-tracking branch 'origin/main'",
            Some("origin/main"),
            None,
        ),
        ("Merge tag 'v1'", Some("v1"), None),
        (
            "Merge commit 'b0404203bd7569279351a24d65662cebe657ea5f'",
            Some("b040420"),
            None,
        ),
        (
            "Merge branch 'topic' into HEAD",
            Some("topic"),
            Some("HEAD"),
        ),
        ("Something else", None, None),
    ];
    for (line, source, into) in cases {
        let (s, i) = parse_merge_msg(line);
        assert_eq!((s.as_deref(), i.as_deref()), (source, into), "{line}");
    }
}

#[test]
fn conflict_markers_are_whole_lines() {
    assert!(has_conflict_markers(b"a\n<<<<<<< HEAD\nb\n"));
    assert!(has_conflict_markers(b"a\r\n=======\r\nb\r\n"));
    assert!(has_conflict_markers(b">>>>>>> topic\n"));
    assert!(!has_conflict_markers(b"a <<<<<<< b\n"));
    assert!(!has_conflict_markers(b"========\n<<<<<<<<\n"));
    assert!(!has_conflict_markers(b"resolved\n"));
}

#[test]
fn only_unmerged_entries_are_conflicts() {
    let out = b"1 .M N... 100644 100644 100644 aaa bbb changed.txt\0\
2 R. N... 100644 100644 100644 aaa bbb R100 new name.txt\0old.txt\0\
u UU N... 100644 100644 100644 100644 aaa bbb ccc with space.txt\0\
? untracked.txt\0";
    assert_eq!(parse_conflicts(out), ["with space.txt"]);
}

#[test]
fn operation_commands() {
    let cases: [(Action, &[&str]); 6] = [
        (
            Action::Continue {
                kind: OperationKind::Merge,
            },
            &["merge", "--continue"],
        ),
        (
            Action::Continue {
                kind: OperationKind::CherryPick,
            },
            &["cherry-pick", "--continue"],
        ),
        (
            Action::Skip {
                kind: OperationKind::Revert,
            },
            &["revert", "--skip"],
        ),
        (
            Action::Abort {
                kind: OperationKind::Revert,
            },
            &["revert", "--abort"],
        ),
        (
            Action::Abort {
                kind: OperationKind::Merge,
            },
            &["merge", "--abort"],
        ),
        (
            Action::MarkResolved {
                path: "-odd.txt".into(),
            },
            &["add", "--", "-odd.txt"],
        ),
    ];
    for (a, expected) in cases {
        assert_eq!(a.args(), expected, "{a:?}");
    }
    assert!(!OperationKind::Merge.can_skip());
    assert!(OperationKind::CherryPick.can_skip());
    assert!(OperationKind::Revert.can_skip());
}

#[test]
fn the_mergetool_is_offered_only_when_configured() {
    let t = diverged();
    assert_eq!(open(&t).merge_tool().unwrap(), None);
    // diff.tool is not a merge tool.
    t.git(&["config", "diff.tool", "meld"]);
    assert_eq!(open(&t).merge_tool().unwrap(), None);
    t.git(&["config", "merge.tool", "kdiff3"]);
    assert_eq!(open(&t).merge_tool().unwrap().as_deref(), Some("kdiff3"));
}
