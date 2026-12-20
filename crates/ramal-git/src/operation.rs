//! The operation in progress (PRD stories 31-35, #59; PRD 02, stories
//! 49-53): a merge, cherry-pick, revert, rebase, `git am`, squash or
//! cherry-pick without commit that git stopped and that waits for
//! Continue, Skip or Abort. It is read from the files git leaves in its
//! dir, so one started or finished outside Ramal is seen too.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Git, GitError, ParseError, Repo, status_command};

/// What git is in the middle of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OperationKind {
    Merge,
    CherryPick,
    Revert,
    /// A rebase of either backend (`rebase-merge/` or `rebase-apply/`).
    Rebase,
    /// `git am`, started outside Ramal (`rebase-apply/applying`).
    Am,
    /// `merge --squash` that waits to be committed (`SQUASH_MSG`).
    Squash,
    /// `cherry-pick -n` of one commit that waits to be committed
    /// (`MERGE_MSG` alone).
    CherryPickNoCommit,
}

impl OperationKind {
    /// Whether git can skip the commit that stopped (`--skip`).
    pub fn can_skip(self) -> bool {
        matches!(
            self,
            Self::CherryPick | Self::Revert | Self::Rebase | Self::Am
        )
    }
}

/// "n of m" in a sequence of picks, reverts, rebased commits or patches,
/// from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub current: usize,
    pub total: usize,
}

/// How "Continue with another message…" goes (PRD 02, story 51).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reword {
    /// Git commits what is staged and asks `GIT_EDITOR` for the message:
    /// `rebase --continue`, or `commit` for the rest.
    Editor,
    /// A rebase stopped by `edit` with nothing staged: `commit --amend
    /// --only -F`, then `--continue`.
    Amend,
}

/// An operation in progress, as git describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operation {
    pub kind: OperationKind,
    /// What it brings: the branch, tag or commit merged (`origin/main`),
    /// the short hash of the commit picked or reverted, the branch rebased,
    /// the subject of a commit picked without commit, or the first line of
    /// the message of a squash. `None` when git does not say.
    pub subject: Option<String>,
    /// The branch a merge goes into, or what a rebase goes onto; `None`
    /// with a detached HEAD.
    pub target: Option<String>,
    /// Where a sequence is (`.git/sequencer`, `msgnum`/`end`,
    /// `next`/`last`).
    pub step: Option<Step>,
    /// A rebase stopped by `edit`: the subject of the commit to edit.
    pub editing: Option<String>,
    /// A sequence of `cherry-pick -n` started outside Ramal: git cannot
    /// continue it while the index differs from HEAD, and Skip loses the
    /// picks before, so it can only be aborted (story 53).
    pub abort_only: bool,
    /// How "Continue with another message…" goes; `None` when it cannot.
    pub reword: Option<Reword>,
}

/// Hashes are shown this long, as `git log --oneline`.
const SHORT: usize = 7;

/// The file where Ramal writes a message for git (in the git dir).
const MESSAGE_FILE: &str = "RAMAL_EDITMSG";

impl Repo {
    /// The operation in progress, if any. Reads `rebase-merge/`,
    /// `rebase-apply/`, `CHERRY_PICK_HEAD`, `REVERT_HEAD`, `MERGE_HEAD`,
    /// `sequencer/`, `SQUASH_MSG` and `MERGE_MSG` of this worktree's git
    /// dir, in that order. Blocks on git.
    pub fn operation(&self) -> Result<Option<Operation>, GitError> {
        let (git_dir, _) = self.git_dirs()?;
        if git_dir.join("rebase-merge").is_dir() {
            return self.rebase(&git_dir, "rebase-merge").map(Some);
        }
        if git_dir.join("rebase-apply").is_dir() {
            return self.rebase(&git_dir, "rebase-apply").map(Some);
        }
        let read = |name: &str| std::fs::read(git_dir.join(name)).ok();
        let hash = |name: &str| read(name).map(|b| short_hash(&String::from_utf8_lossy(&b)));
        let sequencer = git_dir.join("sequencer");
        let todo = read("sequencer/todo").map(|b| parse_todo(&b));
        let mut abort_only = false;
        let mut reword = Some(Reword::Editor);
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
            // `--continue` to go on with the rest. With `-n` it stopped on
            // a conflict and cannot go on (story 53).
            let kind = match todo.as_deref().and_then(<[_]>::first) {
                Some((OperationKind::Revert, _)) => OperationKind::Revert,
                _ => OperationKind::CherryPick,
            };
            abort_only = read("sequencer/opts").is_some_and(|o| is_no_commit(&o));
            reword = None;
            (kind, None, None)
        } else if let Some(msg) = read("SQUASH_MSG") {
            // Only while something waits to be committed: a SQUASH_MSG
            // left over would go unnoticed into the next commit.
            if !self.index_differs()? {
                return Ok(None);
            }
            let first = first_line(&msg);
            let subject = first.filter(|l| !l.starts_with("Squashed commit of the following"));
            (OperationKind::Squash, subject, None)
        } else if let Some(msg) = read("MERGE_MSG") {
            if !self.index_differs()? {
                return Ok(None);
            }
            (OperationKind::CherryPickNoCommit, first_line(&msg), None)
        } else {
            return Ok(None);
        };
        let step = match (kind, todo) {
            (OperationKind::CherryPick | OperationKind::Revert, Some(todo)) if !abort_only => {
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
            editing: None,
            abort_only,
            reword,
        }))
    }

    /// A rebase or `git am`, from `rebase-merge/` or `rebase-apply/`
    /// (`dir`). Git writes the step and the branch in both; the onto is
    /// named as the user typed it, from the reflog of HEAD.
    fn rebase(&self, git_dir: &Path, dir: &str) -> Result<Operation, GitError> {
        let state = git_dir.join(dir);
        let read = |name: &str| {
            std::fs::read(state.join(name))
                .ok()
                .map(|b| String::from_utf8_lossy(&b).trim().to_string())
        };
        let number = |name: &str| read(name).and_then(|n| n.parse::<usize>().ok());
        let merge = dir == "rebase-merge";
        let (n, m) = if merge {
            (number("msgnum"), number("end"))
        } else {
            (number("next"), number("last"))
        };
        let step = n.zip(m).map(|(current, total)| Step {
            current: current.max(1),
            total: total.max(current),
        });
        if !merge && state.join("applying").exists() {
            return Ok(Operation {
                kind: OperationKind::Am,
                subject: None,
                target: None,
                step,
                editing: None,
                abort_only: false,
                reword: None,
            });
        }
        let subject = read("head-name")
            .filter(|h| h != "detached HEAD")
            .map(|h| h.strip_prefix("refs/heads/").unwrap_or(&h).to_string());
        let target = read("onto").map(|onto| onto_name(git_dir, &onto));
        // Stopped by `edit`: the commit is made and `amend` says so. An
        // `edit` that conflicts stops before, without `amend`.
        // The subject comes from HEAD, the commit just made: the line of
        // `done` is `edit <hash> <subject>` in older git and
        // `edit <hash> # <subject>` in newer.
        let stopped_by_edit = merge
            && state.join("amend").is_file()
            && read("done").is_some_and(|d| d.lines().last().is_some_and(is_edit));
        let editing = if stopped_by_edit {
            Some(first_line(self.message_of("HEAD")?.as_bytes()).unwrap_or_default())
        } else {
            None
        };
        // The old backend commits with the message of the patch and never
        // asks for one.
        let reword = if !merge {
            None
        } else if self.index_differs()? {
            Some(Reword::Editor)
        } else if editing.is_some() {
            Some(Reword::Amend)
        } else {
            None
        };
        Ok(Operation {
            kind: OperationKind::Rebase,
            subject,
            target,
            step,
            editing,
            abort_only: false,
            reword,
        })
    }

    /// Whether the index differs from HEAD or has conflicts: something
    /// waits to be committed. Blocks on git.
    pub fn index_differs(&self) -> Result<bool, GitError> {
        let mut cmd = self.git().command(Some(self.root()));
        cmd.args(["diff", "--cached", "--quiet", "--ignore-submodules"]);
        match self.git().run(cmd) {
            Ok(_) => Ok(false),
            Err(GitError::Failed { code: Some(1), .. }) => Ok(true),
            Err(e) => Err(e),
        }
    }

    /// The message git proposes to go on with `op` (story 51): the one of
    /// the commit a rebase stopped at, or `MERGE_MSG` (after `SQUASH_MSG`
    /// for a squash), without git's comments. Blocks on git.
    pub fn proposed_message(&self, op: &Operation) -> Result<String, GitError> {
        let (git_dir, _) = self.git_dirs()?;
        let read = |name: &str| {
            std::fs::read(git_dir.join(name))
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default()
        };
        let text = match (op.kind, op.reword) {
            (OperationKind::Rebase, Some(Reword::Amend)) => self.message_of("HEAD")?,
            (OperationKind::Rebase, _) => {
                // The commit's own message, `#` lines and all, when known.
                if let Some(m) = self.rebase_stop_message()? {
                    return Ok(m.trim_end().to_string() + "\n");
                }
                let message = read("rebase-merge/message");
                if message.trim().is_empty() {
                    self.message_of("REBASE_HEAD")?
                } else {
                    message
                }
            }
            (OperationKind::Squash, _) => read("SQUASH_MSG") + &read("MERGE_MSG"),
            _ => read("MERGE_MSG"),
        };
        Ok(strip_comments(&text, self.comment_char()?))
    }

    /// The exact message the commit of a rebase stopped with something to
    /// commit must get, when Ramal can tell (PRD 02, "Decidido en el corte
    /// 11"): the one of the commit picked (`REBASE_HEAD`) in a `pick` or
    /// `edit` that stopped on a conflict, or HEAD's in a chain of `fixup`
    /// (HEAD is the commit they join). `None` otherwise (a `squash` or a
    /// `fixup -C` in the chain, a `reword`, nothing staged, the old
    /// backend): git's own message is used. Git's file of the message is
    /// not used: newer git adds `# Conflicts:` to it, and the comments of a
    /// chain, which `core.commentChar=auto` keeps when the message has
    /// lines that start with `#`. Only the first word of the lines of
    /// `done` is read, which is the same in every version. Blocks on git.
    pub fn rebase_stop_message(&self) -> Result<Option<String>, GitError> {
        let (git_dir, _) = self.git_dirs()?;
        let Ok(done) = std::fs::read(git_dir.join("rebase-merge/done")) else {
            return Ok(None);
        };
        if !self.index_differs()? {
            return Ok(None);
        }
        let done = String::from_utf8_lossy(&done);
        let mut lines = done
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .rev();
        let words = |l: &str| -> (String, bool) {
            let mut w = l.split_whitespace();
            let verb = w.next().unwrap_or_default().to_string();
            let flag = w.next().is_some_and(|a| a.starts_with('-'));
            (verb, flag)
        };
        let Some((verb, flag)) = lines.next().map(words) else {
            return Ok(None);
        };
        match verb.as_str() {
            "pick" | "p" | "edit" | "e" if !flag => self.message_of("REBASE_HEAD").map(Some),
            "fixup" | "f" if !flag => {
                // Back to the commit the chain joins: only fixups between.
                for (verb, flag) in lines.map(words) {
                    match verb.as_str() {
                        "fixup" | "f" if !flag => {}
                        "pick" | "p" | "edit" | "e" | "reword" | "r" => {
                            return self.message_of("HEAD").map(Some);
                        }
                        _ => return Ok(None),
                    }
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    /// The full message of `rev`.
    fn message_of(&self, rev: &str) -> Result<String, GitError> {
        let mut cmd = self.git().command(Some(self.root()));
        cmd.args(["log", "-1", "--format=%B", rev, "--"]);
        let out = self.git().run(cmd)?;
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// `core.commentChar`, `#` unless it is one other character.
    fn comment_char(&self) -> Result<char, GitError> {
        let mut cmd = self.git().command(Some(self.root()));
        cmd.args(["config", "--get", "core.commentChar"]);
        let value = match self.git().run(cmd) {
            Ok(out) => String::from_utf8_lossy(out.stdout.trim_ascii()).into_owned(),
            Err(GitError::Failed { code: Some(1), .. }) => String::new(),
            Err(e) => return Err(e),
        };
        let mut chars = value.chars();
        Ok(match (chars.next(), chars.next()) {
            (Some(c), None) => c,
            _ => '#',
        })
    }

    /// Writes `message` where git can read it (`<git dir>/RAMAL_EDITMSG`)
    /// and returns that path. The editor of "Continue with another
    /// message…" copies it and removes it.
    pub fn write_message(&self, message: &str) -> Result<PathBuf, GitError> {
        let (git_dir, _) = self.git_dirs()?;
        let path = git_dir.join(MESSAGE_FILE);
        std::fs::write(&path, message).map_err(|e| GitError::Spawn {
            command: format!("write {}", path.display()),
            source: e,
        })?;
        Ok(path)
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

/// What a rebase goes onto, as the user typed it: the reflog of HEAD
/// says `rebase (start): checkout <name>` when it starts (`rebase -i (start)`
/// in older git, and `rebase: checkout <name>` with the old backend in
/// git 2.31). Its short hash if the reflog does not say.
fn onto_name(git_dir: &Path, onto: &str) -> String {
    let log = std::fs::read(git_dir.join("logs").join("HEAD")).unwrap_or_default();
    String::from_utf8_lossy(&log)
        .lines()
        .rev()
        .find_map(|line| {
            let (head, message) = line.split_once('\t')?;
            let new = head.split(' ').nth(1)?;
            let (action, name) = message.split_once(": checkout ")?;
            if !action.starts_with("rebase") {
                return None;
            }
            (new == onto && !name.trim().is_empty()).then(|| short_hash(name))
        })
        .unwrap_or_else(|| short_hash(onto))
}

/// Whether a line of `rebase-merge/done` is an `edit`.
fn is_edit(line: &str) -> bool {
    matches!(line.split_whitespace().next(), Some("edit" | "e"))
}

/// The first line of a message, if it has text.
fn first_line(msg: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(msg);
    let line = text.lines().next()?.trim();
    (!line.is_empty()).then(|| line.to_string())
}

/// Whether `sequencer/opts` says `no-commit = true`.
fn is_no_commit(opts: &[u8]) -> bool {
    String::from_utf8_lossy(opts).lines().any(|l| {
        let mut kv = l.splitn(2, '=').map(str::trim);
        kv.next() == Some("no-commit") && kv.next() == Some("true")
    })
}

/// A message as `git commit --cleanup=strip` leaves it: without the lines
/// that start with `comment`, the trailing spaces of each line and the
/// blank lines at both ends, and with one newline at the end.
pub fn strip_comments(text: &str, comment: char) -> String {
    let lines: Vec<&str> = text
        .lines()
        .filter(|l| !l.starts_with(comment))
        .map(str::trim_end)
        .collect();
    let mut out = String::new();
    let mut blank = false;
    for line in lines {
        if line.is_empty() {
            blank = !out.is_empty();
            continue;
        }
        if blank {
            out.push('\n');
            blank = false;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// A command for `GIT_EDITOR` or `GIT_SEQUENCE_EDITOR`: git runs it with
/// `sh -c '<command> "$@"'` and the file as its last argument, so every
/// word goes between single quotes, with `'` written `'\''`. A Windows
/// path without them would lose its `\` (PRD 02, "Rebase y Drop").
pub fn editor_command(program: &Path, args: &[&str]) -> String {
    let quote = |s: &str| format!("'{}'", s.replace('\'', r"'\''"));
    std::iter::once(quote(&program.to_string_lossy()))
        .chain(args.iter().map(|a| quote(a)))
        .collect::<Vec<_>>()
        .join(" ")
}
