//! The menu of the uncommitted changes row (PRD 01, stories 43-46): Stash
//! with an optional message and the untracked files or not, Reset Mixed
//! or Hard of HEAD, and Clean of the untracked files, never the ignored
//! ones, with what it would remove counted first.

use ramal_git::{Action, Repo, ResetMode, count_untracked, status_command};
use ramal_test_support::TestRepo;

/// `a.txt` committed and changed, `new.txt` and `dir/inner.txt` untracked,
/// `build.log` ignored.
fn dirty() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("a.txt", "a\n");
    t.write(".gitignore", "*.log\n");
    t.commit_all("first");
    t.write("a.txt", "a\nchanged\n");
    t.write("new.txt", "new\n");
    t.write("dir/inner.txt", "inner\n");
    t.write("build.log", "log\n");
    t
}

fn open(t: &TestRepo) -> Repo {
    Repo::open(t.git_exe(), t.path()).unwrap()
}

fn read(t: &TestRepo, path: &str) -> String {
    std::fs::read_to_string(t.path().join(path)).unwrap()
}

#[test]
fn each_action_runs_its_git_command() {
    let cases: [(Action, &[&str]); 5] = [
        (
            Action::StashPush {
                message: None,
                untracked: false,
            },
            &["stash", "push"],
        ),
        (
            Action::StashPush {
                message: Some("half done".into()),
                untracked: true,
            },
            &["stash", "push", "--include-untracked", "-m", "half done"],
        ),
        (
            Action::Reset {
                commit: "HEAD".into(),
                mode: ResetMode::Mixed,
            },
            &["reset", "--mixed", "HEAD"],
        ),
        (
            Action::Reset {
                commit: "HEAD".into(),
                mode: ResetMode::Hard,
            },
            &["reset", "--hard", "HEAD"],
        ),
        (Action::Clean, &["clean", "-fd"]),
    ];
    for (action, expected) in cases {
        assert_eq!(action.args(), expected, "{action:?}");
    }
}

#[test]
fn stash_keeps_the_untracked_files_unless_asked() {
    let t = dirty();
    let r = open(&t);
    r.run_action(&Action::StashPush {
        message: None,
        untracked: false,
    })
    .unwrap();
    assert_eq!(read(&t, "a.txt"), "a\n");
    assert!(t.path().join("new.txt").is_file());
    let stashes = r.stashes().unwrap();
    assert_eq!(stashes.len(), 1);
    assert!(stashes[0].message.starts_with("WIP on main"));
    assert_eq!(stashes[0].untracked, None);

    r.run_action(&Action::StashPush {
        message: Some("the rest".into()),
        untracked: true,
    })
    .unwrap();
    assert!(!t.path().join("new.txt").exists());
    assert!(!t.path().join("dir").exists());
    // Ignored files stay.
    assert!(t.path().join("build.log").is_file());
    let stashes = r.stashes().unwrap();
    assert_eq!(stashes[0].message, "On main: the rest");
    assert!(stashes[0].untracked.is_some());
}

#[test]
fn reset_mixed_unstages_and_reset_hard_discards() {
    let t = dirty();
    t.git(&["add", "a.txt"]);
    let r = open(&t);
    r.run_action(&Action::Reset {
        commit: "HEAD".into(),
        mode: ResetMode::Mixed,
    })
    .unwrap();
    assert_eq!(t.git(&["diff", "--cached", "--name-only"]), "");
    assert_eq!(read(&t, "a.txt"), "a\nchanged\n");

    r.run_action(&Action::Reset {
        commit: "HEAD".into(),
        mode: ResetMode::Hard,
    })
    .unwrap();
    assert_eq!(read(&t, "a.txt"), "a\n");
    // Hard leaves the untracked files alone.
    assert!(t.path().join("new.txt").is_file());
}

#[test]
fn clean_counts_first_and_never_removes_ignored_files() {
    let t = dirty();
    let r = open(&t);
    let mut planned = r.clean_preview().unwrap();
    planned.sort();
    // A folder counts once, as git says it.
    assert_eq!(planned, ["dir/", "new.txt"]);
    // Counting removes nothing.
    assert!(t.path().join("new.txt").is_file());

    r.run_action(&Action::Clean).unwrap();
    assert!(!t.path().join("new.txt").exists());
    assert!(!t.path().join("dir").exists());
    assert!(t.path().join("build.log").is_file());
    assert_eq!(read(&t, "a.txt"), "a\nchanged\n");
    assert!(r.clean_preview().unwrap().is_empty());
}

#[test]
fn the_status_tells_the_untracked_files_apart() {
    let t = dirty();
    let git = t.git_exe();
    let out = git.run(status_command(git, t.path())).unwrap();
    // One by one, as the row counts them.
    assert_eq!(count_untracked(&out.stdout), 2);
    assert_eq!(ramal_git::count_status_entries(&out.stdout), 3);
}
