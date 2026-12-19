//! Rebase and Drop (PRD 02, stories 58-60 and 69): what Ramal checks
//! before it rebases or drops, and the commands it runs, with real git in
//! a `TestRepo`. The sequence editor here is `cp`, which git's `sh` has on
//! every platform; the real `ramal --rebase-todo` is tested in the `ramal`
//! crate.

use ramal_git::{Action, DropBlocked, Repo, editor_command};
use ramal_test_support::{EPOCH, TestRepo};

fn open(t: &TestRepo) -> Repo {
    Repo::open(t.git_exe(), t.path()).unwrap()
}

/// `base`, then `main` adds `m.txt`; `topic` (checked out) adds `a`, `b`
/// and `c`, one file each.
fn topic_repo() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("base.txt", "base\n");
    t.commit_all("base");
    t.git(&["checkout", "-q", "-b", "topic"]);
    for name in ["a", "b", "c"] {
        t.write(&format!("{name}.txt"), "new\n");
        t.commit_all(name);
    }
    t.git(&["checkout", "-q", "main"]);
    t.write("m.txt", "main\n");
    t.commit_all("main work");
    t.git(&["checkout", "-q", "topic"]);
    t
}

fn subjects(t: &TestRepo) -> Vec<String> {
    t.git(&["log", "--format=%s"])
        .lines()
        .map(str::to_string)
        .collect()
}

/// The sequence editor that copies `plan` over git's list.
fn copy_editor(plan: &std::path::Path) -> String {
    editor_command(std::path::Path::new("cp"), &[plan.to_str().unwrap()])
}

/// Drops `commit` as Ramal does: its plan, then the interactive rebase.
fn drop_commit(t: &TestRepo, commit: &str) {
    let r = open(t);
    let plan = r.drop_plan(commit).unwrap().unwrap();
    let file = r.write_todo(&plan.todo).unwrap();
    r.run_action(&Action::RebaseInteractive {
        base: plan.base,
        ignore_date: false,
        editor: copy_editor(&file),
    })
    .unwrap();
}

#[test]
fn a_rebase_onto_a_branch_says_what_is_in_the_way() {
    let mut t = topic_repo();
    let r = open(&t);
    let c = r.rebase_check("main").unwrap();
    assert_eq!(c.branch.as_deref(), Some("topic"));
    assert!(!c.contained);
    assert_eq!(c.merge, None);
    assert!(!c.uncommitted);

    // `base` is already in topic: nothing to rebase.
    let base = t.rev_parse("main~1");
    assert!(r.rebase_check(&base).unwrap().contained);

    // A merge in main..topic, named by its subject.
    t.git(&["checkout", "-q", "-b", "side", "topic~1"]);
    t.write("s.txt", "side\n");
    t.commit_all("side");
    t.checkout("topic");
    let merge = t.merge(&["side"], "merge side");
    let c = r.rebase_check("main").unwrap();
    let m = c.merge.unwrap();
    assert_eq!(m.hash, merge);
    assert_eq!(m.subject, "merge side");

    // Changes to tracked files; an untracked file is no change.
    t.write("new.txt", "untracked\n");
    assert!(!r.rebase_check("main").unwrap().uncommitted);
    t.write("a.txt", "changed\n");
    assert!(r.rebase_check("main").unwrap().uncommitted);
}

#[test]
fn a_detached_head_has_no_branch_to_rebase() {
    let t = topic_repo();
    t.git(&["checkout", "-q", "--detach"]);
    assert_eq!(open(&t).rebase_check("main").unwrap().branch, None);
}

#[test]
fn a_rebase_keeps_the_author_date_unless_ignore_date() {
    let t = topic_repo();
    let r = open(&t);
    let action = Action::Rebase {
        onto: "main".into(),
        ignore_date: false,
    };
    assert_eq!(
        action.command_line(),
        "git -c rebase.updateRefs=false -c core.commentChar=auto rebase main"
    );
    r.run_action(&action).unwrap();
    assert_eq!(subjects(&t), ["c", "b", "a", "main work", "base"]);
    let dates = t.git(&["log", "-3", "--format=%at"]);
    assert!(
        dates
            .lines()
            .all(|d| d.parse::<i64>().unwrap() < EPOCH + 3600)
    );

    t.git(&["reset", "-q", "--hard", "ORIG_HEAD"]);
    let action = Action::Rebase {
        onto: "main".into(),
        ignore_date: true,
    };
    assert!(
        action
            .command_line()
            .ends_with("rebase --reset-author-date main")
    );
    r.run_action(&action).unwrap();
    assert_eq!(subjects(&t), ["c", "b", "a", "main work", "base"]);
    // Today, for every commit of the range.
    let dates = t.git(&["log", "-3", "--format=%at"]);
    assert!(
        dates
            .lines()
            .all(|d| d.parse::<i64>().unwrap() > EPOCH + 86_400 * 365)
    );
}

#[test]
fn a_rebase_that_stops_leaves_a_rebase_in_progress() {
    let mut t = topic_repo();
    t.checkout("main");
    t.write("a.txt", "main's a\n");
    t.commit_all("main a");
    t.checkout("topic");
    let r = open(&t);
    assert!(
        r.run_action(&Action::Rebase {
            onto: "main".into(),
            ignore_date: false,
        })
        .is_err()
    );
    let op = r.operation().unwrap().unwrap();
    assert_eq!(op.kind, ramal_git::OperationKind::Rebase);
}

#[test]
fn drop_removes_a_commit_in_the_middle() {
    let t = topic_repo();
    let b = t.rev_parse("topic~1");
    let r = open(&t);
    let plan = r.drop_plan(&b).unwrap().unwrap();
    assert_eq!(plan.branch, "topic");
    assert_eq!(plan.rewritten, 1);
    assert_eq!(plan.base, Some(t.rev_parse("topic~2")));
    let c = t.rev_parse("topic");
    assert_eq!(plan.todo, format!("drop {b}\npick {c}\n"));

    drop_commit(&t, &b);
    assert_eq!(subjects(&t), ["c", "a", "base"]);
    assert!(!t.path().join("b.txt").exists());
    assert!(r.operation().unwrap().is_none());
    // The commit after it keeps its date: no Ignore Date.
    let date: i64 = t
        .git(&["log", "-1", "--format=%at"])
        .trim()
        .parse()
        .unwrap();
    assert!(date < EPOCH + 3600);
}

#[test]
fn drop_removes_the_root_with_root() {
    let t = topic_repo();
    let base = t.rev_parse("topic~3");
    let r = open(&t);
    let plan = r.drop_plan(&base).unwrap().unwrap();
    assert_eq!(plan.base, None);
    assert_eq!(plan.rewritten, 3);
    let action = Action::RebaseInteractive {
        base: None,
        ignore_date: false,
        editor: "ed".into(),
    };
    assert_eq!(
        action.command_line(),
        "git -c rebase.updateRefs=false -c rebase.missingCommitsCheck=ignore \
         -c rebase.autoSquash=false -c core.commentChar=auto rebase -i --no-autosquash --root"
    );

    drop_commit(&t, &base);
    assert_eq!(subjects(&t), ["c", "b", "a"]);
    assert!(!t.path().join("base.txt").exists());
}

#[test]
fn drop_of_head_rewrites_nothing_after_it() {
    let t = topic_repo();
    let c = t.rev_parse("topic");
    let plan = open(&t).drop_plan(&c).unwrap().unwrap();
    assert_eq!(plan.rewritten, 0);
    drop_commit(&t, &c);
    assert_eq!(subjects(&t), ["b", "a", "base"]);
}

#[test]
fn drop_is_refused_when_git_could_not_do_it_cleanly() {
    let mut t = topic_repo();
    let r = open(&t);
    let blocked = |t: &TestRepo, rev: &str| open(t).drop_plan(&t.rev_parse(rev)).unwrap();

    // Not in the history of HEAD.
    assert_eq!(blocked(&t, "main"), Err(DropBlocked::NotInHistory));

    // A merge, and a commit with a merge after it.
    t.git(&["checkout", "-q", "-b", "side", "topic~1"]);
    t.write("s.txt", "side\n");
    t.commit_all("side");
    t.checkout("topic");
    t.merge(&["side"], "merge side");
    assert_eq!(blocked(&t, "topic"), Err(DropBlocked::Merge));
    assert_eq!(blocked(&t, "topic~2"), Err(DropBlocked::MergesAfter));
    t.git(&["reset", "-q", "--hard", "topic~1"]);

    // Uncommitted changes.
    t.write("a.txt", "changed\n");
    assert_eq!(blocked(&t, "topic~1"), Err(DropBlocked::Uncommitted));
    t.git(&["checkout", "-q", "--", "a.txt"]);
    assert!(blocked(&t, "topic~1").is_ok());

    // No branch.
    t.git(&["checkout", "-q", "--detach"]);
    assert_eq!(blocked(&t, "HEAD~1"), Err(DropBlocked::Detached));
    drop(r);

    // The only commit of the branch.
    let mut solo = TestRepo::new();
    solo.write("f.txt", "f\n");
    solo.commit_all("only");
    assert_eq!(blocked(&solo, "HEAD"), Err(DropBlocked::OnlyCommit));
}
