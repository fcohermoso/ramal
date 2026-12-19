//! `git show-ref --head -d`: where HEAD, branches, remote branches and tags point.

use std::path::Path;
use std::process::Command;

use crate::{Git, ObjectId, ParseError};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RefKind {
    Branch,
    Remote,
    Tag,
    /// `origin/HEAD`: which branch a remote calls its default. Only a label,
    /// never a branch to pick or act on (PRD 02, story 19).
    RemoteHead,
}

/// A ref, by its short name (`main`, `origin/main`, `v1.0`), pointing at a
/// commit (annotated tags are already peeled).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitRef {
    pub kind: RefKind,
    pub name: String,
    pub target: ObjectId,
}

impl GitRef {
    /// The full name of a branch, local or remote; `None` for a tag.
    pub fn branch_name(&self) -> Option<String> {
        match self.kind {
            RefKind::Branch => Some(format!("refs/heads/{}", self.name)),
            RefKind::Remote => Some(format!("refs/remotes/{}", self.name)),
            RefKind::Tag | RefKind::RemoteHead => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Refs {
    /// The commit HEAD points at; `None` in a repo without commits.
    pub head: Option<ObjectId>,
    /// The branch HEAD is on (drawn in bold); `None` when HEAD is detached.
    /// Not part of `show-ref`'s output: [`crate::Repo::refs`] fills it.
    pub head_branch: Option<String>,
    /// In git's order (sorted by full name).
    pub refs: Vec<GitRef>,
}

pub fn show_ref_command(git: &Git, repo: &Path) -> Command {
    let mut cmd = git.command(Some(repo));
    cmd.args(["show-ref", "--head", "-d"]);
    cmd
}

/// Parses the output of [`show_ref_command`]. Refs outside `refs/heads`,
/// `refs/remotes` and `refs/tags` (stash, notes…) are left out; the symbolic
/// `refs/remotes/*/HEAD` is a [`RefKind::RemoteHead`].
pub fn parse_show_ref(out: &[u8]) -> Result<Refs, ParseError> {
    let mut refs = Refs::default();
    for line in out.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let err = || ParseError::new("show-ref line", line);
        let (hex, name) = line.split_at_checked(40).ok_or_else(err)?;
        let target = ObjectId::from_hex(hex).ok_or_else(err)?;
        let name = name.strip_prefix(b" ").ok_or_else(err)?;
        let name = std::str::from_utf8(name).map_err(|_| err())?;
        if name == "HEAD" {
            refs.head = Some(target);
            continue;
        }
        if let Some(tag) = name.strip_suffix("^{}") {
            // The peeled commit of the annotated tag listed just before.
            if let Some(last) = refs.refs.last_mut().filter(|r| r.kind == RefKind::Tag)
                && tag.strip_prefix("refs/tags/") == Some(last.name.as_str())
            {
                last.target = target;
            }
            continue;
        }
        let (kind, short) = if let Some(s) = name.strip_prefix("refs/heads/") {
            (RefKind::Branch, s)
        } else if let Some(s) = name.strip_prefix("refs/remotes/") {
            if s.ends_with("/HEAD") {
                (RefKind::RemoteHead, s)
            } else {
                (RefKind::Remote, s)
            }
        } else if let Some(s) = name.strip_prefix("refs/tags/") {
            (RefKind::Tag, s)
        } else {
            continue;
        };
        refs.refs.push(GitRef {
            kind,
            name: short.to_string(),
            target,
        });
    }
    Ok(refs)
}
