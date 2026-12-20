use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use ramal_git::{Git, GitError, GitVersion};

/// Copying an executable while another thread forks makes Linux refuse to
/// run it ("Text file busy"), so the tests of this file run one at a time.
fn serial() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// A copy of the fake git whose name gives the version it reports.
fn fake_git(version: &str) -> PathBuf {
    let src = Path::new(env!("CARGO_BIN_EXE_fake-git"));
    let ext = src
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let dst = src.with_file_name(format!("fake-git-{version}{ext}"));
    if !dst.exists() {
        std::fs::copy(src, &dst).unwrap();
    }
    dst
}

#[test]
fn git_older_than_2_31_is_rejected_with_a_typed_error() {
    let _serial = serial();
    match Git::at(&fake_git("2.30.9")) {
        Err(GitError::TooOld { found, .. }) => assert_eq!(found, GitVersion::new(2, 30, 9)),
        other => panic!("expected TooOld, got {other:?}"),
    }
    assert_eq!(
        Git::at(&fake_git("2.31.0")).unwrap().version(),
        GitVersion::new(2, 31, 0)
    );
}

#[test]
fn every_command_runs_with_c_locale_and_without_prompts() {
    let _serial = serial();
    let git = Git::at(&fake_git("2.40.0")).unwrap();
    let mut cmd = git.command(Some(Path::new(".")));
    cmd.arg("status");
    let out = git.run(cmd).unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("LC_ALL=C\n"), "{text}");
    assert!(text.contains("LANGUAGE=\n"), "{text}");
    assert!(text.contains("GIT_TERMINAL_PROMPT=0\n"), "{text}");
    assert!(
        text.contains("args=-C . --no-pager -c color.ui=never -c log.showSignature=false status"),
        "{text}"
    );
}
