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
    /// A tag on `commit`: annotated when it has a message (it may be empty).
    AddTag {
        name: String,
        commit: String,
        message: Option<String>,
    },
    CreateBranch {
        name: String,
        commit: String,
    },
    /// Leaves HEAD detached at `commit`.
    CheckoutCommit {
        commit: String,
    },
    /// `parent` (1-based) picks the side of a merge.
    CherryPick {
        commit: String,
        parent: Option<u32>,
    },
    /// `--no-edit` keeps git from opening an editor for the message.
    Revert {
        commit: String,
        parent: Option<u32>,
    },
    /// Moves the current branch to `commit`.
    Reset {
        commit: String,
        mode: ResetMode,
    },
}

/// What a network action does with the remote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Network {
    /// Only brings: cancelling it is safe.
    Fetch,
    /// Sends: once cancelled, the remote may have it or not.
    Push,
}

/// What `git reset` keeps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResetMode {
    /// Keeps the index and the working tree.
    Soft,
    /// Keeps the working tree.
    #[default]
    Mixed,
    /// Discards every change.
    Hard,
}

impl ResetMode {
    pub fn flag(self) -> &'static str {
        match self {
            Self::Soft => "--soft",
            Self::Mixed => "--mixed",
            Self::Hard => "--hard",
        }
    }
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
            Self::AddTag {
                name,
                commit,
                message,
            } => match message {
                None => v(&["tag", name, commit]),
                Some(m) => v(&["tag", "-a", name, "-m", m, commit]),
            },
            Self::CreateBranch { name, commit } => v(&["branch", name, commit]),
            Self::CheckoutCommit { commit } => v(&["checkout", "--detach", commit]),
            Self::CherryPick { commit, parent } => {
                let mut a = v(&["cherry-pick"]);
                if let Some(p) = parent {
                    a.extend(["-m".into(), p.to_string()]);
                }
                a.push(commit.clone());
                a
            }
            Self::Revert { commit, parent } => {
                let mut a = v(&["revert", "--no-edit"]);
                if let Some(p) = parent {
                    a.extend(["-m".into(), p.to_string()]);
                }
                a.push(commit.clone());
                a
            }
            Self::Reset { commit, mode } => v(&["reset", mode.flag(), commit]),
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

    /// Whether it talks to a remote, and how: network actions show their
    /// progress and can be cancelled (PRD 01, stories 1-9).
    pub fn network(&self) -> Option<Network> {
        match self {
            Self::PushTag { .. } => Some(Network::Push),
            _ => None,
        }
    }

    /// The remote a network action talks to.
    pub fn remote(&self) -> Option<&str> {
        match self {
            Self::PushTag { remote, .. } => Some(remote),
            _ => None,
        }
    }

    /// The arguments Ramal runs: [`Self::args`], with `--progress` for a
    /// network action (git writes no progress to a pipe without it).
    pub fn run_args(&self) -> Vec<String> {
        let mut args = self.args();
        if self.network().is_some() {
            args.insert(1, "--progress".into());
        }
        args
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
    /// Stopped with Cancel (a network action): not a failure of git.
    pub cancelled: bool,
}

impl std::fmt::Display for ActionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}\n{}", self.command, self.output)
    }
}

impl std::error::Error for ActionError {}

impl Repo {
    /// Runs `action` to completion. Blocks on git. A network action goes
    /// through [`Self::run_network_action`], without progress.
    pub fn run_action(&self, action: &Action) -> Result<String, ActionError> {
        if action.network().is_some() {
            return self.run_network_action(action, &crate::CancelToken::new(), |_| {});
        }
        let fail = |output: String| ActionError {
            command: action.command_line(),
            output,
            cancelled: false,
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
        self.is_valid_ref_name("refs/heads/", name)
    }

    /// Whether git accepts `name` for a new tag, by the same rules.
    pub fn is_valid_tag_name(&self, name: &str) -> Result<bool, GitError> {
        self.is_valid_ref_name("refs/tags/", name)
    }

    fn is_valid_ref_name(&self, prefix: &str, name: &str) -> Result<bool, GitError> {
        // Names that would read as an option or as HEAD itself.
        if name.is_empty() || name == "HEAD" || name == "@" || name.starts_with('-') {
            return Ok(false);
        }
        let mut cmd = self.git().command(None);
        cmd.args(["check-ref-format", &format!("{prefix}{name}")]);
        match self.git().run(cmd) {
            Ok(_) => Ok(true),
            Err(GitError::Failed { code: Some(1), .. }) => Ok(false),
            Err(e) => Err(e),
        }
    }
}
