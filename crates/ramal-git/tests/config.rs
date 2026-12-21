//! Reading and writing the identity with `git config` (PRD 04, stories
//! 4-6), with a global file of the test's own: the user's is never read
//! or written.

use std::path::{Path, PathBuf};

use ramal_git::{Action, ConfigLevel, ConfigScope, Repo, parse_config};
use ramal_test_support::TestRepo;

/// The repo of `t`, with `global` as its global file and no system file.
fn open(t: &TestRepo, global: &Path) -> Repo {
    let git = t
        .git_exe()
        .clone()
        .with_env("GIT_CONFIG_GLOBAL", global)
        .with_env("GIT_CONFIG_NOSYSTEM", "1");
    Repo::open(&git, t.path()).unwrap()
}

/// A global file next to the repo, not in it.
fn global_file(text: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("gitconfig");
    std::fs::write(&file, text).unwrap();
    (dir, file)
}

fn values(repo: &Repo, key: &str) -> Vec<(ConfigScope, Option<String>)> {
    repo.read_config()
        .unwrap()
        .effective
        .into_iter()
        .filter(|e| e.key == key)
        .map(|e| (e.scope, e.value))
        .collect()
}

#[test]
fn parses_records_with_and_without_value() {
    let out = b"global\0file:C:/u/.gitconfig\0user.name\nAna B\0local\0file:.git/config\0core.bare\0local\0file:.git/config\0user.email\na\nb\0";
    let e = parse_config(out).unwrap();
    assert_eq!(e.len(), 3);
    assert_eq!(e[0].scope, ConfigScope::Global);
    assert_eq!(e[0].file(), Some("C:/u/.gitconfig"));
    assert_eq!(e[0].value.as_deref(), Some("Ana B"));
    assert_eq!(
        (e[1].key.as_str(), e[1].value.as_deref()),
        ("core.bare", None)
    );
    assert_eq!(
        e[2].value.as_deref(),
        Some("a\nb"),
        "a value of several lines"
    );
    assert!(parse_config(b"").unwrap().is_empty());
}

#[test]
fn reads_local_global_and_an_include_with_where_each_comes_from() {
    let t = TestRepo::new();
    let (_g, global) = global_file("[user]\n\tname = Global Name\n\temail = g@x\n");
    let inc = t.path().join("..").join(format!(
        "inc-{}.cfg",
        t.path().file_name().unwrap().to_string_lossy()
    ));
    std::fs::write(&inc, "[user]\n\tname = From Include\n").unwrap();
    t.git(&["config", "--unset", "user.email"]);
    t.git(&["config", "include.path", &inc.to_string_lossy()]);
    let repo = open(&t, &global);
    let c = repo.read_config().unwrap();

    let applied = c.applied("user.name").unwrap();
    assert_eq!(applied.value.as_deref(), Some("From Include"));
    assert_eq!(
        applied.scope,
        ConfigScope::Local,
        "an include of .git/config is local"
    );
    assert!(applied.file().unwrap().ends_with(".cfg"));
    // Without includes: what each file says itself.
    let local = c.own_value(ConfigLevel::Local, "user.name").unwrap();
    assert_eq!(local.value.as_deref(), Some("Ramal Test"));
    let global_name = c.own_value(ConfigLevel::Global, "user.name").unwrap();
    assert_eq!(global_name.value.as_deref(), Some("Global Name"));
    assert_eq!(c.applied("user.email").unwrap().scope, ConfigScope::Global);
    std::fs::remove_file(inc).unwrap();
}

#[test]
fn nothing_set_is_an_empty_list() {
    let t = TestRepo::new();
    t.git(&["config", "--unset", "user.name"]);
    t.git(&["config", "--unset", "user.email"]);
    let (_g, global) = global_file("");
    let c = open(&t, &global).read_config().unwrap();
    assert!(c.applied("user.name").is_none());
    assert!(c.own_value(ConfigLevel::Global, "user.email").is_none());
}

#[test]
fn set_and_unset_touch_only_their_level() {
    let t = TestRepo::new();
    let (_g, global) = global_file("[user]\n\tname = Global Name\n");
    let repo = open(&t, &global);
    let set = |scope, value: &str| Action::SetConfig {
        scope,
        key: "user.name".into(),
        value: value.into(),
    };
    repo.run_action(&set(ConfigLevel::Global, "-Dash Global"))
        .unwrap();
    repo.run_action(&set(ConfigLevel::Local, "Local Name"))
        .unwrap();
    assert_eq!(
        values(&repo, "user.name"),
        [
            (ConfigScope::Global, Some("-Dash Global".into())),
            (ConfigScope::Local, Some("Local Name".into())),
        ]
    );
    let unset = |scope| Action::UnsetConfig {
        scope,
        key: "user.name".into(),
    };
    repo.run_action(&unset(ConfigLevel::Local)).unwrap();
    assert_eq!(
        values(&repo, "user.name"),
        [(ConfigScope::Global, Some("-Dash Global".into()))],
        "the global one stays"
    );
    repo.run_action(&unset(ConfigLevel::Global)).unwrap();
    assert!(values(&repo, "user.name").is_empty());
}

#[test]
fn set_replaces_a_key_written_twice() {
    let t = TestRepo::new();
    t.git(&["config", "--add", "user.name", "Second"]);
    let (_g, global) = global_file("");
    let repo = open(&t, &global);
    repo.run_action(&Action::SetConfig {
        scope: ConfigLevel::Local,
        key: "user.name".into(),
        value: "Only".into(),
    })
    .unwrap();
    assert_eq!(
        values(&repo, "user.name"),
        [(ConfigScope::Local, Some("Only".into()))]
    );
}

#[test]
fn the_command_lines_are_the_old_syntax() {
    let set = Action::SetConfig {
        scope: ConfigLevel::Global,
        key: "user.email".into(),
        value: "a b@c".into(),
    };
    assert_eq!(
        set.command_line(),
        r#"git config --global --replace-all user.email "a b@c""#
    );
    let unset = Action::UnsetConfig {
        scope: ConfigLevel::Local,
        key: "user.name".into(),
    };
    assert_eq!(
        unset.command_line(),
        "git config --local --unset-all user.name"
    );
    assert!(set.network().is_none());
}
