//! Opening a folder (PRD stories 5 and 6): inside a repo it opens the root;
//! otherwise the repos below it are listed for the user to choose from.

use std::path::{Path, PathBuf};

use ramal_git::{Git, GitError, Repo};

/// How deep a folder that is not a repo is searched by default (story 6).
pub const SEARCH_DEPTH: usize = 2;

pub enum Discovery {
    /// The folder is in a repo: this one, opened at its root.
    Repo(Repo),
    /// The folder is not in a repo: the repos found below it, sorted. It
    /// may be empty.
    Repos(Vec<PathBuf>),
}

/// What opening `path` means. The repos found are canonical paths, as the
/// tabs and the state use. Folders whose name starts with a dot are not
/// searched, nor are the insides of the repos found.
pub fn discover(git: &Git, path: &Path, depth: usize) -> Result<Discovery, GitError> {
    if !path.is_dir() {
        return Err(GitError::NotARepository {
            path: path.to_path_buf(),
            stderr: "no such folder".to_string(),
        });
    }
    match Repo::open(git, path) {
        Ok(repo) => Ok(Discovery::Repo(repo)),
        Err(GitError::NotARepository { .. }) => {
            let mut found = Vec::new();
            search(path, depth, &mut found);
            found.sort();
            Ok(Discovery::Repos(found))
        }
        Err(e) => Err(e),
    }
}

fn search(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    if depth == 0 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let hidden = entry.file_name().to_string_lossy().starts_with('.');
        let path = entry.path();
        if hidden || !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        // `.git` is a folder, or a file in a worktree or submodule.
        if path.join(".git").exists() {
            found.push(dunce::canonicalize(&path).unwrap_or(path));
        } else {
            search(&path, depth - 1, found);
        }
    }
}
