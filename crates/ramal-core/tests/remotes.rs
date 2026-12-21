//! The remotes the repository settings list (PRD 04, stories 7-14), with a
//! global file of the test's own, and the names Ramal keeps of them.

use std::collections::BTreeSet;

use ramal_core::remotes::{Remote, forget_gone, rename_hidden};
use ramal_git::Repo;
use ramal_test_support::{GlobalConfig, TestRepo};

fn open(t: &TestRepo, global: &GlobalConfig) -> Repo {
    Repo::open(&global.git(t.git_exe()), t.path()).unwrap()
}

#[test]
fn lists_each_remote_with_its_urls_and_the_branches_that_follow_it() {
    let t = TestRepo::new();
    let g = GlobalConfig::new("[branch \"main\"]\n\tremote = elsewhere\n");
    t.git(&["remote", "add", "origin", "https://h/a.git"]);
    t.git(&["remote", "add", "my.fork", "git@h:me/a.git"]);
    t.git(&["remote", "set-url", "--push", "my.fork", "ssh://h/push.git"]);
    t.git(&["config", "branch.main.remote", "origin"]);
    t.git(&["config", "branch.feat/x.remote", "origin"]);
    t.git(&["config", "branch.other.remote", "my.fork"]);

    let remotes = Remote::read(&open(&t, &g)).unwrap();
    assert_eq!(
        remotes,
        [
            Remote {
                name: "origin".into(),
                fetch: "https://h/a.git".into(),
                push: None,
                followers: vec!["main".into(), "feat/x".into()],
            },
            Remote {
                name: "my.fork".into(),
                fetch: "git@h:me/a.git".into(),
                push: Some("ssh://h/push.git".into()),
                followers: vec!["other".into()],
            },
        ],
        "the local value of branch.main.remote applies over the global one"
    );
}

#[test]
fn a_repo_without_remotes_lists_none() {
    let t = TestRepo::new();
    let g = GlobalConfig::new("");
    assert!(Remote::read(&open(&t, &g)).unwrap().is_empty());
}

#[test]
fn the_url_is_the_one_written_not_the_one_insteadof_gives() {
    let t = TestRepo::new();
    let g = GlobalConfig::new("[url \"https://github.com/\"]\n\tinsteadOf = gh:\n");
    t.git(&["remote", "add", "origin", "gh:me/a"]);
    let remotes = Remote::read(&open(&t, &g)).unwrap();
    assert_eq!(remotes[0].fetch, "gh:me/a");
}

#[test]
fn hidden_names_of_remotes_that_are_gone_are_forgotten() {
    let mut hidden: BTreeSet<String> = ["origin", "gone"].map(String::from).into();
    assert!(forget_gone(&mut hidden, &["origin".into(), "up".into()]));
    assert_eq!(hidden, ["origin".to_string()].into());
    assert!(!forget_gone(&mut hidden, &["origin".into()]));
}

#[test]
fn a_renamed_remote_keeps_its_eye() {
    let mut hidden: BTreeSet<String> = ["origin".to_string()].into();
    rename_hidden(&mut hidden, "origin", "upstream");
    assert_eq!(hidden, ["upstream".to_string()].into());
    rename_hidden(&mut hidden, "other", "x");
    assert_eq!(hidden, ["upstream".to_string()].into());
}
