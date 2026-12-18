//! Network actions (PRD 01, stories 1-3 and 9): how git is started for
//! them, the progress they report and Cancel.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ramal_git::{Action, CancelToken, Network, Progress, Repo};
use ramal_test_support::TestRepo;

fn push_tag(name: &str, remote: &str) -> Action {
    Action::PushTag {
        name: name.into(),
        remote: remote.into(),
    }
}

/// A repo with some files to send and a bare `origin`.
fn repo_with_origin() -> (TestRepo, tempfile::TempDir) {
    let mut t = TestRepo::new();
    for i in 0..20 {
        t.write(&format!("f{i}.txt"), format!("{i}\n").repeat(200));
        t.commit_all(&format!("c{i}"));
    }
    t.tag("v1");
    let dir = tempfile::tempdir().unwrap();
    let bare = dir.path().join("origin.git");
    t.git(&["init", "-q", "--bare", bare.to_str().unwrap()]);
    t.git(&["remote", "add", "origin", bare.to_str().unwrap()]);
    (t, dir)
}

fn hook(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// A forward-slash path that the `sh` of Git for Windows understands.
fn sh_path(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

#[test]
fn only_pushes_and_fetches_are_network_actions() {
    assert_eq!(push_tag("v1", "origin").network(), Some(Network::Push));
    assert_eq!(push_tag("v1", "origin").remote(), Some("origin"));
    assert_eq!(Action::DeleteTag { name: "v1".into() }.network(), None);
    assert_eq!(
        push_tag("v1", "origin").run_args(),
        ["push", "--progress", "origin", "refs/tags/v1"]
    );
    // What the user would type, without the flag.
    assert_eq!(
        push_tag("v1", "origin").command_line(),
        "git push origin refs/tags/v1"
    );
}

#[test]
fn a_push_reports_its_progress_and_runs_with_wide_columns_and_maintenance_in_the_foreground() {
    let (t, origin) = repo_with_origin();
    let seen: PathBuf = t.path().join("seen.txt");
    hook(
        &t.path().join(".git/hooks/pre-push"),
        &format!(
            "echo \"COLUMNS=$COLUMNS\" > '{f}'\n\
             echo \"gc=$(git config --get gc.autoDetach)\" >> '{f}'\n\
             echo \"maintenance=$(git config --get maintenance.autoDetach)\" >> '{f}'",
            f = sh_path(&seen)
        ),
    );
    let repo = Repo::open(t.git_exe(), t.path()).unwrap();
    let mut updates: Vec<Progress> = Vec::new();
    let out = repo
        .run_network_action(&push_tag("v1", "origin"), &CancelToken::new(), |p| {
            updates.push(p.clone())
        })
        .unwrap();
    assert!(out.contains("[new tag]"), "{out}");
    let seen = std::fs::read_to_string(seen).unwrap();
    assert_eq!(
        seen.lines().collect::<Vec<_>>(),
        ["COLUMNS=1000", "gc=false", "maintenance=false"]
    );
    let phases: Vec<&str> = updates.iter().map(|p| p.phase.as_str()).collect();
    assert!(phases.contains(&"Writing objects"), "{phases:?}");
    assert!(updates.iter().any(|p| p.done), "{updates:?}");
    let tags = t.git(&[
        "ls-remote",
        "--tags",
        origin.path().join("origin.git").to_str().unwrap(),
    ]);
    assert!(tags.contains("refs/tags/v1"), "{tags}");
}

#[test]
fn a_failure_shows_the_lines_of_git_without_the_progress() {
    let (t, _origin) = repo_with_origin();
    let repo = Repo::open(t.git_exe(), t.path()).unwrap();
    let e = repo
        .run_network_action(&push_tag("v1", "missing"), &CancelToken::new(), |_| {})
        .unwrap_err();
    assert!(!e.cancelled);
    assert_eq!(e.command, "git push missing refs/tags/v1");
    assert!(e.output.contains("fatal:"), "{}", e.output);
    assert!(!e.output.contains('\r'), "{:?}", e.output);
}

#[test]
fn cancelled_before_it_starts_it_does_not_start() {
    let (t, origin) = repo_with_origin();
    let repo = Repo::open(t.git_exe(), t.path()).unwrap();
    let cancel = CancelToken::new();
    cancel.cancel();
    let e = repo
        .run_network_action(&push_tag("v1", "origin"), &cancel, |_| {})
        .unwrap_err();
    assert!(e.cancelled);
    let tags = t.git(&[
        "ls-remote",
        "--tags",
        origin.path().join("origin.git").to_str().unwrap(),
    ]);
    assert!(tags.is_empty(), "{tags}");
}

#[test]
fn cancel_stops_the_whole_tree_at_once() {
    let (t, origin) = repo_with_origin();
    let bare = origin.path().join("origin.git");
    // The server side never ends: a hook that writes a heartbeat. It runs
    // in `receive-pack`, a grandchild of the `git push` Ramal starts.
    let beat = t.path().join("beat.txt");
    hook(
        &bare.join("hooks/pre-receive"),
        &format!(
            "cat > /dev/null\nwhile true; do echo x >> '{}'; sleep 0.1; done",
            sh_path(&beat)
        ),
    );
    let repo = Repo::open(t.git_exe(), t.path()).unwrap();
    let cancel = CancelToken::new();
    let c = cancel.clone();
    let beat_len = {
        let beat = beat.clone();
        move || std::fs::metadata(&beat).map_or(0, |m| m.len())
    };
    let watcher = {
        let beat_len = beat_len.clone();
        std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(30);
            while beat_len() < 4 && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(20));
            }
            c.cancel();
            Instant::now()
        })
    };
    let e = repo
        .run_network_action(&push_tag("v1", "origin"), &cancel, |_| {})
        .unwrap_err();
    let cancelled_at = watcher.join().unwrap();
    assert!(e.cancelled, "{e:?}");
    assert!(
        cancelled_at.elapsed() < Duration::from_secs(5),
        "it took {:?}",
        cancelled_at.elapsed()
    );
    // No process of the tree is left to write.
    let before = beat_len();
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(beat_len(), before, "the hook is still running");
    let tags = t.git(&["ls-remote", "--tags", bare.to_str().unwrap()]);
    assert!(tags.is_empty(), "{tags}");
}
