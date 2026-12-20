//! `ramal --rebase-todo` (PRD 02, "Operación en curso" and "Rebase y
//! Drop"): the plan and the message are copied over the file git gives,
//! the message only once.

use std::ffi::OsString;

use ramal_core::rebase_todo::{is_rebase_todo, run, without_help};

fn args(a: &[&std::path::Path]) -> Vec<OsString> {
    a.iter().map(|p| p.as_os_str().to_owned()).collect()
}

#[test]
fn only_its_flag_runs_it() {
    assert!(is_rebase_todo(&[OsString::from("--rebase-todo")]));
    assert!(!is_rebase_todo(&[OsString::from("C:/repo")]));
    assert!(!is_rebase_todo(&[]));
}

#[test]
fn the_plan_is_copied_over_the_list_of_git() {
    let dir = tempfile::tempdir().unwrap();
    let (plan, todo) = (dir.path().join("plan"), dir.path().join("git-rebase-todo"));
    std::fs::write(&plan, "pick a\ndrop b\n").unwrap();
    std::fs::write(&todo, "pick a\npick b\n# help\n").unwrap();
    let flag = std::path::Path::new("--rebase-todo");
    assert_eq!(run(&args(&[flag, &plan, &todo])), 0);
    assert_eq!(std::fs::read_to_string(&todo).unwrap(), "pick a\ndrop b\n");
    // The plan stays: git may ask for it again only if it starts again.
    assert!(plan.exists());
}

#[test]
fn the_message_is_used_once_and_then_git_keeps_its_own_without_help() {
    let dir = tempfile::tempdir().unwrap();
    let (msg, edit) = (dir.path().join("msg"), dir.path().join("COMMIT_EDITMSG"));
    std::fs::write(&msg, "#12 is the issue\n").unwrap();
    std::fs::write(
        &edit,
        "old\n\n# Please enter the commit message for your changes.\n",
    )
    .unwrap();
    let flag = std::path::Path::new("--rebase-todo");
    let message = std::path::Path::new("--message");
    assert_eq!(run(&args(&[flag, message, &msg, &edit])), 0);
    assert_eq!(
        std::fs::read_to_string(&edit).unwrap(),
        "#12 is the issue\n"
    );
    assert!(!msg.exists());

    std::fs::write(
        &edit,
        "next\n\n; Please enter the commit message for your changes. Lines starting\n; with ';' will be ignored\n#1 stays\n",
    )
    .unwrap();
    assert_eq!(run(&args(&[flag, message, &msg, &edit])), 0);
    assert_eq!(
        std::fs::read_to_string(&edit).unwrap(),
        "next\n\n#1 stays\n"
    );
}

#[test]
fn without_help_leaves_a_message_without_it_alone() {
    assert_eq!(without_help("#1\n"), "#1\n");
}

#[test]
fn a_missing_plan_stops_git() {
    let dir = tempfile::tempdir().unwrap();
    let todo = dir.path().join("git-rebase-todo");
    std::fs::write(&todo, "pick a\n").unwrap();
    let flag = std::path::Path::new("--rebase-todo");
    let missing = dir.path().join("missing");
    assert_ne!(run(&args(&[flag, &missing, &todo])), 0);
    assert_ne!(run(&args(&[flag])), 0);
}
