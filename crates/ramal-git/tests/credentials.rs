//! How a network action lets git ask for credentials (PRD 01,
//! "Credenciales"): the environment git runs with, as seen by the
//! upload-pack of a local remote.

use std::path::Path;

use ramal_git::{Action, AskpassProgram, CancelToken, Prompting, Repo};
use ramal_test_support::TestRepo;

const PROGRAM: &str = "ramal-askpass-test";

/// A repo whose `origin` writes the environment it gets to `env.txt`.
fn repo_with_spy() -> (TestRepo, tempfile::TempDir) {
    let mut t = TestRepo::new();
    t.commit("first");
    let dir = tempfile::tempdir().unwrap();
    let bare = dir.path().join("origin.git");
    t.git(&["init", "-q", "--bare", bare.to_str().unwrap()]);
    t.git(&["remote", "add", "origin", bare.to_str().unwrap()]);
    t.git(&["push", "-q", "origin", "HEAD:refs/heads/main"]);
    let out = sh(&dir.path().join("env.txt"));
    t.git(&[
        "config",
        "remote.origin.uploadpack",
        &format!("env > '{out}'; git-upload-pack"),
    ]);
    (t, dir)
}

fn sh(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// Fetches with `prompting` and returns the variables git passed on.
fn fetch_env(t: &TestRepo, dir: &Path, prompting: &Prompting) -> Vec<(String, String)> {
    let repo = Repo::open(t.git_exe(), t.path()).unwrap();
    let fetch = Action::Fetch {
        remote: "origin".into(),
        prune: false,
        prune_tags: false,
    };
    repo.run_network_action_with(&fetch, &CancelToken::new(), prompting, |_| {})
        .unwrap();
    std::fs::read_to_string(dir.join("env.txt"))
        .unwrap()
        .lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn get<'a>(env: &'a [(String, String)], key: &str) -> Option<&'a str> {
    env.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

fn prompting(interactive: bool) -> Prompting {
    Prompting {
        askpass: Some(AskpassProgram {
            program: PROGRAM.into(),
            vars: vec![("RAMAL_ASKPASS_TOKEN".into(), "abc".into())],
        }),
        parent_window: Some("1234".into()),
        interactive,
    }
}

/// Whether the environment of the tests has an askpass of its own, as an
/// editor's terminal often does.
fn user_has(key: &str) -> bool {
    std::env::var_os(key).is_some_and(|v| !v.is_empty())
}

#[test]
fn a_network_action_offers_ramals_askpass_and_gcm_the_window() {
    let (t, dir) = repo_with_spy();
    let env = fetch_env(&t, dir.path(), &prompting(true));
    assert_eq!(get(&env, "RAMAL_ASKPASS_TOKEN"), Some("abc"));
    assert_eq!(get(&env, "GCM_MODAL_PARENTHWND"), Some("1234"));
    if !user_has("GCM_INTERACTIVE") {
        assert_eq!(get(&env, "GCM_INTERACTIVE"), None);
    }
    assert_eq!(get(&env, "GIT_TERMINAL_PROMPT"), Some("0"));
    if !user_has("GIT_ASKPASS") && !user_has("SSH_ASKPASS") {
        assert_eq!(get(&env, "GIT_ASKPASS"), Some(PROGRAM));
    }
    if !user_has("SSH_ASKPASS") {
        assert_eq!(get(&env, "SSH_ASKPASS"), Some(PROGRAM));
    }
    if !user_has("SSH_ASKPASS_REQUIRE") && !user_has("SSH_ASKPASS") {
        assert_eq!(get(&env, "SSH_ASKPASS_REQUIRE"), Some("force"));
    }
}

#[test]
fn core_askpass_of_the_user_is_respected() {
    let (t, dir) = repo_with_spy();
    t.git(&["config", "core.askPass", "their-askpass"]);
    let env = fetch_env(&t, dir.path(), &prompting(true));
    assert_ne!(get(&env, "GIT_ASKPASS"), Some(PROGRAM));
}

#[test]
fn the_periodic_fetch_never_asks() {
    let (t, dir) = repo_with_spy();
    t.git(&["config", "core.askPass", "their-askpass"]);
    let env = fetch_env(&t, dir.path(), &prompting(false));
    assert_eq!(get(&env, "GIT_ASKPASS"), Some(PROGRAM));
    assert_eq!(get(&env, "SSH_ASKPASS"), Some(PROGRAM));
    assert_eq!(get(&env, "SSH_ASKPASS_REQUIRE"), Some("force"));
    assert_eq!(get(&env, "GCM_INTERACTIVE"), Some("never"));
}

#[test]
fn without_an_askpass_nothing_is_added() {
    let (t, dir) = repo_with_spy();
    let env = fetch_env(&t, dir.path(), &Prompting::default());
    assert_eq!(get(&env, "RAMAL_ASKPASS_TOKEN"), None);
    assert_eq!(get(&env, "GCM_MODAL_PARENTHWND"), None);
    assert_ne!(get(&env, "GIT_ASKPASS"), Some(PROGRAM));
}
