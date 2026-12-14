use std::fmt;
use std::path::PathBuf;

use crate::GitVersion;
use crate::parse::ParseError;

/// Everything that can go wrong talking to git. The UI shows each variant
/// with its own message (PRD story 10 and 40).
#[derive(Debug)]
pub enum GitError {
    /// No git executable in any of the searched locations.
    NotFound { searched: Vec<PathBuf> },
    /// Git was found but `git --version` did not print a version.
    UnreadableVersion { path: PathBuf, output: String },
    /// Git is older than [`crate::MIN_GIT_VERSION`].
    TooOld { path: PathBuf, found: GitVersion },
    /// The folder is not inside a git work tree or repository.
    NotARepository { path: PathBuf, stderr: String },
    /// The repository uses an object format other than SHA-1 (e.g. SHA-256).
    UnsupportedObjectFormat { format: String },
    /// The process could not be started.
    Spawn {
        command: String,
        source: std::io::Error,
    },
    /// Git ran and failed; its output is shown as is, with the command line.
    Failed {
        command: String,
        code: Option<i32>,
        stderr: String,
    },
    /// Git's output did not have the expected shape.
    Parse(ParseError),
}

impl fmt::Display for GitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound { .. } => write!(f, "git was not found"),
            Self::UnreadableVersion { path, output } => {
                write!(
                    f,
                    "{} printed an unexpected version: {output:?}",
                    path.display()
                )
            }
            Self::TooOld { found, .. } => write!(
                f,
                "git {found} is too old; Ramal needs {} or later",
                crate::MIN_GIT_VERSION
            ),
            Self::NotARepository { path, .. } => {
                write!(f, "{} is not a git repository", path.display())
            }
            Self::UnsupportedObjectFormat { format } => {
                write!(f, "{format} repositories are not supported")
            }
            Self::Spawn { command, source } => write!(f, "could not run `{command}`: {source}"),
            Self::Failed {
                command,
                code,
                stderr,
            } => {
                write!(f, "`{command}` failed ({code:?}): {stderr}")
            }
            Self::Parse(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for GitError {}

impl From<ParseError> for GitError {
    fn from(e: ParseError) -> Self {
        Self::Parse(e)
    }
}
