//! The commit detail (PRD stories 29-31): the summary of a commit and its
//! changed files, and the uncommitted changes. Each file list comes from
//! two processes run in parallel, the kinds (`--name-status` or `status`)
//! and the line counts (`--numstat`), joined by path.

use std::path::Path;
use std::process::Command;

use crate::{Git, ObjectId, ParseError};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitSummary {
    pub hash: ObjectId,
    pub parents: Vec<ObjectId>,
    pub author_name: String,
    pub author_email: String,
    pub author_time: i64,
    pub committer_name: String,
    pub committer_email: String,
    pub commit_time: i64,
    /// The whole message, subject and body, without the trailing newline.
    pub message: String,
}

/// The capitals apply the `.mailmap` of the repo (PRD 02, story 45).
const SUMMARY_FORMAT: &str = "--format=%H%x00%P%x00%aN%x00%aE%x00%at%x00%cN%x00%cE%x00%ct%x00%B";

pub fn commit_summary_command(git: &Git, repo: &Path, id: &ObjectId) -> Command {
    let mut cmd = git.command(Some(repo));
    cmd.args([
        "show",
        "-s",
        "--no-show-signature",
        "--encoding=UTF-8",
        SUMMARY_FORMAT,
    ])
    .arg(id.to_string());
    cmd
}

pub fn parse_commit_summary(out: &[u8]) -> Result<CommitSummary, ParseError> {
    let err = || ParseError::new("show summary", out);
    let mut f = out.splitn(9, |b| *b == 0);
    let mut next = || f.next().ok_or_else(err);
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    let hash = ObjectId::from_hex(next()?).ok_or_else(err)?;
    let parents = next()?
        .split(|b| *b == b' ')
        .filter(|p| !p.is_empty())
        .map(|p| ObjectId::from_hex(p).ok_or_else(err))
        .collect::<Result<_, _>>()?;
    let author_name = text(next()?);
    let author_email = text(next()?);
    let author_time = number(next()?).ok_or_else(err)?;
    let committer_name = text(next()?);
    let committer_email = text(next()?);
    let commit_time = number(next()?).ok_or_else(err)?;
    let message = text(next()?).trim_end().to_string();
    Ok(CommitSummary {
        hash,
        parents,
        author_name,
        author_email,
        author_time,
        committer_name,
        committer_email,
        commit_time,
        message,
    })
}

fn number<T: std::str::FromStr>(b: &[u8]) -> Option<T> {
    std::str::from_utf8(b).ok()?.trim().parse().ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChangeKind {
    Added,
    Modified,
    Deleted,
    Renamed,
}

/// A file and how it changed, without its line counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileChange {
    pub kind: ChangeKind,
    pub path: String,
    /// The path before a rename.
    pub old_path: Option<String>,
}

/// Line counts of a file (`--numstat`), by its path after a rename.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumStat {
    pub path: String,
    /// `None` for a binary file.
    pub lines: Option<(u32, u32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lines {
    Counted {
        added: u32,
        deleted: u32,
    },
    Binary,
    /// Not counted: an untracked file.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangedFile {
    pub kind: ChangeKind,
    pub path: String,
    pub old_path: Option<String>,
    pub lines: Lines,
}

/// Arguments that compare a commit with its first parent, or with the empty
/// tree for a root (`--root`), in the same order for both processes.
fn diff_tree(git: &Git, repo: &Path, id: &ObjectId, format: &str) -> Command {
    let mut cmd = git.command(Some(repo));
    cmd.args([
        "diff-tree",
        "-r",
        "-z",
        "--no-commit-id",
        "--root",
        "--diff-merges=first-parent",
        "--find-renames",
        "--diff-filter=AMDR",
        format,
    ])
    .arg(id.to_string());
    cmd
}

pub fn name_status_command(git: &Git, repo: &Path, id: &ObjectId) -> Command {
    diff_tree(git, repo, id, "--name-status")
}

pub fn numstat_command(git: &Git, repo: &Path, id: &ObjectId) -> Command {
    diff_tree(git, repo, id, "--numstat")
}

/// Arguments that compare commit `from` with commit `to`, tree against
/// tree, or with the working tree when `to` is `None` (PRD 02, stories 35
/// and 37). Never through their merge-base.
fn compare(
    git: &Git,
    repo: &Path,
    from: &ObjectId,
    to: Option<&ObjectId>,
    format: &str,
) -> Command {
    let mut cmd = git.command(Some(repo));
    match to {
        Some(_) => cmd.args(["diff-tree", "-r"]),
        None => cmd.args(["diff", "--no-ext-diff"]),
    };
    cmd.args(["-z", "--find-renames", "--diff-filter=AMDR", format])
        .arg(from.to_string());
    if let Some(to) = to {
        cmd.arg(to.to_string());
    }
    cmd
}

pub fn compare_name_status_command(
    git: &Git,
    repo: &Path,
    from: &ObjectId,
    to: Option<&ObjectId>,
) -> Command {
    compare(git, repo, from, to, "--name-status")
}

pub fn compare_numstat_command(
    git: &Git,
    repo: &Path,
    from: &ObjectId,
    to: Option<&ObjectId>,
) -> Command {
    compare(git, repo, from, to, "--numstat")
}

/// Line counts of the uncommitted changes against HEAD, staged or not.
pub fn uncommitted_numstat_command(git: &Git, repo: &Path) -> Command {
    let mut cmd = git.command(Some(repo));
    cmd.args([
        "diff",
        "HEAD",
        "-z",
        "--numstat",
        "--find-renames",
        "--no-ext-diff",
    ]);
    cmd
}

/// `--name-status -z`: `K\0path\0`, or `R<score>\0old\0new\0` for renames.
pub fn parse_name_status(out: &[u8]) -> Result<Vec<FileChange>, ParseError> {
    let mut fields = out.split(|b| *b == 0);
    let mut files = Vec::new();
    while let Some(k) = fields.next().filter(|k| !k.is_empty()) {
        let err = || ParseError::new("name-status entry", k);
        let mut path = || fields.next().map(lossy).ok_or_else(err);
        let file = match k[0] {
            b'A' => change(ChangeKind::Added, path()?, None),
            b'M' => change(ChangeKind::Modified, path()?, None),
            b'D' => change(ChangeKind::Deleted, path()?, None),
            b'R' => {
                let old = path()?;
                change(ChangeKind::Renamed, path()?, Some(old))
            }
            _ => return Err(err()),
        };
        files.push(file);
    }
    Ok(files)
}

/// `--numstat -z`: `added\tdeleted\tpath\0`, or `added\tdeleted\t\0old\0new\0`
/// for renames; binaries count `-\t-`.
pub fn parse_numstat(out: &[u8]) -> Result<Vec<NumStat>, ParseError> {
    let mut fields = out.split(|b| *b == 0);
    let mut stats = Vec::new();
    while let Some(entry) = fields.next().filter(|e| !e.is_empty()) {
        let err = || ParseError::new("numstat entry", entry);
        let mut parts = entry.splitn(3, |b| *b == b'\t');
        let (a, d) = (parts.next().ok_or_else(err)?, parts.next().ok_or_else(err)?);
        let rest = parts.next().ok_or_else(err)?;
        let path = if rest.is_empty() {
            fields.next().ok_or_else(err)?;
            lossy(fields.next().ok_or_else(err)?)
        } else {
            lossy(rest)
        };
        let lines = match (number(a), number(d)) {
            (Some(a), Some(d)) => Some((a, d)),
            _ if a == b"-" && d == b"-" => None,
            _ => return Err(err()),
        };
        stats.push(NumStat { path, lines });
    }
    Ok(stats)
}

/// The entries of `git status --porcelain=v2 -z`, as changes against HEAD.
/// Untracked files are added ones.
pub fn parse_status_entries(out: &[u8]) -> Result<Vec<FileChange>, ParseError> {
    let mut fields = out.split(|b| *b == 0);
    let mut files = Vec::new();
    while let Some(e) = fields.next().filter(|e| !e.is_empty()) {
        let err = || ParseError::new("status entry", e);
        // Fields before the path: `1` has 8, `2` has 9, `u` has 10.
        let (before, xy) = match e[0] {
            b'?' => {
                files.push(change(ChangeKind::Added, lossy(&e[2..]), None));
                continue;
            }
            b'!' => continue,
            b'1' => (8, &e[2..4]),
            b'2' => (9, &e[2..4]),
            b'u' => (10, &e[2..4]),
            _ => return Err(err()),
        };
        let path = e
            .splitn(before + 1, |b| *b == b' ')
            .nth(before)
            .map(lossy)
            .ok_or_else(err)?;
        let file = if e[0] == b'2' {
            let old = fields.next().map(lossy).ok_or_else(err)?;
            change(ChangeKind::Renamed, path, Some(old))
        } else if xy.contains(&b'A') {
            change(ChangeKind::Added, path, None)
        } else if xy.contains(&b'D') {
            change(ChangeKind::Deleted, path, None)
        } else {
            change(ChangeKind::Modified, path, None)
        };
        files.push(file);
    }
    Ok(files)
}

/// Joins kinds and line counts by path, in the order of `changes`.
pub fn merge_changes(changes: Vec<FileChange>, stats: Vec<NumStat>) -> Vec<ChangedFile> {
    let mut by_path: std::collections::HashMap<String, Option<(u32, u32)>> =
        stats.into_iter().map(|s| (s.path, s.lines)).collect();
    changes
        .into_iter()
        .map(|c| {
            let lines = match by_path.remove(&c.path) {
                Some(Some((added, deleted))) => Lines::Counted { added, deleted },
                Some(None) => Lines::Binary,
                None => Lines::Unknown,
            };
            ChangedFile {
                kind: c.kind,
                path: c.path,
                old_path: c.old_path,
                lines,
            }
        })
        .collect()
}

fn change(kind: ChangeKind, path: String, old_path: Option<String>) -> FileChange {
    FileChange {
        kind,
        path,
        old_path,
    }
}

fn lossy(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}
