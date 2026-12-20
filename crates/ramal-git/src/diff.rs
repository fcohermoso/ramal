//! Patches for the diff view (PRD stories 32-36, ADR 0003) and the external
//! difftool. Patches are git's own text, parsed later by the UI's diff
//! component; paths are not quoted (`core.quotepath=false`).

use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

use crate::{Git, ObjectId};

/// The tree with no files, to compare against when there is no parent.
pub const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// Options shared by every patch: whole files compared with git's own diff,
/// renames found, no colour, no external drivers.
const PATCH_OPTIONS: [&str; 5] = [
    "-p",
    "--find-renames",
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
];

/// The patch of a commit against its first parent, or adding every file
/// for a root commit.
pub fn commit_patch_command(git: &Git, repo: &Path, id: &ObjectId) -> Command {
    let mut cmd = git.command(Some(repo));
    cmd.args(["-c", "core.quotepath=false", "diff-tree", "-r"])
        .args(["--no-commit-id", "--root", "--diff-merges=first-parent"])
        .args(PATCH_OPTIONS)
        .arg(id.to_string());
    cmd
}

/// What the uncommitted changes are compared with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatchBase {
    Head,
    /// For a repo without commits.
    EmptyTree,
    /// Any commit: a comparison with the uncommitted changes (PRD 02,
    /// story 37).
    Commit(ObjectId),
}

/// The patch of the tracked files (index and working tree) against `base`.
/// Untracked files are not in it: see [`untracked_patch`].
pub fn uncommitted_patch_command(git: &Git, repo: &Path, base: PatchBase) -> Command {
    let mut cmd = git.command(Some(repo));
    cmd.args(["-c", "core.quotepath=false", "diff"])
        .arg(match base {
            PatchBase::Head => "HEAD".to_string(),
            PatchBase::EmptyTree => EMPTY_TREE.to_string(),
            PatchBase::Commit(id) => id.to_string(),
        })
        .args(PATCH_OPTIONS);
    cmd
}

/// The patch from commit `from` to commit `to`, tree against tree, without
/// their merge-base (PRD 02, story 35).
pub fn compare_patch_command(git: &Git, repo: &Path, from: &ObjectId, to: &ObjectId) -> Command {
    let mut cmd = git.command(Some(repo));
    cmd.args(["-c", "core.quotepath=false", "diff"])
        .arg(from.to_string())
        .arg(to.to_string())
        .args(PATCH_OPTIONS);
    cmd
}

/// The patch of one file from `rev` to the working tree (PRD 02, story 39:
/// "Diff with the working file").
pub fn working_file_patch_command(git: &Git, repo: &Path, rev: &ObjectId, path: &str) -> Command {
    let mut cmd = git.command(Some(repo));
    cmd.args(["-c", "core.quotepath=false", "diff"])
        .arg(rev.to_string())
        .args(PATCH_OPTIONS)
        .arg("--")
        .arg(path);
    cmd
}

/// The size in bytes of the file `path` in `rev` (`cat-file -s`); fails if
/// `rev` has no such file.
pub fn blob_size_command(git: &Git, repo: &Path, rev: &ObjectId, path: &str) -> Command {
    let mut cmd = git.command(Some(repo));
    cmd.args(["cat-file", "-s"]).arg(format!("{rev}:{path}"));
    cmd
}

/// The output of [`blob_size_command`].
pub fn parse_blob_size(out: &[u8]) -> Result<u64, crate::ParseError> {
    std::str::from_utf8(out)
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .ok_or_else(|| crate::ParseError::new("blob size", out))
}

/// The contents of the file `path` in `rev`, as stored (PRD 02, story 42).
pub fn blob_command(git: &Git, repo: &Path, rev: &ObjectId, path: &str) -> Command {
    let mut cmd = git.command(Some(repo));
    cmd.args(["cat-file", "blob"]).arg(format!("{rev}:{path}"));
    cmd
}

/// Whether `contents` are binary as git decides it: a NUL byte in the
/// first 8000 bytes.
pub fn is_binary(contents: &[u8]) -> bool {
    contents.iter().take(8000).any(|b| *b == 0)
}

/// A patch adding an untracked file, as `git diff --no-index` would write
/// it, without starting a process per file. A NUL byte in the first 8000
/// bytes makes it binary, as in git.
pub fn untracked_patch(path: &str, contents: &[u8]) -> String {
    let mut p = format!("diff --git a/{path} b/{path}\nnew file mode 100644\n");
    if contents.is_empty() {
        return p;
    }
    if is_binary(contents) {
        let _ = writeln!(p, "Binary files /dev/null and b/{path} differ");
        return p;
    }
    let text = String::from_utf8_lossy(contents);
    let ends_with_newline = text.ends_with('\n');
    let lines: Vec<&str> = text
        .strip_suffix('\n')
        .unwrap_or(&text)
        .split('\n')
        .collect();
    let _ = writeln!(p, "--- /dev/null\n+++ b/{path}");
    match lines.len() {
        1 => p.push_str("@@ -0,0 +1 @@\n"),
        n => {
            let _ = writeln!(p, "@@ -0,0 +1,{n} @@");
        }
    }
    for line in lines {
        let _ = writeln!(p, "+{line}");
    }
    if !ends_with_newline {
        p.push_str("\\ No newline at end of file\n");
    }
    p
}

/// What a file is compared with in the external difftool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DifftoolTarget {
    /// A commit against its first parent, or the empty tree for a root.
    Commit {
        id: ObjectId,
        parent: Option<ObjectId>,
    },
    /// The working tree against HEAD.
    Uncommitted,
    /// The working tree against any commit (PRD 02, stories 37 and 39).
    Working { base: ObjectId },
}

/// Opens one file in the configured difftool without asking (story 36).
pub fn difftool_command(git: &Git, repo: &Path, target: DifftoolTarget, path: &str) -> Command {
    let mut cmd = git.command(Some(repo));
    cmd.args(["difftool", "--no-prompt"]);
    match target {
        DifftoolTarget::Commit { id, parent } => {
            match parent {
                Some(p) => cmd.arg(p.to_string()),
                None => cmd.arg(EMPTY_TREE),
            };
            cmd.arg(id.to_string());
        }
        DifftoolTarget::Uncommitted => {
            cmd.arg("HEAD");
        }
        DifftoolTarget::Working { base } => {
            cmd.arg(base.to_string());
        }
    }
    cmd.arg("--").arg(path);
    cmd
}

/// The untracked files that are not ignored, NUL-separated and unquoted.
pub fn untracked_files_command(git: &Git, repo: &Path) -> Command {
    let mut cmd = git.command(Some(repo));
    cmd.args(["ls-files", "--others", "--exclude-standard", "-z"]);
    cmd
}

/// Paths from NUL-separated output such as `ls-files -z`.
pub fn parse_paths(out: &[u8]) -> Vec<String> {
    out.split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .map(|p| String::from_utf8_lossy(p).into_owned())
        .collect()
}
