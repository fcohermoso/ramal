//! `ramal --rebase-todo --message` as git's editor (PRD 02, story 51): the
//! real binary, copied to a folder with a space, an accent and an
//! apostrophe, continues a rebase stopped on a conflict with another
//! message. The author stays.

use std::path::Path;

use ramal_git::{Action, OperationKind, Repo, editor_command};
use ramal_test_support::TestRepo;

#[test]
fn ramal_writes_the_message_of_a_rebase_that_continues() {
    let mut t = TestRepo::new();
    t.write("f.txt", "base\n");
    t.commit_all("base");
    t.git(&["checkout", "-q", "-b", "topic"]);
    t.write("f.txt", "topic\n");
    t.git(&["add", "-A"]);
    t.git(&[
        "commit",
        "-q",
        "--author",
        "Orig <orig@ramal.invalid>",
        "-m",
        "topic work",
    ]);
    t.git(&["checkout", "-q", "main"]);
    t.write("f.txt", "main\n");
    t.commit_all("main work");
    t.git(&["checkout", "-q", "topic"]);
    let mut rebase = t.git_exe().command(Some(t.path()));
    rebase.args(["rebase", "main"]).env("GIT_EDITOR", ":");
    assert!(t.git_exe().run(rebase).is_err());

    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("Ramal's á b");
    std::fs::create_dir(&folder).unwrap();
    let exe = folder.join(Path::new(env!("CARGO_BIN_EXE_ramal")).file_name().unwrap());
    std::fs::copy(env!("CARGO_BIN_EXE_ramal"), &exe).unwrap();

    let r = Repo::open(t.git_exe(), t.path()).unwrap();
    t.write("f.txt", "resolved\n");
    r.run_action(&Action::MarkResolved {
        path: "f.txt".into(),
    })
    .unwrap();
    let file = r.write_message("#7 written in Ramal\n\nbody\n").unwrap();
    let editor = editor_command(
        &exe,
        &["--rebase-todo", "--message", file.to_str().unwrap()],
    );
    r.run_action(&Action::ContinueEdited {
        kind: OperationKind::Rebase,
        editor,
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(
        t.git(&["log", "-1", "--format=%B|%an"]),
        "#7 written in Ramal\n\nbody\n|Orig\n"
    );
    assert!(!file.exists(), "the message is used once");
}

/// `ramal --rebase-todo <plan>` as git's sequence editor (PRD 02, story
/// 69): the real binary, in a folder with a space, an accent and an
/// apostrophe, drops a commit in the middle of the branch.
#[test]
fn ramal_writes_the_list_of_a_drop() {
    let mut t = TestRepo::new();
    for name in ["a", "b", "c"] {
        t.write(&format!("{name}.txt"), "new\n");
        t.commit_all(name);
    }
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("Ramal's á b");
    std::fs::create_dir(&folder).unwrap();
    let exe = folder.join(Path::new(env!("CARGO_BIN_EXE_ramal")).file_name().unwrap());
    std::fs::copy(env!("CARGO_BIN_EXE_ramal"), &exe).unwrap();

    let r = Repo::open(t.git_exe(), t.path()).unwrap();
    let plan = r.drop_plan(&t.rev_parse("HEAD~1")).unwrap().unwrap();
    let file = r.write_todo(&plan.todo).unwrap();
    let editor = editor_command(&exe, &["--rebase-todo", file.to_str().unwrap()]);
    r.run_action(&Action::RebaseInteractive {
        base: plan.base,
        ignore_date: false,
        editor,
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(t.git(&["log", "--format=%s"]), "c\na\n");
}
