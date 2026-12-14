use std::ffi::OsString;
use std::path::PathBuf;

use ramal_git::{Candidate, Git, GitError, LocateEnv, MIN_GIT_VERSION, Platform};

fn paths(c: &[Candidate]) -> Vec<String> {
    c.iter()
        .map(|c| {
            let p = c.path.to_string_lossy().replace('\\', "/");
            if c.requires_xcode_tools {
                format!("{p} (xcode)")
            } else {
                p
            }
        })
        .collect()
}

#[test]
fn windows_searches_user_path_then_path_then_git_for_windows_locations() {
    let env = LocateEnv {
        platform: Platform::Windows,
        user_path: Some(PathBuf::from(r"D:\tools\git.exe")),
        path_var: Some(OsString::from(r"C:\bin;C:\Git\cmd")),
        program_files: Some(PathBuf::from(r"C:\Program Files")),
        program_files_x86: Some(PathBuf::from(r"C:\Program Files (x86)")),
        local_app_data: Some(PathBuf::from(r"C:\Users\u\AppData\Local")),
    };
    assert_eq!(
        paths(&env.candidates()),
        [
            "D:/tools/git.exe",
            "C:/bin/git.exe",
            "C:/Git/cmd/git.exe",
            "C:/Program Files/Git/cmd/git.exe",
            "C:/Program Files (x86)/Git/cmd/git.exe",
            "C:/Users/u/AppData/Local/Programs/Git/cmd/git.exe",
        ]
    );
}

#[test]
fn macos_prefers_homebrew_and_guards_the_xcode_shim() {
    let env = LocateEnv {
        platform: Platform::MacOs,
        user_path: None,
        path_var: Some(OsString::from("/usr/bin:/opt/homebrew/bin")),
        program_files: None,
        program_files_x86: None,
        local_app_data: None,
    };
    assert_eq!(
        paths(&env.candidates()),
        [
            "/usr/bin/git (xcode)",
            "/opt/homebrew/bin/git",
            "/usr/local/bin/git",
        ]
    );
}

#[test]
fn unknown_location_is_a_typed_not_found_error() {
    let env = LocateEnv {
        platform: Platform::Other,
        user_path: Some(PathBuf::from("/definitely/not/here/git")),
        path_var: None,
        program_files: None,
        program_files_x86: None,
        local_app_data: None,
    };
    match Git::locate_in(&env) {
        Err(GitError::NotFound { searched }) => {
            assert_eq!(searched, [PathBuf::from("/definitely/not/here/git")])
        }
        other => panic!("expected NotFound, got {other:?}"),
    }
}

#[test]
fn system_git_is_found_and_new_enough() {
    let git = Git::locate(None).expect("git must be installed to run the tests");
    assert!(git.version() >= MIN_GIT_VERSION);
    assert!(git.path().is_file());
}
