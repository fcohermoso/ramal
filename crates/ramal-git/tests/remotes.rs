//! The remotes of the repository settings (PRD 04, stories 7-14): add,
//! edit with rename, remove and prune, against `file://` remotes, and
//! hiding the branches of a remote in the log.

use std::path::Path;

use ramal_git::{Action, LogOptions, LogReader, LogScope, Network, Repo, log_command};
use ramal_test_support::TestRepo;

/// The `file://` URL of a folder, also with a Windows drive.
fn file_url(p: &Path) -> String {
    let p = p.to_string_lossy().replace('\\', "/");
    if p.starts_with('/') {
        format!("file://{p}")
    } else {
        format!("file:///{p}")
    }
}

fn open(t: &TestRepo) -> Repo {
    Repo::open(t.git_exe(), t.path()).unwrap()
}

/// What `.git/config` of `t` says for `key`, every value.
fn config(t: &TestRepo, key: &str) -> Vec<String> {
    let out = t.git(&["config", "--local", "--list"]);
    out.lines()
        .filter_map(|l| l.strip_prefix(&format!("{key}=")))
        .map(str::to_string)
        .collect()
}

fn add(name: &str, fetch: &str, push: Option<&str>) -> Action {
    Action::AddRemote {
        name: name.into(),
        fetch: fetch.into(),
        push: push.map(str::to_string),
    }
}

fn edit(name: &str, new_name: &str, fetch: &str, push: Option<&str>) -> Action {
    Action::EditRemote {
        name: name.into(),
        new_name: new_name.into(),
        fetch: fetch.into(),
        push: push.map(str::to_string),
    }
}

#[test]
fn adds_a_remote_with_and_without_a_push_url() {
    let t = TestRepo::new();
    let repo = open(&t);
    repo.run_action(&add("origin", "https://h/a.git", None))
        .unwrap();
    assert_eq!(config(&t, "remote.origin.url"), ["https://h/a.git"]);
    assert!(config(&t, "remote.origin.pushurl").is_empty());

    repo.run_action(&add("up", "https://h/b.git", Some("git@h:b.git")))
        .unwrap();
    assert_eq!(config(&t, "remote.up.url"), ["https://h/b.git"]);
    assert_eq!(config(&t, "remote.up.pushurl"), ["git@h:b.git"]);
    assert_eq!(repo.remotes().unwrap(), ["origin", "up"]);
}

#[test]
fn adding_a_remote_that_exists_fails_with_the_command() {
    let t = TestRepo::new();
    let repo = open(&t);
    repo.run_action(&add("origin", "https://h/a.git", None))
        .unwrap();
    let e = repo
        .run_action(&add("origin", "https://h/b.git", None))
        .unwrap_err();
    assert!(e.command.starts_with("git remote add"), "{}", e.command);
    assert!(!e.output.is_empty());
}

#[test]
fn editing_renames_and_the_branches_follow_the_new_name() {
    let mut t = TestRepo::new();
    t.commit("first");
    let repo = open(&t);
    repo.run_action(&add("origin", "https://h/a.git", Some("git@h:a.git")))
        .unwrap();
    t.git(&["config", "branch.main.remote", "origin"]);
    t.git(&["config", "branch.main.merge", "refs/heads/main"]);
    t.remote_branch("main", "HEAD");

    repo.run_action(&edit("origin", "upstream", "https://h/c.git", None))
        .unwrap();
    assert_eq!(repo.remotes().unwrap(), ["upstream"]);
    assert_eq!(config(&t, "remote.upstream.url"), ["https://h/c.git"]);
    assert!(
        config(&t, "remote.upstream.pushurl").is_empty(),
        "an empty push URL uses the fetch one again"
    );
    assert_eq!(config(&t, "branch.main.remote"), ["upstream"]);
    assert_eq!(
        t.rev_parse("refs/remotes/upstream/main"),
        t.rev_parse("HEAD"),
        "its remote branches move with it"
    );
}

#[test]
fn editing_without_a_push_url_when_there_was_none_works() {
    let t = TestRepo::new();
    let repo = open(&t);
    repo.run_action(&add("origin", "https://h/a.git", None))
        .unwrap();
    repo.run_action(&edit("origin", "origin", "https://h/b.git", None))
        .unwrap();
    assert_eq!(config(&t, "remote.origin.url"), ["https://h/b.git"]);

    repo.run_action(&edit(
        "origin",
        "origin",
        "https://h/b.git",
        Some("git@h:p.git"),
    ))
    .unwrap();
    assert_eq!(config(&t, "remote.origin.pushurl"), ["git@h:p.git"]);
}

#[test]
fn renaming_with_a_refspec_of_its_own_says_what_git_warns() {
    let t = TestRepo::new();
    let repo = open(&t);
    repo.run_action(&add("origin", "https://h/a.git", None))
        .unwrap();
    t.git(&[
        "config",
        "--replace-all",
        "remote.origin.fetch",
        "+refs/heads/main:refs/remotes/mine/main",
    ]);
    let out = repo
        .run_action(&edit("origin", "other", "https://h/a.git", None))
        .unwrap();
    assert!(out.contains("refspec"), "{out}");
}

#[test]
fn removing_a_remote_stops_its_branches_following_it() {
    let mut t = TestRepo::new();
    t.commit("first");
    let repo = open(&t);
    repo.run_action(&add("origin", "https://h/a.git", None))
        .unwrap();
    t.git(&["config", "branch.main.remote", "origin"]);
    t.git(&["config", "branch.main.merge", "refs/heads/main"]);
    t.remote_branch("main", "HEAD");

    repo.run_action(&Action::RemoveRemote {
        name: "origin".into(),
    })
    .unwrap();
    assert!(repo.remotes().unwrap().is_empty());
    assert!(config(&t, "branch.main.remote").is_empty());
    assert!(
        repo.refs()
            .unwrap()
            .refs
            .iter()
            .all(|r| r.name != "origin/main")
    );
}

#[test]
fn prune_removes_the_remote_branches_gone_from_the_remote() {
    let mut up = TestRepo::new();
    up.commit("first");
    up.branch("gone");
    let local = TestRepo::new();
    let repo = open(&local);
    repo.run_action(&add("origin", &file_url(up.path()), None))
        .unwrap();
    repo.run_action(&Action::Fetch {
        remote: "origin".into(),
        prune: false,
        prune_tags: false,
    })
    .unwrap();
    up.git(&["branch", "-D", "gone"]);
    let names =
        |r: &Repo| -> Vec<String> { r.refs().unwrap().refs.into_iter().map(|r| r.name).collect() };
    assert!(names(&repo).contains(&"origin/gone".to_string()));

    let prune = Action::PruneRemote {
        name: "origin".into(),
    };
    assert_eq!(prune.network(), Some(Network::Fetch));
    assert_eq!(prune.remote(), Some("origin"));
    assert!(
        !prune.run_args().contains(&"--progress".to_string()),
        "git remote prune has no --progress"
    );
    repo.run_action(&prune).unwrap();
    let after = names(&repo);
    assert!(!after.contains(&"origin/gone".to_string()), "{after:?}");
    assert!(after.contains(&"origin/main".to_string()), "{after:?}");
}

#[test]
fn the_name_of_a_remote_is_checked_as_git_does() {
    let t = TestRepo::new();
    let repo = open(&t);
    for ok in ["origin", "up-stream", "a/b", "fork.2"] {
        assert!(repo.is_valid_remote_name(ok).unwrap(), "{ok}");
    }
    for bad in ["", "-x", "a b", "a..b", "a:b", "x.lock", "a*", "~x", "/a"] {
        assert!(!repo.is_valid_remote_name(bad).unwrap(), "{bad:?}");
    }
}

#[test]
fn the_log_leaves_out_the_branches_of_hidden_remotes() {
    let mut t = TestRepo::new();
    let first = t.commit("first");
    t.commit("second");
    t.git(&["reset", "-q", "--hard", &first]);
    let second = t.git(&["rev-parse", "HEAD@{1}"]);
    let second = second.trim();
    t.git(&["update-ref", "refs/remotes/origin/feat/x", second]);
    t.git(&["update-ref", "refs/remotes/up/main", &first]);

    let subjects = |hidden: Vec<String>| {
        let scope = LogScope::All {
            tags: true,
            remotes: true,
            hidden_remotes: hidden,
            also: Vec::new(),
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
    assert_eq!(subjects(vec![]), ["second", "first"]);
    assert_eq!(subjects(vec!["origin".into()]), ["first"]);
    assert_eq!(subjects(vec!["up".into()]), ["second", "first"]);
}
