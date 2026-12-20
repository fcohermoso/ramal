//! Rewriting the current branch (PRD 02, "Rebase y Drop", stories 58-60
//! and 69): what Ramal checks before a rebase or a Drop, and the list a
//! Drop hands git (ADR 0006). The commands themselves are
//! [`crate::Action::Rebase`] and [`crate::Action::RebaseInteractive`].

use std::path::PathBuf;

use crate::{GitError, ParseError, Repo};

/// Where Ramal writes the list of a rebase for `ramal --rebase-todo`.
const TODO_FILE: &str = "RAMAL_TODO";
/// Where Ramal writes a new message for `git commit-tree -F`; it is
/// removed once the commit is made.
const COMMIT_MESSAGE_FILE: &str = "RAMAL_COMMITMSG";

/// A commit of the range of an interactive rebase, as its editor shows it
/// and as `commit-tree` needs it to give it another message (ADR 0006).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RebaseCommit {
    /// The full hash.
    pub hash: String,
    pub parents: Vec<String>,
    /// As written in the commit, without the mailmap.
    pub author_name: String,
    pub author_email: String,
    /// Seconds since the epoch.
    pub author_time: i64,
    /// Git's raw date (`1700000000 +0100`), for `GIT_AUTHOR_DATE`.
    pub author_date: String,
    /// The whole message, as git keeps it.
    pub message: String,
}

impl RebaseCommit {
    /// The first line of the message.
    pub fn subject(&self) -> &str {
        self.message.lines().next().unwrap_or_default()
    }
}

/// What the rebase dialog needs to know before it lets the rebase run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RebaseCheck {
    /// The branch HEAD is on; `None` when HEAD is detached.
    pub branch: Option<String>,
    /// The target is already in the history of HEAD: nothing to rebase.
    pub contained: bool,
    /// The newest merge of `<target>..HEAD`: the normal rebase flattens it
    /// and the interactive one is not offered (story 60).
    pub merge: Option<MergeInRange>,
    /// Tracked files changed: git would refuse (story 59). Untracked files
    /// do not count.
    pub uncommitted: bool,
}

/// A merge commit, as the rebase dialog names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MergeInRange {
    pub hash: String,
    pub subject: String,
}

/// Why a commit cannot be dropped (story 69), in the order Ramal checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DropBlocked {
    /// HEAD is detached: no branch to rewrite.
    Detached,
    /// The commit is not an ancestor of HEAD.
    NotInHistory,
    /// The commit is a merge.
    Merge,
    /// There are merges after it, which a rebase would flatten.
    MergesAfter,
    /// Tracked files changed.
    Uncommitted,
    /// It is the only commit of the branch: git would leave it on an empty
    /// commit without a message.
    OnlyCommit,
}

/// How to drop a commit: an interactive rebase onto `base` with `todo`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DropPlan {
    /// The branch whose history is rewritten.
    pub branch: String,
    /// The parent of the commit; `None` for a root (`--root`).
    pub base: Option<String>,
    /// The commits after it, which get rewritten.
    pub rewritten: usize,
    /// The list of the rebase, oldest first: every commit `pick` but the
    /// one dropped, with full hashes.
    pub todo: String,
}

impl Repo {
    /// What stands in the way of rebasing the current branch onto
    /// `target` (a branch or a hash). Blocks on git.
    pub fn rebase_check(&self, target: &str) -> Result<RebaseCheck, GitError> {
        let branch = self.head_branch()?;
        let contained = self.reaches(target, "HEAD")?;
        let merge = if contained {
            None
        } else {
            let out = self.output(&[
                "log",
                "--merges",
                "-n1",
                "--format=%H%x00%s",
                &format!("{target}..HEAD"),
                "--",
            ])?;
            let text = String::from_utf8_lossy(&out);
            text.trim_end()
                .split_once('\0')
                .map(|(hash, subject)| MergeInRange {
                    hash: hash.to_string(),
                    subject: subject.to_string(),
                })
        };
        Ok(RebaseCheck {
            branch,
            contained,
            merge,
            uncommitted: self.tracked_changes()?,
        })
    }

    /// How to drop `commit` from the current branch, or why it cannot be
    /// (story 69). Blocks on git.
    pub fn drop_plan(&self, commit: &str) -> Result<Result<DropPlan, DropBlocked>, GitError> {
        let Some(branch) = self.head_branch()? else {
            return Ok(Err(DropBlocked::Detached));
        };
        if !self.reaches(commit, "HEAD")? {
            return Ok(Err(DropBlocked::NotInHistory));
        }
        // The commit and its parents.
        let out = self.output(&["rev-list", "--parents", "-n1", commit, "--"])?;
        let line = String::from_utf8_lossy(&out);
        let mut ids = line.split_whitespace().map(str::to_string);
        let full = ids
            .next()
            .ok_or_else(|| ParseError::new("rev-list --parents", &out))?;
        let parents: Vec<String> = ids.collect();
        if parents.len() > 1 {
            return Ok(Err(DropBlocked::Merge));
        }
        let range = format!("{full}..HEAD");
        let merges = self.output(&["rev-list", "--merges", "-n1", &range, "--"])?;
        if !merges.trim_ascii().is_empty() {
            return Ok(Err(DropBlocked::MergesAfter));
        }
        if self.tracked_changes()? {
            return Ok(Err(DropBlocked::Uncommitted));
        }
        let after: Vec<String> =
            String::from_utf8_lossy(&self.output(&["rev-list", "--reverse", &range, "--"])?)
                .split_whitespace()
                .map(str::to_string)
                .collect();
        let base = parents.into_iter().next();
        if base.is_none() && after.is_empty() {
            return Ok(Err(DropBlocked::OnlyCommit));
        }
        let todo = std::iter::once(format!("drop {full}\n"))
            .chain(after.iter().map(|c| format!("pick {c}\n")))
            .collect();
        Ok(Ok(DropPlan {
            branch,
            base,
            rewritten: after.len(),
            todo,
        }))
    }

    /// The commits of `<onto>..HEAD`, oldest first, as the list of an
    /// interactive rebase has them. Blocks on git.
    pub fn rebase_commits(&self, onto: &str) -> Result<Vec<RebaseCommit>, GitError> {
        let out = self.output(&[
            "log",
            "--reverse",
            "--no-show-signature",
            "--date=raw",
            "--format=%H%x00%P%x00%an%x00%ae%x00%at%x00%ad%x00%B%x00%x1e",
            &format!("{onto}..HEAD"),
            "--",
        ])?;
        let text = String::from_utf8_lossy(&out);
        text.split('\x1e')
            .map(|r| r.trim_start_matches('\n'))
            .filter(|r| !r.is_empty())
            .map(|r| {
                let f: Vec<&str> = r.split('\0').collect();
                let [hash, parents, name, email, time, date, message, ..] = f[..] else {
                    return Err(ParseError::new("log", r.as_bytes()).into());
                };
                Ok(RebaseCommit {
                    hash: hash.to_string(),
                    parents: parents.split_whitespace().map(str::to_string).collect(),
                    author_name: name.to_string(),
                    author_email: email.to_string(),
                    author_time: time
                        .parse()
                        .map_err(|_| ParseError::new("log %at", time.as_bytes()))?,
                    author_date: date.to_string(),
                    message: message.to_string(),
                })
            })
            .collect()
    }

    /// A copy of `commit` with `message`: the same tree, parents, author
    /// and author date (`git commit-tree`, ADR 0006). The message is kept
    /// as it is, lines that start with `#` included. Returns the new hash.
    /// Blocks on git.
    pub fn recommit(&self, commit: &RebaseCommit, message: &str) -> Result<String, GitError> {
        let (git_dir, _) = self.git_dirs()?;
        let file = git_dir.join(COMMIT_MESSAGE_FILE);
        std::fs::write(&file, message).map_err(|e| GitError::Spawn {
            command: format!("write {}", file.display()),
            source: e,
        })?;
        let mut cmd = self.git().command(Some(self.root()));
        cmd.args(["commit-tree", &format!("{}^{{tree}}", commit.hash)]);
        for p in &commit.parents {
            cmd.args(["-p", p]);
        }
        cmd.arg("-F")
            .arg(&file)
            .env("GIT_AUTHOR_NAME", &commit.author_name)
            .env("GIT_AUTHOR_EMAIL", &commit.author_email)
            .env("GIT_AUTHOR_DATE", format!("@{}", commit.author_date));
        let out = self.git().run(cmd);
        let _ = std::fs::remove_file(&file);
        let out = out?;
        let hash = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if hash.is_empty() {
            return Err(ParseError::new("commit-tree", &out.stdout).into());
        }
        Ok(hash)
    }

    /// Writes the list of a rebase where git can read it
    /// (`<git dir>/RAMAL_TODO`) and returns that path, for
    /// `ramal --rebase-todo <plan>`.
    pub fn write_todo(&self, todo: &str) -> Result<PathBuf, GitError> {
        let (git_dir, _) = self.git_dirs()?;
        let path = git_dir.join(TODO_FILE);
        std::fs::write(&path, todo).map_err(|e| GitError::Spawn {
            command: format!("write {}", path.display()),
            source: e,
        })?;
        Ok(path)
    }

    /// `git merge-base --is-ancestor`, which exits with 1 when it is not.
    fn reaches(&self, ancestor: &str, of: &str) -> Result<bool, GitError> {
        let mut cmd = self.git().command(Some(self.root()));
        cmd.args(["merge-base", "--is-ancestor", ancestor, of]);
        match self.git().run(cmd) {
            Ok(_) => Ok(true),
            Err(GitError::Failed { code: Some(1), .. }) => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// Whether a tracked file differs from HEAD, staged or not.
    fn tracked_changes(&self) -> Result<bool, GitError> {
        let out = self.output(&["status", "--porcelain", "--untracked-files=no"])?;
        Ok(!out.trim_ascii().is_empty())
    }

    fn output(&self, args: &[&str]) -> Result<Vec<u8>, GitError> {
        let mut cmd = self.git().command(Some(self.root()));
        cmd.args(args);
        Ok(self.git().run(cmd)?.stdout)
    }
}
