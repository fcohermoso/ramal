//! The identity of each level and which one applies (PRD 04, stories 4-6),
//! with a global file of the test's own: the user's is never read or
//! written.

use ramal_core::identity::{Identity, Source, valid_value};
use ramal_git::{Action, ConfigLevel, ConfigScope, Repo};
use ramal_test_support::{GlobalConfig, TestRepo};

fn open(t: &TestRepo, global: &GlobalConfig) -> Repo {
    Repo::open(&global.git(t.git_exe()), t.path()).unwrap()
}

fn set(repo: &Repo, scope: ConfigLevel, key: &str, value: &str) {
    let action = Action::SetConfig {
        scope,
        key: key.into(),
        value: value.into(),
    };
    repo.run_action(&action).unwrap();
}

fn unset(repo: &Repo, scope: ConfigLevel, key: &str) {
    let action = Action::UnsetConfig {
        scope,
        key: key.into(),
    };
    repo.run_action(&action).unwrap();
}

#[test]
fn local_applies_over_global_and_each_level_shows_its_own() {
    let t = TestRepo::new();
    let g = GlobalConfig::new("[user]\n\tname = Global Name\n\temail = g@x\n");
    let repo = open(&t, &g);
    t.git(&["config", "--unset", "user.email"]);
    let id = Identity::read(&repo).unwrap();

    assert_eq!(id.name.local.as_deref(), Some("Ramal Test"));
    assert_eq!(id.name.global.as_deref(), Some("Global Name"));
    let applied = id.name.applied.unwrap();
    assert_eq!(
        (applied.value.as_str(), applied.from),
        ("Ramal Test", Source::Local)
    );

    assert_eq!(id.email.local, None, "Sin valor");
    let applied = id.email.applied.unwrap();
    assert_eq!(
        (applied.value.as_str(), applied.from),
        ("g@x", Source::Global)
    );
}

#[test]
fn a_value_of_an_include_applies_from_its_file() {
    let t = TestRepo::new();
    let g = GlobalConfig::new("");
    let inc = g.home().join("work.cfg");
    std::fs::write(&inc, "[user]\n\temail = work@x\n").unwrap();
    // After the [user] of .git/config: it covers the local value.
    t.git(&["config", "user.email", "mine@x"]);
    t.git(&[
        "config",
        "includeIf.gitdir:**/.path",
        &inc.to_string_lossy(),
    ]);
    let repo = open(&t, &g);
    let id = Identity::read(&repo).unwrap();

    assert_eq!(
        id.email.local.as_deref(),
        Some("mine@x"),
        "what the panel edits"
    );
    let applied = id.email.applied.unwrap();
    assert_eq!(applied.value, "work@x");
    let Source::Elsewhere { scope, file } = applied.from else {
        panic!("from the include, not from this repo");
    };
    assert_eq!(scope, ConfigScope::Local);
    assert_eq!(
        dunce::canonicalize(file.unwrap()).unwrap(),
        dunce::canonicalize(&inc).unwrap()
    );

    // Saving the local value again changes nothing that applies (story 5).
    set(&repo, ConfigLevel::Local, "user.email", "other@x");
    let id = Identity::read(&repo).unwrap();
    assert_eq!(id.email.local.as_deref(), Some("other@x"));
    assert!(matches!(
        id.email.applied.unwrap().from,
        Source::Elsewhere { .. }
    ));
}

#[test]
fn each_level_is_written_and_removed_apart() {
    let t = TestRepo::new();
    let g = GlobalConfig::new("");
    let repo = open(&t, &g);

    set(&repo, ConfigLevel::Global, "user.name", "Global Name");
    let id = Identity::read(&repo).unwrap();
    assert_eq!(id.name.local.as_deref(), Some("Ramal Test"), "untouched");
    assert_eq!(id.name.global.as_deref(), Some("Global Name"));
    assert!(
        std::fs::read_to_string(g.file())
            .unwrap()
            .contains("Global Name")
    );

    // Emptying the local value removes it: the global one applies.
    unset(&repo, ConfigLevel::Local, "user.name");
    let id = Identity::read(&repo).unwrap();
    assert_eq!(id.name.local, None);
    assert_eq!(id.name.applied.unwrap().from, Source::Global);
    assert!(
        !t.git(&["config", "--list", "--local"])
            .contains("user.name")
    );

    unset(&repo, ConfigLevel::Global, "user.name");
    let id = Identity::read(&repo).unwrap();
    assert_eq!((id.name.global, id.name.applied), (None, None));
}

#[test]
fn line_breaks_are_not_valid() {
    assert!(valid_value("Ana Belén"));
    assert!(valid_value(""));
    assert!(!valid_value("a\nb"));
    assert!(!valid_value("a\r"));
}
