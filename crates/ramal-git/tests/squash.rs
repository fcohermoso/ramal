//! Squash, No Commit and Record Origin (PRD 02, stories 54-57): what each
//! one runs, and the state git is left in, with and without conflicts.
//! Nothing here reads git's own messages, which change between versions.

use ramal_git::{Action, OperationKind, Repo};
use ramal_test_support::TestRepo;

/// `topic` adds `a.txt` and `b.txt` in two commits; `conf` changes `f.txt`,
/// which `main` changes too.
fn repo() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("f.txt", "base\n");
    t.commit_all("base");
    t.git(&["checkout", "-q", "-b", "topic"]);
    t.write("a.txt", "a\n");
    t.commit_all("topic one");
    t.write("b.txt", "b\n");
    t.commit_all("topic two");
    t.git(&["checkout", "-q", "-b", "conf", "main"]);
    t.write("f.txt", "conf\n");
    t.commit_all("conf change");
    t.git(&["checkout", "-q", "main"]);
    t
}

/// `main` with a commit of its own, so that nothing is a fast-forward.
fn diverged() -> TestRepo {
    let mut t = repo();
    t.write("f.txt", "main\n");
    t.commit_all("main work");
    t
}

fn open(t: &TestRepo) -> Repo {
    Repo::open(t.git_exe(), t.path()).unwrap()
}

fn squash(rev: &str, commit: bool) -> Action {
    Action::Squash {
        rev: rev.into(),
        message: "Squash of topic into main\n\n* topic one\n* topic two".into(),
        commit,
    }
}

fn pick(commit: String, no_commit: bool, record_origin: bool) -> Action {
    Action::CherryPick {
        commit,
        parent: None,
        no_commit,
        record_origin,
    }
}

fn parents(t: &TestRepo) -> usize {
    t.git(&["log", "-1", "--format=%P"])
        .split_whitespace()
        .count()
}

fn body(t: &TestRepo) -> String {
    t.git(&["log", "-1", "--format=%B"]).trim_end().to_string()
}

fn git_file(t: &TestRepo, name: &str) -> Option<String> {
    std::fs::read_to_string(t.path().join(".git").join(name)).ok()
}

fn resolve(t: &TestRepo, r: &Repo) {
    t.write("f.txt", "both\n");
    r.run_action(&Action::MarkResolved {
        path: "f.txt".into(),
    })
    .unwrap();
}

#[test]
fn each_option_adds_its_flags() {
    let c = "abc1234";
    let cases: [(Action, &[&str]); 7] = [
        (
            Action::Merge {
                rev: "topic".into(),
                no_ff: false,
                no_commit: true,
            },
            &["merge", "--no-edit", "--no-ff", "--no-commit", "topic"],
        ),
        (
            Action::Merge {
                rev: "topic".into(),
                no_ff: true,
                no_commit: true,
            },
            &["merge", "--no-edit", "--no-ff", "--no-commit", "topic"],
        ),
        (
            squash("topic", true),
            &["merge", "--squash", "--ff", "topic"],
        ),
        (pick(c.into(), true, false), &["cherry-pick", "-n", c]),
        (pick(c.into(), false, true), &["cherry-pick", "-x", c]),
        (pick(c.into(), true, true), &["cherry-pick", "-n", "-x", c]),
        (
            Action::CherryPick {
                commit: c.into(),
                parent: Some(1),
                no_commit: false,
                record_origin: true,
            },
            &["cherry-pick", "-x", "-m", "1", c],
        ),
    ];
    for (action, expected) in cases {
        assert_eq!(action.args(), expected, "{action:?}");
    }
}

#[test]
fn the_subjects_to_merge_go_oldest_first() {
    let t = diverged();
    let r = open(&t);
    assert_eq!(
        r.subjects_to_merge("topic").unwrap(),
        ["topic one", "topic two"]
    );
    assert!(r.subjects_to_merge("main").unwrap().is_empty());
}

#[test]
fn a_clean_squash_is_committed_at_once_with_one_parent() {
    let t = diverged();
    let r = open(&t);
    let before = t.rev_parse("HEAD");
    r.run_action(&squash("topic", true)).unwrap();
    assert_eq!(t.rev_parse("HEAD~1"), before);
    assert_eq!(parents(&t), 1);
    assert_eq!(
        body(&t),
        "Squash of topic into main\n\n* topic one\n* topic two"
    );
    assert!(t.path().join("a.txt").is_file() && t.path().join("b.txt").is_file());
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(git_file(&t, "SQUASH_MSG"), None);
    assert_eq!(t.git(&["status", "--porcelain"]), "");
}

#[test]
fn a_squash_that_could_fast_forward_still_makes_one_commit() {
    let t = repo();
    let r = open(&t);
    let before = t.rev_parse("HEAD");
    r.run_action(&squash("topic", true)).unwrap();
    assert_eq!(t.rev_parse("HEAD~1"), before);
    assert_ne!(t.rev_parse("HEAD"), t.rev_parse("topic"));
    assert_eq!(parents(&t), 1);
}

#[test]
fn merge_ff_false_does_not_stop_a_squash() {
    let t = diverged();
    t.git(&["config", "merge.ff", "false"]);
    let r = open(&t);
    r.run_action(&squash("topic", true)).unwrap();
    assert_eq!(parents(&t), 1);
    assert!(body(&t).starts_with("Squash of topic into main"));
}

#[test]
fn nothing_to_squash_commits_nothing() {
    let t = diverged();
    let r = open(&t);
    let before = t.rev_parse("HEAD");
    r.run_action(&squash("main~1", true)).unwrap();
    assert_eq!(t.rev_parse("HEAD"), before);
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(git_file(&t, "SQUASH_MSG"), None);
}

#[test]
fn a_squash_without_commit_waits_with_its_message() {
    let t = diverged();
    let r = open(&t);
    let before = t.rev_parse("HEAD");
    r.run_action(&squash("topic", false)).unwrap();
    assert_eq!(t.rev_parse("HEAD"), before);
    let op = r.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::Squash);
    assert_eq!(op.subject.as_deref(), Some("Squash of topic into main"));
    r.run_action(&Action::Continue {
        kind: OperationKind::Squash,
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(t.rev_parse("HEAD~1"), before);
    assert_eq!(parents(&t), 1);
    assert_eq!(
        body(&t),
        "Squash of topic into main\n\n* topic one\n* topic two"
    );
}

#[test]
fn a_squash_with_conflicts_waits_and_continues_with_its_message() {
    let t = diverged();
    let r = open(&t);
    let before = t.rev_parse("HEAD");
    let e = r
        .run_action(&Action::Squash {
            rev: "conf".into(),
            message: "Squash of conf into main\n\n* conf change".into(),
            commit: true,
        })
        .unwrap_err();
    assert!(e.output.contains("CONFLICT"), "{}", e.output);
    assert_eq!(t.rev_parse("HEAD"), before);
    let op = r.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::Squash);
    assert_eq!(op.subject.as_deref(), Some("Squash of conf into main"));
    assert_eq!(r.conflicts().unwrap(), ["f.txt"]);

    resolve(&t, &r);
    r.run_action(&Action::Continue {
        kind: OperationKind::Squash,
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(t.rev_parse("HEAD~1"), before);
    assert_eq!(parents(&t), 1);
    // Git's `# Conflicts:` is stripped.
    assert_eq!(body(&t), "Squash of conf into main\n\n* conf change");
}

#[test]
fn abort_puts_a_squash_back() {
    let t = diverged();
    let r = open(&t);
    let before = t.rev_parse("HEAD");
    assert!(r.run_action(&squash("conf", true)).is_err());
    r.run_action(&Action::Abort {
        kind: OperationKind::Squash,
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(t.rev_parse("HEAD"), before);
    assert_eq!(t.git(&["status", "--porcelain"]), "");
}

#[test]
fn no_commit_stops_a_merge_that_could_fast_forward() {
    let t = repo();
    let r = open(&t);
    let before = t.rev_parse("HEAD");
    r.run_action(&Action::Merge {
        rev: "topic".into(),
        no_ff: false,
        no_commit: true,
    })
    .unwrap();
    assert_eq!(t.rev_parse("HEAD"), before);
    let op = r.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::Merge);
    assert_eq!(op.subject.as_deref(), Some("topic"));
    assert!(r.conflicts().unwrap().is_empty());
    r.run_action(&Action::Continue {
        kind: OperationKind::Merge,
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(parents(&t), 2);
}

#[test]
fn no_commit_with_conflicts_is_a_merge_in_progress() {
    let t = diverged();
    let r = open(&t);
    let e = r
        .run_action(&Action::Merge {
            rev: "conf".into(),
            no_ff: false,
            no_commit: true,
        })
        .unwrap_err();
    assert!(e.output.contains("CONFLICT"), "{}", e.output);
    let op = r.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::Merge);
    assert_eq!(r.conflicts().unwrap(), ["f.txt"]);
}

#[test]
fn a_cherry_pick_without_commit_stages_it_and_keeps_its_subject() {
    let t = diverged();
    let r = open(&t);
    let before = t.rev_parse("HEAD");
    r.run_action(&pick(t.rev_parse("topic~1"), true, false))
        .unwrap();
    assert_eq!(t.rev_parse("HEAD"), before);
    let op = r.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::CherryPickNoCommit);
    assert_eq!(op.subject.as_deref(), Some("topic one"));
    assert!(
        t.git(&["diff", "--cached", "--name-only"])
            .contains("a.txt")
    );
    r.run_action(&Action::Continue {
        kind: OperationKind::CherryPickNoCommit,
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(body(&t), "topic one");
}

#[test]
fn a_cherry_pick_without_commit_with_conflicts_waits_too() {
    let t = diverged();
    let r = open(&t);
    let e = r
        .run_action(&pick(t.rev_parse("conf"), true, false))
        .unwrap_err();
    assert!(e.output.contains("CONFLICT"), "{}", e.output);
    let op = r.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::CherryPickNoCommit);
    assert_eq!(op.subject.as_deref(), Some("conf change"));
    resolve(&t, &r);
    r.run_action(&Action::Continue {
        kind: OperationKind::CherryPickNoCommit,
    })
    .unwrap();
    assert_eq!(body(&t), "conf change");
}

/// The line `-x` adds, as git writes it.
fn origin_line(t: &TestRepo, rev: &str) -> String {
    format!("(cherry picked from commit {})", t.rev_parse(rev))
}

#[test]
fn record_origin_appends_the_line() {
    let t = diverged();
    let r = open(&t);
    r.run_action(&pick(t.rev_parse("topic~1"), false, true))
        .unwrap();
    assert_eq!(
        body(&t),
        format!("topic one\n\n{}", origin_line(&t, "topic~1"))
    );
}

#[test]
fn record_origin_works_with_no_commit() {
    let t = diverged();
    let r = open(&t);
    r.run_action(&pick(t.rev_parse("topic~1"), true, true))
        .unwrap();
    assert_eq!(
        r.operation().unwrap().unwrap().kind,
        OperationKind::CherryPickNoCommit
    );
    r.run_action(&Action::Continue {
        kind: OperationKind::CherryPickNoCommit,
    })
    .unwrap();
    assert_eq!(
        body(&t),
        format!("topic one\n\n{}", origin_line(&t, "topic~1"))
    );
}

#[test]
fn record_origin_is_kept_after_a_conflict() {
    let t = diverged();
    let r = open(&t);
    assert!(
        r.run_action(&pick(t.rev_parse("conf"), false, true))
            .is_err()
    );
    resolve(&t, &r);
    r.run_action(&Action::Continue {
        kind: OperationKind::CherryPick,
    })
    .unwrap();
    assert!(body(&t).contains(&origin_line(&t, "conf")), "{}", body(&t));
}

#[test]
fn record_origin_works_with_the_side_of_a_merge() {
    let mut t = diverged();
    t.git(&["checkout", "-q", "-b", "side", "topic"]);
    t.write("c.txt", "c\n");
    t.commit_all("side work");
    t.git(&["checkout", "-q", "topic"]);
    t.git(&["merge", "-q", "--no-ff", "--no-edit", "side"]);
    t.git(&["checkout", "-q", "main"]);
    let r = open(&t);
    r.run_action(&Action::CherryPick {
        commit: t.rev_parse("topic"),
        parent: Some(1),
        no_commit: false,
        record_origin: true,
    })
    .unwrap();
    assert!(t.path().join("c.txt").is_file());
    assert!(
        body(&t).ends_with(&origin_line(&t, "topic")),
        "{}",
        body(&t)
    );
}

/// With `log.showSignature=true`, `git log` prints what gpg says before the
/// format unless Ramal turns it off for every command. A signature git
/// cannot verify is enough.
#[test]
fn the_subjects_to_merge_ignore_log_show_signature() {
    let t = diverged();
    let tree = t.rev_parse("topic^{tree}");
    let parent = t.rev_parse("topic");
    t.write(
        "signed.txt",
        format!(
            "tree {tree}\nparent {parent}\nauthor A <a@ex.com> 1 +0000\n\
             committer A <a@ex.com> 1 +0000\n\
             gpgsig -----BEGIN PGP SIGNATURE-----\n \n iQ==\n -----END PGP SIGNATURE-----\n\n\
             Signed\n"
        ),
    );
    let signed = t.git(&["hash-object", "-t", "commit", "-w", "signed.txt"]);
    std::fs::remove_file(t.path().join("signed.txt")).unwrap();
    t.git(&["branch", "-f", "topic", signed.trim()]);
    t.git(&["config", "log.showSignature", "true"]);
    let r = open(&t);
    assert_eq!(
        r.subjects_to_merge("topic").unwrap(),
        ["topic one", "topic two", "Signed"]
    );
}
