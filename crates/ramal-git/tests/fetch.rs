//! Fetch (PRD 01, stories 10 and 11): `fetch --atomic` of one remote, with
//! Prune and Prune Tags, against `file://` remotes.

use std::path::Path;

use ramal_git::{Action, CancelToken, Network, Progress, Repo};
use ramal_test_support::TestRepo;

fn fetch(remote: &str, prune: bool, prune_tags: bool) -> Action {
    Action::Fetch {
        remote: remote.into(),
        prune,
        prune_tags,
    }
}

/// The `file://` URL of a folder, also with a Windows drive.
fn file_url(p: &Path) -> String {
    let p = p.to_string_lossy().replace('\\', "/");
    if p.starts_with('/') {
        format!("file://{p}")
    } else {
        format!("file:///{p}")
    }
}

/// A repo with `main`, `gone` and the tag `old`, and a clone of it whose
/// `origin` is a `file://` URL.
fn upstream_and_clone() -> (TestRepo, TestRepo) {
    let mut up = TestRepo::new();
    for i in 0..10 {
        up.write(&format!("f{i}.txt"), format!("{i}\n").repeat(100));
        up.commit_all(&format!("c{i}"));
    }
    up.branch("gone");
    up.tag("old");
    let local = TestRepo::new();
    local.git(&["remote", "add", "origin", &file_url(up.path())]);
    (up, local)
}

fn run(local: &TestRepo, action: &Action) -> (String, Vec<Progress>) {
    let repo = Repo::open(local.git_exe(), local.path()).unwrap();
    let mut updates = Vec::new();
    let out = repo
        .run_network_action(action, &CancelToken::new(), |p| updates.push(p.clone()))
        .unwrap();
    (out, updates)
}

fn refs(t: &TestRepo) -> Vec<String> {
    t.git(&["for-each-ref", "--format=%(refname)"])
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn a_fetch_is_an_atomic_network_action_of_one_remote() {
    let a = fetch("origin", false, false);
    assert_eq!(a.network(), Some(Network::Fetch));
    assert_eq!(a.remote(), Some("origin"));
    assert_eq!(a.command_line(), "git fetch --atomic origin");
    assert_eq!(a.run_args(), ["fetch", "--progress", "--atomic", "origin"]);
    assert_eq!(
        fetch("up", true, true).command_line(),
        "git fetch --atomic --prune --prune-tags up"
    );
    // Prune Tags alone would do nothing in git: it is left out.
    assert_eq!(
        fetch("up", false, true).command_line(),
        "git fetch --atomic up"
    );
}

#[test]
fn a_fetch_brings_the_branches_and_tags_of_the_remote_with_its_progress() {
    let (up, local) = upstream_and_clone();
    let (_, updates) = run(&local, &fetch("origin", false, false));
    let r = refs(&local);
    assert!(r.contains(&"refs/remotes/origin/main".to_string()), "{r:?}");
    assert!(r.contains(&"refs/remotes/origin/gone".to_string()), "{r:?}");
    assert!(r.contains(&"refs/tags/old".to_string()), "{r:?}");
    assert_eq!(local.rev_parse("origin/main"), up.rev_parse("main"));
    assert!(!updates.is_empty(), "no progress");
}

#[test]
fn prune_drops_the_branches_gone_from_the_remote_and_prune_tags_the_tags() {
    let (up, local) = upstream_and_clone();
    run(&local, &fetch("origin", false, false));
    up.git(&["branch", "-D", "gone"]);
    up.git(&["tag", "-d", "old"]);

    run(&local, &fetch("origin", false, false));
    let r = refs(&local);
    assert!(r.contains(&"refs/remotes/origin/gone".to_string()), "{r:?}");

    run(&local, &fetch("origin", true, false));
    let r = refs(&local);
    assert!(
        !r.contains(&"refs/remotes/origin/gone".to_string()),
        "{r:?}"
    );
    assert!(r.contains(&"refs/tags/old".to_string()), "{r:?}");

    run(&local, &fetch("origin", true, true));
    let r = refs(&local);
    assert!(!r.contains(&"refs/tags/old".to_string()), "{r:?}");
}

#[test]
fn a_failed_fetch_says_what_git_said() {
    let (_up, local) = upstream_and_clone();
    let repo = Repo::open(local.git_exe(), local.path()).unwrap();
    let e = repo
        .run_network_action(&fetch("missing", false, false), &CancelToken::new(), |_| {})
        .unwrap_err();
    assert!(!e.cancelled);
    assert_eq!(e.command, "git fetch --atomic missing");
    assert!(e.output.contains("fatal:"), "{}", e.output);
}
