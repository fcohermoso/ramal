//! The stashes of a repo (PRD 01, stories 36-42): `git stash list` with the
//! format of the log, newest first, so the position is the `n` of
//! `stash@{n}`.

use std::path::Path;
use std::process::Command;

use crate::{Git, GitError, LOG_FORMAT, ObjectId, ParseError, Repo, parse_log_record};

/// A stash, as `git stash list` gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stash {
    pub hash: ObjectId,
    /// The commit HEAD was on when it was made (first parent).
    pub base: ObjectId,
    /// The commit with the untracked files (third parent), if any.
    pub untracked: Option<ObjectId>,
    pub author_name: String,
    pub author_email: String,
    pub author_time: i64,
    pub commit_time: i64,
    /// `WIP on main: 1a2b3c4 subject`, or `On main: <message>`.
    pub message: String,
}

impl Stash {
    /// `stash@{n}`, its name for git while the list does not change.
    pub fn name(index: usize) -> String {
        format!("stash@{{{index}}}")
    }
}

pub fn stash_list_command(git: &Git, repo: &Path) -> Command {
    let mut cmd = git.command(Some(repo));
    cmd.args(["stash", "list", "-z", "--no-show-signature"])
        .arg(format!("--format={LOG_FORMAT}"));
    cmd
}

/// Parses the output of [`stash_list_command`]. A stash without parents is
/// not one git made, and is left out.
pub fn parse_stash_list(out: &[u8]) -> Result<Vec<Stash>, ParseError> {
    let mut stashes = Vec::new();
    for raw in out.split(|b| *b == 0) {
        let start = raw.iter().take_while(|b| **b == b'\n').count();
        let raw = &raw[start..];
        if raw.is_empty() {
            continue;
        }
        let r = parse_log_record(raw)?;
        let parents: Vec<ObjectId> = r.parents().collect();
        let Some(&base) = parents.first() else {
            continue;
        };
        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        stashes.push(Stash {
            hash: r.hash,
            base,
            untracked: parents.get(2).copied(),
            author_name: text(r.author_name),
            author_email: text(r.author_email),
            author_time: r.author_time,
            commit_time: r.commit_time,
            message: text(r.subject),
        });
    }
    Ok(stashes)
}

impl Repo {
    /// The stashes, newest first (`stash@{0}` first).
    pub fn stashes(&self) -> Result<Vec<Stash>, GitError> {
        let out = self
            .git()
            .run(stash_list_command(self.git(), self.root()))?;
        Ok(parse_stash_list(&out.stdout)?)
    }

    /// Whether the repo still has the commit `id` (`cat-file -e`): after a
    /// rebase and a gc, a code review may name one that is gone (PRD 03,
    /// story 11).
    pub fn has_commit(&self, id: &ObjectId) -> Result<bool, GitError> {
        let mut cmd = self.git().command(Some(self.root()));
        cmd.args(["cat-file", "-e"]).arg(format!("{id}^{{commit}}"));
        match self.git().run(cmd) {
            Ok(_) => Ok(true),
            Err(GitError::Failed { code: Some(_), .. }) => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// Whether `ancestor` is in the history of `rev` (itself included).
    pub fn is_ancestor(&self, ancestor: &ObjectId, rev: &str) -> Result<bool, GitError> {
        let mut cmd = self.git().command(Some(self.root()));
        cmd.args(["merge-base", "--is-ancestor"])
            .arg(ancestor.to_string())
            .arg(rev);
        match self.git().run(cmd) {
            Ok(_) => Ok(true),
            Err(GitError::Failed { code: Some(1), .. }) => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// Whether any of `refs` (full names, or `HEAD`) has `commit` in its
    /// history: one `git for-each-ref --contains <commit> --count=1` for
    /// all the refs (PRD 02, story 24), plus `merge-base --is-ancestor`
    /// for `HEAD`, which for-each-ref does not list.
    pub fn any_contains(&self, commit: &ObjectId, refs: &[String]) -> Result<bool, GitError> {
        let (head, named): (Vec<&String>, Vec<&String>) = refs.iter().partition(|r| *r == "HEAD");
        if !named.is_empty() {
            let mut cmd = self.git().command(Some(self.root()));
            cmd.args(["for-each-ref", "--count=1", "--format=%(refname)"])
                .arg(format!("--contains={commit}"))
                .args(named);
            let out = self.git().run(cmd)?;
            if !out.stdout.trim_ascii().is_empty() {
                return Ok(true);
            }
        }
        if !head.is_empty() {
            return self.is_ancestor(commit, "HEAD");
        }
        Ok(false)
    }
}
