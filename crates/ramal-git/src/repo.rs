//! Opening a repository: its root, and the checks that must pass first.

use std::path::{Path, PathBuf};

use crate::{Git, GitError, ParseError, Refs, parse_show_ref, show_ref_command};

/// The commit-graph file of a repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommitGraph {
    pub present: bool,
    /// `core.commitGraph`: false means git ignores the file, so Ramal must
    /// not offer to write it.
    pub enabled: bool,
}

/// A SHA-1 repository with a work tree, opened at its root.
#[derive(Clone, Debug)]
pub struct Repo {
    git: Git,
    root: PathBuf,
}

impl Repo {
    /// Opens the repository that contains `path` (PRD story 5) and rejects
    /// what Ramal does not support (story 10).
    pub fn open(git: &Git, path: &Path) -> Result<Self, GitError> {
        let mut cmd = git.command(Some(path));
        cmd.args(["rev-parse", "--show-object-format", "--show-toplevel"]);
        let out = git.run(cmd).map_err(|e| match e {
            GitError::Failed { stderr, .. } if stderr.contains("not a git repository") => {
                GitError::NotARepository {
                    path: path.to_path_buf(),
                    stderr,
                }
            }
            e => e,
        })?;
        let (format, root) = parse_rev_parse(&out.stdout)?;
        if format != "sha1" {
            return Err(GitError::UnsupportedObjectFormat { format });
        }
        Ok(Self {
            git: git.clone(),
            root,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn git(&self) -> &Git {
        &self.git
    }

    /// Whether the repo has a commit-graph file (single or split chain)
    /// and whether git may use it (`core.commitGraph`, true by default).
    pub fn commit_graph(&self) -> Result<CommitGraph, GitError> {
        let mut cmd = self.git.command(Some(&self.root));
        cmd.args([
            "rev-parse",
            "--git-path",
            "objects/info/commit-graph",
            "--git-path",
            "objects/info/commit-graphs/commit-graph-chain",
        ]);
        let out = self.git.run(cmd)?;
        let present = String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| self.root.join(l.trim()))
            .any(|p| p.is_file());
        Ok(CommitGraph {
            present,
            enabled: self.config_bool("core.commitGraph")?.unwrap_or(true),
        })
    }

    /// `git commit-graph write --reachable`. The only write Ramal makes to
    /// `.git` on its own, and only with the user's permission (PRD story 25).
    pub fn write_commit_graph(&self) -> Result<(), GitError> {
        let mut cmd = self.git.command(Some(&self.root));
        cmd.args(["commit-graph", "write", "--reachable"]);
        self.git.run(cmd).map(drop)
    }

    /// Whether the branches, tags and remotes reach more than `n` commits.
    /// Unsorted, so git stops after `n + 1` even without a commit-graph.
    pub fn has_more_commits_than(&self, n: usize) -> Result<bool, GitError> {
        let mut cmd = self.git.command(Some(&self.root));
        cmd.args(["rev-list", "--count", "--branches", "--tags", "--remotes"])
            .arg(format!("--max-count={}", n.saturating_add(1)));
        let out = self.git.run(cmd)?;
        let count: usize = std::str::from_utf8(out.stdout.trim_ascii())
            .ok()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| ParseError::new("rev-list --count", &out.stdout))?;
        Ok(count > n)
    }

    /// The external diff tool: `diff.tool`, or else `merge.tool`, as `git
    /// difftool` chooses it. `None` when neither is set (or both are empty).
    pub fn difftool(&self) -> Result<Option<String>, GitError> {
        for key in ["diff.tool", "merge.tool"] {
            let mut cmd = self.git.command(Some(&self.root));
            cmd.args(["config", "--get", key]);
            match self.git.run(cmd) {
                Ok(out) => {
                    let tool = String::from_utf8_lossy(out.stdout.trim_ascii()).into_owned();
                    if !tool.is_empty() {
                        return Ok(Some(tool));
                    }
                }
                Err(GitError::Failed { code: Some(1), .. }) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(None)
    }

    /// A boolean setting; `None` when it is not set (`git config` exits
    /// with 1).
    fn config_bool(&self, key: &str) -> Result<Option<bool>, GitError> {
        let mut cmd = self.git.command(Some(&self.root));
        cmd.args(["config", "--type=bool", "--get", key]);
        match self.git.run(cmd) {
            Ok(out) => Ok(Some(out.stdout.trim_ascii() == b"true")),
            Err(GitError::Failed { code: Some(1), .. }) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// The repo's git dir and common dir, absolute. They differ in a
    /// linked worktree (`.git/worktrees/<name>` and the main `.git`).
    pub fn git_dirs(&self) -> Result<(PathBuf, PathBuf), GitError> {
        let mut cmd = self.git.command(Some(&self.root));
        cmd.args(["rev-parse", "--absolute-git-dir", "--git-common-dir"]);
        let out = self.git.run(cmd)?;
        let err = || ParseError::new("rev-parse --git-common-dir", &out.stdout);
        let text = std::str::from_utf8(&out.stdout).map_err(|_| err())?;
        let mut lines = text.lines().map(str::trim);
        let git_dir = PathBuf::from(lines.next().ok_or_else(err)?);
        // Relative to the folder git ran in.
        let common = self.root.join(lines.next().ok_or_else(err)?);
        Ok((git_dir, common))
    }

    /// The names of the remotes, as `git remote` lists them (sorted).
    pub fn remotes(&self) -> Result<Vec<String>, GitError> {
        let mut cmd = self.git.command(Some(&self.root));
        cmd.arg("remote");
        let out = self.git.run(cmd)?;
        Ok(String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect())
    }

    /// Which of `paths` (relative to the root, with `/`) `.gitignore`
    /// and friends leave out.
    pub fn ignored(&self, paths: &[String]) -> Result<Vec<String>, GitError> {
        let mut ignored = Vec::new();
        // In chunks, to stay well under the command line limit.
        for chunk in paths.chunks(100) {
            let mut cmd = self.git.command(Some(&self.root));
            cmd.args(["-c", "core.quotepath=false", "check-ignore", "--"])
                .args(chunk);
            match self.git.run(cmd) {
                Ok(out) => ignored.extend(
                    String::from_utf8_lossy(&out.stdout)
                        .lines()
                        .filter(|p| !p.is_empty())
                        .map(str::to_string),
                ),
                // None of them is ignored.
                Err(GitError::Failed { code: Some(1), .. }) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(ignored)
    }

    /// A cheap summary of HEAD and every ref (#13): two fingerprints
    /// differ when a commit, checkout, branch, tag, stash or fetch moved
    /// something. Editing files does not change it.
    pub fn fingerprint(&self) -> Result<Fingerprint, GitError> {
        let mut out = Vec::new();
        let mut head = self.git.command(Some(&self.root));
        head.args(["symbolic-ref", "-q", "HEAD"]);
        let mut refs = self.git.command(Some(&self.root));
        refs.args(["show-ref", "--head"]);
        // Dropping a stash other than the newest only changes the reflog.
        let mut stashes = self.git.command(Some(&self.root));
        stashes.args(["stash", "list", "--format=%H"]);
        for cmd in [head, refs, stashes] {
            match self.git.run(cmd) {
                Ok(o) => out.extend_from_slice(&o.stdout),
                // Detached HEAD, or no refs at all.
                Err(GitError::Failed { code: Some(1), .. }) => {}
                Err(e) => return Err(e),
            }
            out.push(0);
        }
        Ok(Fingerprint(out))
    }

    /// HEAD, branches, remote branches and tags. `git show-ref` exits with 1
    /// when there are no refs at all, which is not an error here.
    pub fn refs(&self) -> Result<Refs, GitError> {
        let mut refs = match self.git.run(show_ref_command(&self.git, &self.root)) {
            Ok(out) => parse_show_ref(&out.stdout)?,
            Err(GitError::Failed {
                code: Some(1),
                stderr,
                ..
            }) if stderr.trim().is_empty() => Refs::default(),
            Err(e) => return Err(e),
        };
        refs.head_branch = self.head_branch()?;
        Ok(refs)
    }

    /// `git symbolic-ref -q HEAD`, which exits with 1 when HEAD is
    /// detached.
    pub(crate) fn head_branch(&self) -> Result<Option<String>, GitError> {
        let mut cmd = self.git.command(Some(&self.root));
        cmd.args(["symbolic-ref", "-q", "HEAD"]);
        match self.git.run(cmd) {
            // Not `--short`, which says `heads/x` when there is a tag `x`.
            Ok(out) => {
                let full = String::from_utf8_lossy(&out.stdout);
                let full = full.trim();
                Ok(Some(
                    full.strip_prefix("refs/heads/").unwrap_or(full).to_string(),
                ))
            }
            Err(GitError::Failed { code: Some(1), .. }) => Ok(None),
            Err(e) => Err(e),
        }
    }
}

/// `<object format>\n<top level>\n`.
fn parse_rev_parse(out: &[u8]) -> Result<(String, PathBuf), ParseError> {
    let err = || ParseError::new("rev-parse output", out);
    let text = std::str::from_utf8(out).map_err(|_| err())?;
    let mut lines = text.lines();
    let format = lines.next().ok_or_else(err)?.trim().to_string();
    let root = lines.next().ok_or_else(err)?.trim();
    if root.is_empty() {
        return Err(err());
    }
    Ok((format, PathBuf::from(root)))
}

/// See [`Repo::fingerprint`]: only meant to be compared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fingerprint(Vec<u8>);
