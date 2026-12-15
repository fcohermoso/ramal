//! Write actions (PRD stories 41-44): each one is a single git command.
//! The action queue in `ramal-core` runs them one at a time.

use std::process::Command;

use crate::{Git, GitError, Repo};

/// A write that Ramal can run on a repo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    CheckoutBranch {
        name: String,
    },
    RenameBranch {
        from: String,
        to: String,
    },
    DeleteBranch {
        name: String,
        force: bool,
    },
    /// Merge into the current branch. `--no-edit` keeps git from opening
    /// an editor for the merge message.
    Merge {
        rev: String,
        no_ff: bool,
    },
    /// A new local branch that tracks `remote_branch` (`origin/x`).
    CheckoutRemote {
        remote_branch: String,
        name: String,
    },
    DeleteTag {
        name: String,
    },
    PushTag {
        name: String,
        remote: String,
    },
}

impl Action {
    /// The arguments after `git`.
    pub fn args(&self) -> Vec<String> {
        let v = |a: &[&str]| a.iter().map(|s| (*s).to_string()).collect();
        match self {
            Self::CheckoutBranch { name } => v(&["checkout", name, "--"]),
            Self::RenameBranch { from, to } => v(&["branch", "-m", from, to]),
            Self::DeleteBranch { name, force } => {
                v(&["branch", if *force { "-D" } else { "-d" }, name])
            }
            Self::Merge { rev, no_ff } => {
                let mut a = v(&["merge", "--no-edit"]);
                if *no_ff {
                    a.push("--no-ff".into());
                }
                a.push(rev.clone());
                a
            }
            Self::CheckoutRemote {
                remote_branch,
                name,
            } => v(&["checkout", "-b", name, remote_branch, "--"]),
            Self::DeleteTag { name } => v(&["tag", "-d", name]),
            // The full ref, in case a branch has the same name.
            Self::PushTag { name, remote } => {
                vec!["push".into(), remote.clone(), format!("refs/tags/{name}")]
            }
        }
    }

    /// What the user would type, shown when the action fails (story 40).
    pub fn command_line(&self) -> String {
        let mut line = String::from("git");
        for a in self.args() {
            line.push(' ');
            if a.is_empty() || a.contains([' ', '"', '\'']) {
                line.push_str(&format!("{a:?}"));
            } else {
                line.push_str(&a);
            }
        }
        line
    }

    fn command(&self, git: &Git, repo: &Repo) -> Command {
        let mut cmd = git.command(Some(repo.root()));
        cmd.args(self.args());
        cmd
    }
}

/// An action that git refused: the command as typed and everything git
/// printed, stdout and stderr, as is (story 40).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionError {
    pub command: String,
    pub output: String,
}

impl std::fmt::Display for ActionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}\n{}", self.command, self.output)
    }
}

impl std::error::Error for ActionError {}

impl Repo {
    /// Runs `action` to completion. Blocks on git.
    pub fn run_action(&self, action: &Action) -> Result<String, ActionError> {
        let fail = |output: String| ActionError {
            command: action.command_line(),
            output,
        };
        let out = action
            .command(self.git(), self)
            .output()
            .map_err(|e| fail(e.to_string()))?;
        let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&out.stderr);
        if !stderr.is_empty() {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&stderr);
        }
        if out.status.success() {
            Ok(text)
        } else {
            Err(fail(text.trim_end().to_string()))
        }
    }

    /// Whether git accepts `name` for a new branch (story 38): the rules
    /// of `git check-ref-format`, plus the names `git branch` refuses.
    pub fn is_valid_branch_name(&self, name: &str) -> Result<bool, GitError> {
        if name.is_empty() || name == "HEAD" || name == "@" || name.starts_with('-') {
            return Ok(false);
        }
        let mut cmd = self.git().command(None);
        cmd.args(["check-ref-format", &format!("refs/heads/{name}")]);
        match self.git().run(cmd) {
            Ok(_) => Ok(true),
            Err(GitError::Failed { code: Some(1), .. }) => Ok(false),
            Err(e) => Err(e),
        }
    }
}
