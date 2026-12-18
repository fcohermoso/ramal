//! The operation in progress (PRD stories 31-35, #59): a merge,
//! cherry-pick or revert that git stopped and that waits for Continue,
//! Skip or Abort. It is read from the files git leaves in its dir, so one
//! started or finished outside Ramal is seen too. The rebase of Phase 2
//! is one more kind.

use std::path::Path;
use std::process::Command;

use crate::{Git, GitError, ParseError, Repo, status_command};

/// What git is in the middle of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OperationKind {
    Merge,
    CherryPick,
    Revert,
}

impl OperationKind {
    /// The git command that continues, skips or aborts it.
    pub fn command(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::CherryPick => "cherry-pick",
            Self::Revert => "revert",
        }
    }

    /// Whether git can skip the commit that stopped (`--skip`).
    pub fn can_skip(self) -> bool {
        !matches!(self, Self::Merge)
    }
}

/// "n of m" in a sequence of picks or reverts, from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub current: usize,
    pub total: usize,
}

/// An operation in progress, as git describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operation {
    pub kind: OperationKind,
    /// What it brings: the branch, tag or commit merged (`origin/main`),
    /// or the short hash of the commit picked or reverted. `None` when git
    /// does not say.
    pub subject: Option<String>,
    /// The branch a merge goes into; `None` with a detached HEAD.
    pub target: Option<String>,
    /// Where a sequence is (`.git/sequencer`).
    pub step: Option<Step>,
}

/// Hashes are shown this long, as `git log --oneline`.
const SHORT: usize = 7;

impl Repo {
    /// The operation in progress, if any. Reads `MERGE_HEAD`,
    /// `CHERRY_PICK_HEAD`, `REVERT_HEAD` and `sequencer/` of this
    /// worktree's git dir. Blocks on git.
    pub fn operation(&self) -> Result<Option<Operation>, GitError> {
        let (git_dir, _) = self.git_dirs()?;
        let read = |name: &str| std::fs::read(git_dir.join(name)).ok();
        let hash = |name: &str| read(name).map(|b| short_hash(&String::from_utf8_lossy(&b)));
        let sequencer = git_dir.join("sequencer");
        let todo = read("sequencer/todo").map(|b| parse_todo(&b));
        let (kind, subject, target) = if let Some(h) = hash("CHERRY_PICK_HEAD") {
            (OperationKind::CherryPick, Some(h), None)
        } else if let Some(h) = hash("REVERT_HEAD") {
            (OperationKind::Revert, Some(h), None)
        } else if git_dir.join("MERGE_HEAD").is_file() {
            let msg = read("MERGE_MSG").unwrap_or_default();
            let first = String::from_utf8_lossy(&msg);
            let (source, into) = parse_merge_msg(first.lines().next().unwrap_or_default());
            let target = match into {
                Some(b) if b == "HEAD" => None,
                Some(b) => Some(b),
                None => self.head_branch()?,
            };
            (OperationKind::Merge, source, target)
        } else if sequencer.is_dir() {
            // Resolved and committed by hand: the sequence waits for
            // `--continue` to go on with the rest.
            let kind = match todo.as_deref().and_then(<[_]>::first) {
                Some((OperationKind::Revert, _)) => OperationKind::Revert,
                _ => OperationKind::CherryPick,
            };
            (kind, None, None)
        } else {
            return Ok(None);
        };
        let step = match (kind, todo) {
            (OperationKind::CherryPick | OperationKind::Revert, Some(todo)) => {
                let done = match read("sequencer/head") {
                    Some(head) => self.commits_since(String::from_utf8_lossy(&head).trim())?,
                    None => 0,
                };
                Some(Step {
                    current: done + 1,
                    total: done + todo.len().max(1),
                })
            }
            _ => None,
        };
        Ok(Some(Operation {
            kind,
            subject,
            target,
            step,
        }))
    }

    /// Commits made on HEAD since `start`: the steps of a sequence done.
    /// A step skipped made none, so it is not counted.
    fn commits_since(&self, start: &str) -> Result<usize, GitError> {
        let mut cmd = self.git().command(Some(self.root()));
        cmd.args(["rev-list", "--count"])
            .arg(format!("{start}..HEAD"));
        let out = self.git().run(cmd)?;
        std::str::from_utf8(out.stdout.trim_ascii())
            .ok()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| ParseError::new("rev-list --count", &out.stdout).into())
    }

    /// The files with conflicts, from `git status`. Blocks on git.
    pub fn conflicts(&self) -> Result<Vec<String>, GitError> {
        let out = self.git().run(status_command(self.git(), self.root()))?;
        Ok(parse_conflicts(&out.stdout))
    }

    /// `merge.tool`, the only setting that makes `git mergetool` work
    /// without asking (story 33). `None` when it is not set.
    pub fn merge_tool(&self) -> Result<Option<String>, GitError> {
        let mut cmd = self.git().command(Some(self.root()));
        cmd.args(["config", "--get", "merge.tool"]);
        match self.git().run(cmd) {
            Ok(out) => {
                let tool = String::from_utf8_lossy(out.stdout.trim_ascii()).into_owned();
                Ok((!tool.is_empty()).then_some(tool))
            }
            Err(GitError::Failed { code: Some(1), .. }) => Ok(None),
            Err(e) => Err(e),
        }
    }
}

/// `git mergetool --no-prompt -- <path>`: the configured tool on one file.
/// Git marks it resolved if the tool says so.
pub fn mergetool_command(git: &Git, repo: &Path, path: &str) -> Command {
    let mut cmd = git.command(Some(repo));
    cmd.args(["mergetool", "--no-prompt", "--", path]);
    cmd
}

/// The first line of `MERGE_MSG`: what is merged and, if git names it, the
/// branch it goes into (`Merge branch 'topic' into work`). A full hash is
/// shortened.
pub fn parse_merge_msg(line: &str) -> (Option<String>, Option<String>) {
    let Some(rest) = line.trim().strip_prefix("Merge ") else {
        return (None, None);
    };
    let rest = [
        "remote-tracking branch ",
        "branches ",
        "branch ",
        "tag ",
        "commit ",
    ]
    .iter()
    .find_map(|p| rest.strip_prefix(p))
    .unwrap_or(rest);
    let Some((source, after)) = rest.strip_prefix('\'').and_then(|r| r.split_once('\'')) else {
        return (None, None);
    };
    let into = after
        .rsplit_once(" into ")
        .map(|(_, b)| b.trim().to_string())
        .filter(|b| !b.is_empty());
    (Some(short_hash(source)), into)
}

/// A full hash, shortened; anything else as it is.
fn short_hash(s: &str) -> String {
    let s = s.trim();
    if s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit()) {
        s[..SHORT].to_string()
    } else {
        s.to_string()
    }
}

/// The steps left in `sequencer/todo`, the one that stopped first:
/// `pick <hash> <subject>` or `revert <hash> <subject>`.
fn parse_todo(out: &[u8]) -> Vec<(OperationKind, String)> {
    String::from_utf8_lossy(out)
        .lines()
        .filter_map(|l| {
            let mut words = l.split_whitespace();
            let kind = match words.next()? {
                "pick" | "p" => OperationKind::CherryPick,
                "revert" => OperationKind::Revert,
                _ => return None,
            };
            Some((kind, words.next()?.to_string()))
        })
        .collect()
}

/// The unmerged entries (`u`) of `git status --porcelain=v2 -z`.
pub fn parse_conflicts(out: &[u8]) -> Vec<String> {
    let mut fields = out.split(|b| *b == 0);
    let mut paths = Vec::new();
    while let Some(e) = fields.next() {
        match e.first() {
            // Ten fields before the path.
            Some(b'u') => {
                if let Some(p) = e.splitn(11, |b| *b == b' ').nth(10) {
                    paths.push(String::from_utf8_lossy(p).into_owned());
                }
            }
            // A rename carries its old path as one more field.
            Some(b'2') => {
                fields.next();
            }
            _ => {}
        }
    }
    paths
}

/// Whether a file still has the lines git writes around a conflict
/// (story 34): `<<<<<<< `, `=======` or `>>>>>>> ` at the start of a line.
pub fn has_conflict_markers(contents: &[u8]) -> bool {
    contents.split(|b| *b == b'\n').any(|line| {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let opens = |marker: &[u8]| {
            line.strip_prefix(marker)
                .is_some_and(|rest| rest.is_empty() || rest[0] == b' ')
        };
        line == b"=======" || opens(b"<<<<<<<") || opens(b">>>>>>>")
    })
}
