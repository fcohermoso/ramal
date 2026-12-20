//! Write actions on refs (PRD stories 38, 42-44): what each one runs, and
//! the rules for new branch names.

use ramal_git::{Action, Repo, ResetMode};
use ramal_test_support::TestRepo;

fn args(a: &Action) -> Vec<String> {
    a.args()
}

#[test]
fn each_action_runs_its_git_command() {
    let cases: [(Action, &[&str]); 9] = [
        (
            Action::CheckoutBranch {
                name: "topic".into(),
            },
            &["checkout", "topic", "--"],
        ),
        (
            Action::RenameBranch {
                from: "old".into(),
                to: "new".into(),
            },
            &["branch", "-m", "old", "new"],
        ),
        (
            Action::DeleteBranch {
                name: "topic".into(),
                force: false,
            },
            &["branch", "-d", "topic"],
        ),
        (
            Action::DeleteBranch {
                name: "topic".into(),
                force: true,
            },
            &["branch", "-D", "topic"],
        ),
        (
            Action::Merge {
                rev: "topic".into(),
                no_ff: true,
                no_commit: false,
            },
            &["merge", "--no-edit", "--no-ff", "topic"],
        ),
        (
            Action::Merge {
                rev: "topic".into(),
                no_ff: false,
                no_commit: false,
            },
            &["merge", "--no-edit", "topic"],
        ),
        (
            Action::CheckoutRemote {
                remote_branch: "origin/feature/x".into(),
                name: "feature/x".into(),
            },
            &["checkout", "-b", "feature/x", "origin/feature/x", "--"],
        ),
        (
            Action::DeleteTag { name: "v1".into() },
            &["tag", "-d", "v1"],
        ),
        (
            Action::PushTag {
                name: "v1".into(),
                remote: "origin".into(),
            },
            &["push", "origin", "refs/tags/v1"],
        ),
    ];
    for (action, expected) in cases {
        assert_eq!(args(&action), expected, "{action:?}");
    }
}

#[test]
fn each_commit_action_runs_its_git_command() {
    let c = "abc1234";
    let cases: [(Action, &[&str]); 11] = [
        (
            Action::AddTag {
                name: "v1".into(),
                commit: c.into(),
                message: None,
            },
            &["tag", "v1", c],
        ),
        (
            Action::AddTag {
                name: "v1".into(),
                commit: c.into(),
                message: Some("first release".into()),
            },
            &["tag", "-a", "v1", "-m", "first release", c],
        ),
        (
            Action::CreateBranch {
                name: "topic".into(),
                commit: c.into(),
            },
            &["branch", "topic", c],
        ),
        (
            Action::CheckoutCommit { commit: c.into() },
            &["checkout", "--detach", c],
        ),
        (
            Action::CherryPick {
                commit: c.into(),
                parent: None,
                no_commit: false,
                record_origin: false,
            },
            &["cherry-pick", c],
        ),
        (
            Action::CherryPick {
                commit: c.into(),
                parent: Some(2),
                no_commit: false,
                record_origin: false,
            },
            &["cherry-pick", "-m", "2", c],
        ),
        (
            Action::Revert {
                commit: c.into(),
                parent: None,
            },
            &["revert", "--no-edit", c],
        ),
        (
            Action::Revert {
                commit: c.into(),
                parent: Some(1),
            },
            &["revert", "--no-edit", "-m", "1", c],
        ),
        (
            Action::Reset {
                commit: c.into(),
                mode: ResetMode::Soft,
            },
            &["reset", "--soft", c],
        ),
        (
            Action::Reset {
                commit: c.into(),
                mode: ResetMode::Mixed,
            },
            &["reset", "--mixed", c],
        ),
        (
            Action::Reset {
                commit: c.into(),
                mode: ResetMode::Hard,
            },
            &["reset", "--hard", c],
        ),
    ];
    for (action, expected) in cases {
        assert_eq!(args(&action), expected, "{action:?}");
    }
}

#[test]
fn tag_names_follow_check_ref_format() {
    let t = TestRepo::new();
    let r = Repo::open(t.git_exe(), t.path()).unwrap();
    for ok in ["v1", "v1.2.3", "release/2026"] {
        assert!(r.is_valid_tag_name(ok).unwrap(), "{ok}");
    }
    for bad in ["", "with space", "-v1", "a..b", "x.lock", "HEAD", "@"] {
        assert!(!r.is_valid_tag_name(bad).unwrap(), "{bad:?}");
    }
}

#[test]
fn the_command_line_is_shown_as_typed() {
    let a = Action::Merge {
        rev: "topic".into(),
        no_ff: true,
        no_commit: false,
    };
    assert_eq!(a.command_line(), "git merge --no-edit --no-ff topic");
}

#[test]
fn branch_names_follow_check_ref_format() {
    let t = TestRepo::new();
    let r = Repo::open(t.git_exe(), t.path()).unwrap();
    for ok in ["topic", "feature/x", "fix-1.2", "año"] {
        assert!(r.is_valid_branch_name(ok).unwrap(), "{ok}");
    }
    for bad in [
        "",
        "with space",
        "-leading",
        "two..dots",
        "end.",
        "a.lock",
        "tilde~",
        "colon:",
        "trailing/",
        "@",
        "HEAD",
    ] {
        assert!(!r.is_valid_branch_name(bad).unwrap(), "{bad:?}");
    }
}

#[test]
fn remotes_are_listed_by_name() {
    let mut t = TestRepo::new();
    t.commit("first");
    let r = Repo::open(t.git_exe(), t.path()).unwrap();
    assert!(r.remotes().unwrap().is_empty());
    t.git(&["remote", "add", "upstream", "https://example.invalid/u.git"]);
    t.git(&["remote", "add", "origin", "https://example.invalid/o.git"]);
    assert_eq!(r.remotes().unwrap(), ["origin", "upstream"]);
}

#[test]
fn a_failure_keeps_the_command_and_all_of_gits_output() {
    let mut t = TestRepo::new();
    t.commit("first");
    let r = Repo::open(t.git_exe(), t.path()).unwrap();
    let e = r
        .run_action(&Action::DeleteBranch {
            name: "missing".into(),
            force: false,
        })
        .unwrap_err();
    assert_eq!(e.command, "git branch -d missing");
    assert!(e.output.contains("missing"), "{}", e.output);
}
