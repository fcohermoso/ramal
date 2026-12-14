//! Opening a repository: its root, and the checks that must pass first.

use std::path::{Path, PathBuf};

use crate::{Git, GitError, ParseError, Refs, parse_show_ref, show_ref_command};

/// A SHA-1 repository with a work tree, opened at its root.
#[derive(Clone, Debug)]
pub struct Repo {
    git: Git,
    root: PathBuf,
}

impl Repo {
    /// Opens the repository that contains `path` (PRD story 5) and rejects
    /// what Ramal does not support (story 10).
    pub fn open(git: &Git, path: &Path) -> Result<Self, GitError> {
        let mut cmd = git.command(Some(path));
        cmd.args(["rev-parse", "--show-object-format", "--show-toplevel"]);
        let out = git.run(cmd).map_err(|e| match e {
            GitError::Failed { stderr, .. } if stderr.contains("not a git repository") => {
                GitError::NotARepository {
                    path: path.to_path_buf(),
                    stderr,
                }
            }
            e => e,
        })?;
        let (format, root) = parse_rev_parse(&out.stdout)?;
        if format != "sha1" {
            return Err(GitError::UnsupportedObjectFormat { format });
        }
        Ok(Self {
            git: git.clone(),
            root,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn git(&self) -> &Git {
        &self.git
    }

    /// HEAD, branches, remote branches and tags. `git show-ref` exits with 1
    /// when there are no refs at all, which is not an error here.
    pub fn refs(&self) -> Result<Refs, GitError> {
        match self.git.run(show_ref_command(&self.git, &self.root)) {
            Ok(out) => Ok(parse_show_ref(&out.stdout)?),
            Err(GitError::Failed {
                code: Some(1),
                stderr,
                ..
            }) if stderr.trim().is_empty() => Ok(Refs::default()),
            Err(e) => Err(e),
        }
    }
}

/// `<object format>\n<top level>\n`.
fn parse_rev_parse(out: &[u8]) -> Result<(String, PathBuf), ParseError> {
    let err = || ParseError::new("rev-parse output", out);
    let text = std::str::from_utf8(out).map_err(|_| err())?;
    let mut lines = text.lines();
    let format = lines.next().ok_or_else(err)?.trim().to_string();
    let root = lines.next().ok_or_else(err)?.trim();
    if root.is_empty() {
        return Err(err());
    }
    Ok((format, PathBuf::from(root)))
}
