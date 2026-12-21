//! Stashes (PRD 01, stories 36-42): the list, the history of their bases,
//! the menu's actions and the fingerprint.

use ramal_git::{Action, LogOptions, LogReader, LogScope, ObjectId, Repo, Stash, log_command};
use ramal_test_support::TestRepo;

fn id(hex: &str) -> ObjectId {
    ObjectId::from_hex(hex.trim().as_bytes()).unwrap()
}

/// `first` and `second` on main, with a stash of a change (and an untracked
/// file) on `first` and a newer one on `second`.
fn stashed() -> (TestRepo, String, String) {
    let mut t = TestRepo::new();
    t.write("a.txt", "a\n");
    t.commit_all("first");
    t.write("a.txt", "a\nmore\n");
    t.write("new.txt", "new\n");
    let old = t.stash("old work", true);
    t.write("b.txt", "b\n");
    t.commit_all("second");
    t.write("b.txt", "b\nchanged\n");
    let new = t.stash("new work", false);
    (t, old, new)
}

#[test]
fn the_list_is_newest_first_with_bases_and_untracked_parents() {
    let (t, old, new) = stashed();
    let r = Repo::open(t.git_exe(), t.path()).unwrap();
    let list = r.stashes().unwrap();
    assert_eq!(list.len(), 2);

    assert_eq!(list[0].hash, id(&new));
    assert_eq!(list[0].base, id(&t.rev_parse("main")));
    assert_eq!(list[0].untracked, None);
    assert_eq!(list[0].message, "On main: new work");
    assert_eq!(list[0].author_name, "Ramal Test");

    assert_eq!(list[1].hash, id(&old));
    assert_eq!(list[1].base, id(&t.rev_parse("main~1")));
    assert_eq!(list[1].untracked, Some(id(&t.rev_parse("stash@{1}^3"))));
    assert_eq!(list[1].message, "On main: old work");
    assert!(list[0].commit_time > list[1].commit_time);

    assert_eq!(Stash::name(1), "stash@{1}");
}

#[test]
fn a_repo_without_stashes_has_an_empty_list() {
    let mut t = TestRepo::new();
    assert!(
        Repo::open(t.git_exe(), t.path())
            .unwrap()
            .stashes()
            .unwrap()
            .is_empty()
    );
    t.commit("first");
    assert!(
        Repo::open(t.git_exe(), t.path())
            .unwrap()
            .stashes()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn the_log_also_walks_the_bases_of_stashes() {
    let mut t = TestRepo::new();
    t.commit("first");
    t.branch("gone");
    t.checkout("gone");
    t.commit("only on gone");
    t.write("x.txt", "x\n");
    t.git(&["add", "x.txt"]);
    let base = t.rev_parse("HEAD");
    t.stash("on gone", false);
    t.checkout("main");
    t.git(&["branch", "-D", "gone"]);

    let subjects = |also: Vec<ObjectId>| {
        let scope = LogScope::All {
            tags: true,
            remotes: true,
            hidden_remotes: Vec::new(),
            also,
        };
        let git = t.git_exe();
        let out = git
            .run(log_command(git, t.path(), &scope, LogOptions::default()))
            .unwrap();
        let mut reader = LogReader::new(&out.stdout[..]);
        let mut found = Vec::new();
        while let Some(r) = reader.next_record().unwrap() {
            found.push(String::from_utf8_lossy(r.subject).into_owned());
        }
        found
    };
    assert_eq!(subjects(vec![]), ["first"]);
    assert_eq!(subjects(vec![id(&base)]), ["only on gone", "first"]);
}

#[test]
fn ancestry_tells_which_bases_a_branch_reaches() {
    let mut t = TestRepo::new();
    let first = t.commit("first");
    t.branch("topic");
    let second = t.commit("second");
    let r = Repo::open(t.git_exe(), t.path()).unwrap();
    assert!(r.is_ancestor(&id(&first), "refs/heads/topic").unwrap());
    assert!(r.is_ancestor(&id(&second), "refs/heads/main").unwrap());
    assert!(!r.is_ancestor(&id(&second), "refs/heads/topic").unwrap());
}

#[test]
fn each_stash_action_runs_its_git_command() {
    let cases: [(Action, &[&str]); 6] = [
        (
            Action::StashApply {
                stash: "stash@{1}".into(),
                index: false,
            },
            &["stash", "apply", "stash@{1}"],
        ),
        (
            Action::StashApply {
                stash: "stash@{0}".into(),
                index: true,
            },
            &["stash", "apply", "--index", "stash@{0}"],
        ),
        (
            Action::StashPop {
                stash: "stash@{2}".into(),
                index: false,
            },
            &["stash", "pop", "stash@{2}"],
        ),
        (
            Action::StashPop {
                stash: "stash@{0}".into(),
                index: true,
            },
            &["stash", "pop", "--index", "stash@{0}"],
        ),
        (
            Action::StashDrop {
                stash: "stash@{3}".into(),
            },
            &["stash", "drop", "stash@{3}"],
        ),
        (
            Action::StashBranch {
                name: "rescued".into(),
                stash: "stash@{0}".into(),
            },
            &["stash", "branch", "rescued", "stash@{0}"],
        ),
    ];
    for (action, expected) in cases {
        assert_eq!(action.args(), expected, "{action:?}");
    }
}

#[test]
fn apply_pop_drop_and_branch_against_real_git() {
    let (t, old, _) = stashed();
    let r = Repo::open(t.git_exe(), t.path()).unwrap();

    // The older stash, as a new branch at its base.
    r.run_action(&Action::StashBranch {
        name: "rescued".into(),
        stash: "stash@{1}".into(),
    })
    .unwrap();
    assert_eq!(t.rev_parse("HEAD"), t.rev_parse("main~1"));
    assert_eq!(
        std::fs::read_to_string(t.path().join("a.txt")).unwrap(),
        "a\nmore\n"
    );
    assert!(t.path().join("new.txt").is_file());
    assert_eq!(r.stashes().unwrap().len(), 1);
    assert!(r.stashes().unwrap().iter().all(|s| s.hash != id(&old)));

    t.git(&["stash", "push", "-q", "--include-untracked", "-m", "again"]);
    t.checkout("main");
    r.run_action(&Action::StashDrop {
        stash: "stash@{0}".into(),
    })
    .unwrap();
    assert_eq!(r.stashes().unwrap().len(), 1);

    // Apply keeps the stash, pop drops it.
    r.run_action(&Action::StashApply {
        stash: "stash@{0}".into(),
        index: false,
    })
    .unwrap();
    assert_eq!(r.stashes().unwrap().len(), 1);
    t.git(&["checkout", "--", "b.txt"]);
    r.run_action(&Action::StashPop {
        stash: "stash@{0}".into(),
        index: false,
    })
    .unwrap();
    assert!(r.stashes().unwrap().is_empty());
    assert_eq!(
        std::fs::read_to_string(t.path().join("b.txt")).unwrap(),
        "b\nchanged\n"
    );
}

#[test]
fn any_of_several_refs_may_contain_a_base() {
    let mut t = TestRepo::new();
    let first = t.commit("first");
    t.branch("topic");
    t.branch("other");
    let second = t.commit("second");
    let r = Repo::open(t.git_exe(), t.path()).unwrap();
    let refs = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    assert!(
        r.any_contains(
            &id(&first),
            &refs(&["refs/heads/topic", "refs/heads/other"])
        )
        .unwrap()
    );
    assert!(
        !r.any_contains(
            &id(&second),
            &refs(&["refs/heads/topic", "refs/heads/other"])
        )
        .unwrap()
    );
    assert!(
        r.any_contains(
            &id(&second),
            &refs(&["refs/heads/topic", "refs/heads/main"])
        )
        .unwrap()
    );
    t.git(&["checkout", "-q", "--detach", "topic"]);
    assert!(!r.any_contains(&id(&second), &refs(&["HEAD"])).unwrap());
    assert!(r.any_contains(&id(&first), &refs(&["HEAD"])).unwrap());
    assert!(!r.any_contains(&id(&first), &[]).unwrap());
}

#[test]
fn has_commit_tells_whether_an_object_is_still_a_commit() {
    let (t, _, new) = stashed();
    let r = Repo::open(t.git_exe(), t.path()).unwrap();
    assert!(r.has_commit(&id(&t.rev_parse("main"))).unwrap());
    // A stash is a commit too.
    assert!(r.has_commit(&id(&new)).unwrap());
    // A commit the repo never had, as after a rebase and a gc.
    assert!(!r.has_commit(&id(&"0123456789".repeat(4))).unwrap());
    // A tree is not a commit.
    assert!(!r.has_commit(&id(&t.rev_parse("main^{tree}"))).unwrap());
}
