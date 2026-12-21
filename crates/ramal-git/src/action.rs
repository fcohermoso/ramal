//! Write actions (PRD stories 41-44, and 32-34 of PRD 01): each one is a
//! single git command, but for the few that need several in a row (adding
//! and editing a remote).
//! The action queue in `ramal-core` runs them one at a time.

use std::process::Command;

use crate::{ConfigLevel, Git, GitError, OperationKind, PullFf, PushMode, Repo};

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
    /// an editor for the merge message. No Commit stops before the commit
    /// and forces `--no-ff`: a fast-forward would not stop (PRD 02,
    /// story 55).
    Merge {
        rev: String,
        no_ff: bool,
        no_commit: bool,
    },
    /// Squash (PRD 02, story 54): `merge --squash --ff <rev>` (`--ff`, so
    /// that `merge.ff=false` does not make git refuse it). `message` goes
    /// to `SQUASH_MSG`; when `commit` and git merged without conflicts, it
    /// is committed at once with it (`commit -F`), with one parent.
    /// Otherwise the squash waits with that message.
    Squash {
        rev: String,
        message: String,
        commit: bool,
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
    /// `git fetch --atomic <remote>` (PRD 01, stories 10 and 11): all the
    /// refs it brings are updated, or none. Prune Tags only acts with Prune,
    /// as in git.
    Fetch {
        remote: String,
        prune: bool,
        prune_tags: bool,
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
    /// `parent` (1-based) picks the side of a merge. No Commit (`-n`)
    /// leaves the changes staged; Record Origin (`-x`) appends "(cherry
    /// picked from commit …)" to the message (PRD 02, stories 55 and 56).
    CherryPick {
        commit: String,
        parent: Option<u32>,
        no_commit: bool,
        record_origin: bool,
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
    /// `stash` is its name, `stash@{n}`. `index`: Reinstate Index, which
    /// restores what was staged as staged.
    StashApply {
        stash: String,
        index: bool,
    },
    /// Apply, then drop the stash if it applied without conflicts.
    StashPop {
        stash: String,
        index: bool,
    },
    StashDrop {
        stash: String,
    },
    /// A new branch at the base of the stash, checked out, with the stash
    /// applied and dropped.
    StashBranch {
        name: String,
        stash: String,
    },
    /// Goes on with the operation in progress, with the message git
    /// proposes: no editor opens (`GIT_EDITOR=:`). A squash or a
    /// cherry-pick without commit is committed as it is (PRD 02,
    /// stories 52 and 53).
    Continue {
        kind: OperationKind,
    },
    /// Leaves out the commit that stopped a cherry-pick, revert or rebase,
    /// or the patch of `git am`.
    Skip {
        kind: OperationKind,
    },
    /// Puts everything back as it was before the operation.
    Abort {
        kind: OperationKind,
    },
    /// Goes on with the message the user wrote (PRD 02, story 51): git
    /// commits what is staged and runs `editor` (`GIT_EDITOR`, the
    /// command of `ramal --rebase-todo --message <file>`) for its
    /// message, which is kept as written. The author stays.
    ContinueEdited {
        kind: OperationKind,
        editor: String,
    },
    /// The message of the commit a rebase stopped to edit, with nothing
    /// staged: `commit --amend --only -F <file>`. Continue goes after.
    AmendMessage {
        file: String,
    },
    /// Rebases the current branch onto `onto`, a branch or a hash (PRD 02,
    /// stories 58-60). Ignore Date gives every commit of the range today's
    /// author date. No editor opens (`GIT_EDITOR=:`).
    Rebase {
        onto: String,
        ignore_date: bool,
    },
    /// An interactive rebase onto `base` (`--root` when `None`), whose list
    /// `editor` writes: the `GIT_SEQUENCE_EDITOR`, the command of
    /// `ramal --rebase-todo <plan>` (ADR 0006). Drop is one, with a single
    /// `drop`. Git asks for no message (`GIT_EDITOR=:`).
    RebaseInteractive {
        base: Option<String>,
        ignore_date: bool,
        editor: String,
    },
    /// `git add` of a file whose conflict is resolved.
    MarkResolved {
        path: String,
    },
    /// Puts `path` back as it is in `source`, in the index and in the
    /// working tree (PRD 02, story 41): its uncommitted changes are lost.
    RestoreFile {
        source: String,
        path: String,
    },
    /// The first half of Pull (PRD 01, story 16): brings `branch` of
    /// `remote` into its remote-tracking ref `tracking`, and nothing else.
    FetchUpstream {
        remote: String,
        branch: String,
        tracking: String,
    },
    /// The second half of Pull: merges the upstream (`origin/main`) as
    /// `pull.ff` says. Not `git pull`, so `pull.rebase` is ignored.
    MergeUpstream {
        upstream: String,
        ff: PullFf,
    },
    /// Sends the local `branch` to `dst` of `remote` (stories 15 and 18).
    /// Never tags: `--no-follow-tags` overrides `push.followTags`.
    Push {
        remote: String,
        branch: String,
        dst: String,
        set_upstream: bool,
        mode: PushMode,
    },
    /// Stashes the uncommitted changes (PRD 01, story 43), the untracked
    /// files too if `untracked`; without a message git writes its own.
    StashPush {
        message: Option<String>,
        untracked: bool,
    },
    /// Removes the untracked files and folders, never the ignored ones
    /// (story 45).
    Clean,
    /// Deletes `branch` on `remote` (PRD 01, story 20); git drops its
    /// remote-tracking ref too.
    DeleteRemoteBranch {
        remote: String,
        branch: String,
    },
    /// Fetch into local branch (story 22): moves the local branch `local`,
    /// never the current one, to `branch` of `remote`. Only a fast-forward
    /// unless `force` (Force Fetch).
    FetchInto {
        remote: String,
        branch: String,
        local: String,
        force: bool,
    },
    /// Sets `key` in the file of `scope` (PRD 04, story 5), replacing
    /// every value it had there: `git config --local|--global --replace-all`,
    /// the syntax from before git 2.46. The value goes after the key, so one
    /// that starts with `-` is not read as an option.
    SetConfig {
        scope: ConfigLevel,
        key: String,
        value: String,
    },
    /// Removes `key` from the file of `scope` (story 6): `--unset-all`, so
    /// that a key set twice goes too. Nothing else is touched.
    UnsetConfig {
        scope: ConfigLevel,
        key: String,
    },
    /// A new remote (PRD 04, story 8): `git remote add` and, with a push
    /// URL, `git remote set-url --push`. The fetch that may follow is an
    /// [`Action::Fetch`] of its own.
    AddRemote {
        name: String,
        fetch: String,
        push: Option<String>,
    },
    /// Edits a remote (story 9): `git remote rename` if the name changes,
    /// which keeps its branches following it, then its URLs. Without a
    /// push URL its `pushurl` goes, and the fetch one is used again.
    EditRemote {
        name: String,
        new_name: String,
        fetch: String,
        push: Option<String>,
    },
    /// `git remote remove` (story 10): its remote branches go, and the
    /// local branches that followed it stop doing so.
    RemoveRemote {
        name: String,
    },
    /// `git remote prune` (story 13): removes the remote branches gone from
    /// the remote, without bringing anything. It talks to the remote.
    PruneRemote {
        name: String,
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
            Self::Merge {
                rev,
                no_ff,
                no_commit,
            } => {
                let mut a = v(&["merge", "--no-edit"]);
                if *no_ff || *no_commit {
                    a.push("--no-ff".into());
                }
                if *no_commit {
                    a.push("--no-commit".into());
                }
                a.push(rev.clone());
                a
            }
            Self::Squash { rev, .. } => v(&["merge", "--squash", "--ff", rev]),
            Self::CheckoutRemote {
                remote_branch,
                name,
            } => v(&["checkout", "-b", name, remote_branch, "--"]),
            Self::DeleteTag { name } => v(&["tag", "-d", name]),
            // The full ref, in case a branch has the same name.
            Self::PushTag { name, remote } => {
                vec!["push".into(), remote.clone(), format!("refs/tags/{name}")]
            }
            Self::Fetch {
                remote,
                prune,
                prune_tags,
            } => {
                let mut a = v(&["fetch", "--atomic"]);
                if *prune {
                    a.push("--prune".into());
                    if *prune_tags {
                        a.push("--prune-tags".into());
                    }
                }
                a.push(remote.clone());
                a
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
            Self::CherryPick {
                commit,
                parent,
                no_commit,
                record_origin,
            } => {
                let mut a = v(&["cherry-pick"]);
                if *no_commit {
                    a.push("-n".into());
                }
                if *record_origin {
                    a.push("-x".into());
                }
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
            Self::StashApply { stash, index } => stash_args("apply", stash, *index),
            Self::StashPop { stash, index } => stash_args("pop", stash, *index),
            Self::StashDrop { stash } => v(&["stash", "drop", stash]),
            Self::StashBranch { name, stash } => v(&["stash", "branch", name, stash]),
            Self::Continue { kind } => operation_args(*kind, "--continue"),
            Self::Skip { kind } => operation_args(*kind, "--skip"),
            Self::Abort { kind } => operation_args(*kind, "--abort"),
            // Kept as written, `#` lines too.
            Self::ContinueEdited {
                kind: OperationKind::Rebase,
                ..
            } => v(&[
                "-c",
                "core.commentChar=auto",
                "-c",
                "commit.cleanup=whitespace",
                "rebase",
                "--continue",
            ]),
            // `commit`, not `--continue`: a cherry-pick or revert would
            // pass `--no-edit` without a terminal. The author still comes
            // from CHERRY_PICK_HEAD.
            Self::ContinueEdited { .. } => v(&["commit", "--cleanup=whitespace"]),
            Self::AmendMessage { file } => v(&[
                "commit",
                "--amend",
                "--only",
                "--cleanup=whitespace",
                "-F",
                file,
            ]),
            Self::Rebase { onto, ignore_date } => {
                let mut a = v(&[
                    "-c",
                    "rebase.updateRefs=false",
                    "-c",
                    "core.commentChar=auto",
                    "rebase",
                ]);
                if *ignore_date {
                    a.push("--reset-author-date".into());
                }
                a.push(onto.clone());
                a
            }
            Self::RebaseInteractive {
                base, ignore_date, ..
            } => {
                let mut a = v(&[
                    "-c",
                    "rebase.updateRefs=false",
                    "-c",
                    "rebase.missingCommitsCheck=ignore",
                    "-c",
                    "rebase.autoSquash=false",
                    "-c",
                    "core.commentChar=auto",
                    "rebase",
                    "-i",
                    "--no-autosquash",
                ]);
                if *ignore_date {
                    a.push("--reset-author-date".into());
                }
                a.push(base.clone().unwrap_or_else(|| "--root".into()));
                a
            }
            Self::MarkResolved { path } => v(&["add", "--", path]),
            Self::RestoreFile { source, path } => vec![
                "restore".into(),
                format!("--source={source}"),
                "--staged".into(),
                "--worktree".into(),
                "--".into(),
                path.clone(),
            ],
            Self::FetchUpstream {
                remote,
                branch,
                tracking,
            } => vec![
                "fetch".into(),
                remote.clone(),
                format!("+refs/heads/{branch}:{tracking}"),
            ],
            Self::MergeUpstream { upstream, ff } => {
                let mut a = v(&["merge", "--no-edit"]);
                a.extend(ff.flag().map(String::from));
                a.push(upstream.clone());
                a
            }
            Self::Push {
                remote,
                branch,
                dst,
                set_upstream,
                mode,
            } => {
                let mut a = v(&["push", "--no-follow-tags"]);
                if *set_upstream {
                    a.push("--set-upstream".into());
                }
                match mode {
                    PushMode::Normal => {}
                    // The hash Ramal shows, not the one of the remote-tracking
                    // ref, which a fetch may have moved meanwhile (story 19).
                    PushMode::ForceWithLease { expected } => a.push(format!(
                        "--force-with-lease=refs/heads/{dst}:{}",
                        expected.map(|e| e.to_string()).unwrap_or_default()
                    )),
                    PushMode::Force => a.push("--force".into()),
                }
                a.push(remote.clone());
                a.push(format!("refs/heads/{branch}:refs/heads/{dst}"));
                a
            }
            Self::StashPush { message, untracked } => {
                let mut a = v(&["stash", "push"]);
                if *untracked {
                    a.push("--include-untracked".into());
                }
                if let Some(m) = message {
                    a.extend(["-m".into(), m.clone()]);
                }
                a
            }
            Self::Clean => v(&["clean", "-fd"]),
            Self::DeleteRemoteBranch { remote, branch } => vec![
                "push".into(),
                remote.clone(),
                "--delete".into(),
                format!("refs/heads/{branch}"),
            ],
            Self::FetchInto {
                remote,
                branch,
                local,
                force,
            } => vec![
                "fetch".into(),
                remote.clone(),
                format!(
                    "{}refs/heads/{branch}:refs/heads/{local}",
                    if *force { "+" } else { "" }
                ),
            ],
            Self::SetConfig { scope, key, value } => {
                v(&["config", scope.flag(), "--replace-all", key, value])
            }
            Self::UnsetConfig { scope, key } => v(&["config", scope.flag(), "--unset-all", key]),
            Self::AddRemote { .. } | Self::EditRemote { .. } => self.steps().swap_remove(0).args,
            // Without `--`, as `remote rename`: older git counts their
            // arguments without parsing options. A name never starts with
            // `-` (see `is_valid_remote_name`).
            Self::RemoveRemote { name } => v(&["remote", "remove", name]),
            Self::PruneRemote { name } => v(&["remote", "prune", "--", name]),
        }
    }

    /// The commands of an action that takes several, in order: Ramal stops
    /// at the first that fails. Every other action is [`Self::args`] alone.
    fn steps(&self) -> Vec<GitStep> {
        let v = |a: &[&str]| GitStep {
            args: a.iter().map(|s| (*s).to_string()).collect(),
            missing_ok: false,
        };
        match self {
            Self::AddRemote { name, fetch, push } => {
                let mut steps = vec![v(&["remote", "add", "--", name, fetch])];
                if let Some(push) = push {
                    steps.push(v(&["remote", "set-url", "--push", "--", name, push]));
                }
                steps
            }
            Self::EditRemote {
                name,
                new_name,
                fetch,
                push,
            } => {
                let mut steps = Vec::new();
                if name != new_name {
                    steps.push(v(&["remote", "rename", name, new_name]));
                }
                steps.push(v(&["remote", "set-url", "--", new_name, fetch]));
                match push {
                    Some(push) => {
                        steps.push(v(&["remote", "set-url", "--push", "--", new_name, push]))
                    }
                    // Git exits with 5 when there was none to remove.
                    None => steps.push(GitStep {
                        missing_ok: true,
                        ..v(&[
                            "config",
                            "--local",
                            "--unset-all",
                            &format!("remote.{new_name}.pushurl"),
                        ])
                    }),
                }
                steps
            }
            _ => vec![GitStep {
                args: self.args(),
                missing_ok: false,
            }],
        }
    }

    /// What the user would type, shown when the action fails (story 40).
    pub fn command_line(&self) -> String {
        command_line(&self.args())
    }

    /// Whether it talks to a remote, and how: network actions show their
    /// progress and can be cancelled (PRD 01, stories 1-9).
    pub fn network(&self) -> Option<Network> {
        match self {
            Self::PushTag { .. } | Self::Push { .. } | Self::DeleteRemoteBranch { .. } => {
                Some(Network::Push)
            }
            Self::Fetch { .. }
            | Self::FetchUpstream { .. }
            | Self::FetchInto { .. }
            | Self::PruneRemote { .. } => Some(Network::Fetch),
            _ => None,
        }
    }

    /// The remote a network action talks to.
    pub fn remote(&self) -> Option<&str> {
        match self {
            Self::PushTag { remote, .. }
            | Self::Push { remote, .. }
            | Self::Fetch { remote, .. }
            | Self::FetchUpstream { remote, .. }
            | Self::DeleteRemoteBranch { remote, .. }
            | Self::FetchInto { remote, .. } => Some(remote),
            Self::PruneRemote { name } => Some(name),
            _ => None,
        }
    }

    /// The arguments Ramal runs: [`Self::args`], with `--progress` for a
    /// network action (git writes no progress to a pipe without it).
    /// `git remote prune` writes none and has no such option.
    pub fn run_args(&self) -> Vec<String> {
        let mut args = self.args();
        if self.network().is_some() && !matches!(self, Self::PruneRemote { .. }) {
            args.insert(1, "--progress".into());
        }
        args
    }

    fn command(&self, git: &Git, repo: &Repo) -> Command {
        let mut cmd = git.command(Some(repo.root()));
        cmd.args(self.args());
        // Any of them may commit, and an editor in the hidden console would
        // wait forever: `:` opens none (PRD 02, story 49).
        match self {
            Self::Continue { .. }
            | Self::Skip { .. }
            | Self::Abort { .. }
            | Self::AmendMessage { .. }
            | Self::Rebase { .. } => {
                cmd.env("GIT_EDITOR", ":");
            }
            Self::RebaseInteractive { editor, .. } => {
                cmd.env("GIT_EDITOR", ":")
                    .env("GIT_SEQUENCE_EDITOR", editor);
            }
            Self::ContinueEdited { editor, .. } => {
                cmd.env("GIT_EDITOR", editor);
            }
            _ => {}
        }
        cmd
    }
}

/// One command of an action that runs several.
struct GitStep {
    args: Vec<String>,
    /// Exit code 5 of `git config --unset-all` (nothing to remove) is not a
    /// failure.
    missing_ok: bool,
}

impl GitStep {
    fn command_line(&self) -> String {
        command_line(&self.args)
    }
}

/// What the user would type for `git <args>`.
fn command_line(args: &[String]) -> String {
    let mut line = String::from("git");
    for a in args {
        line.push(' ');
        if a.is_empty() || a.contains([' ', '"', '\'']) {
            line.push_str(&format!("{a:?}"));
        } else {
            line.push_str(a);
        }
    }
    line
}

/// The arguments of `verb` (`--continue`, `--skip`, `--abort`) for the
/// operation `kind`. A rebase or `git am` takes its message from the
/// commit, so `core.commentChar=auto` keeps its lines that start with `#`;
/// the others read `MERGE_MSG`, whose `# Conflicts:` that same option
/// would keep (PRD 02, "Decidido en el corte 8").
fn operation_args(kind: OperationKind, verb: &str) -> Vec<String> {
    let auto = ["-c", "core.commentChar=auto"];
    let a: Vec<&str> = match (kind, verb) {
        (OperationKind::Rebase, _) => auto.iter().copied().chain(["rebase", verb]).collect(),
        (OperationKind::Am, _) => auto.iter().copied().chain(["am", verb]).collect(),
        // Not git operations: they end with a commit, or back at HEAD.
        (OperationKind::Squash | OperationKind::CherryPickNoCommit, "--abort") => {
            vec!["reset", "--merge"]
        }
        (OperationKind::Squash | OperationKind::CherryPickNoCommit, _) => {
            vec!["commit", "--no-edit", "--cleanup=strip"]
        }
        (OperationKind::Merge, _) => vec!["merge", verb],
        (OperationKind::CherryPick, _) => vec!["cherry-pick", verb],
        (OperationKind::Revert, _) => vec!["revert", verb],
    };
    a.into_iter().map(String::from).collect()
}

/// `git stash apply|pop [--index] <stash>`.
fn stash_args(verb: &str, stash: &str, index: bool) -> Vec<String> {
    let mut a = vec!["stash".to_string(), verb.to_string()];
    if index {
        a.push("--index".into());
    }
    a.push(stash.to_string());
    a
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

/// Runs `cmd` to completion and gives everything git printed, stdout and
/// stderr, as is; `line` names it when it fails.
fn run_command(cmd: Command, line: String) -> Result<String, ActionError> {
    run_command_with(cmd, line, &[])
}

/// Like [`run_command`], with the exit codes in `also_ok` taken as success.
fn run_command_with(
    mut cmd: Command,
    line: String,
    also_ok: &[i32],
) -> Result<String, ActionError> {
    let fail = |output: String| ActionError {
        command: line.clone(),
        output,
        cancelled: false,
    };
    let out = cmd.output().map_err(|e| fail(e.to_string()))?;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !stderr.is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&stderr);
    }
    if out.status.success() || out.status.code().is_some_and(|c| also_ok.contains(&c)) {
        Ok(text)
    } else {
        Err(fail(text.trim_end().to_string()))
    }
}

impl Repo {
    /// Runs `action` to completion. Blocks on git. A network action goes
    /// through [`Self::run_network_action`], without progress.
    pub fn run_action(&self, action: &Action) -> Result<String, ActionError> {
        if action.network().is_some() {
            return self.run_network_action(action, &crate::CancelToken::new(), |_| {});
        }
        if let Action::Squash {
            message, commit, ..
        } = action
        {
            return self.run_squash(action, message, *commit);
        }
        if matches!(action, Action::AddRemote { .. } | Action::EditRemote { .. }) {
            return self.run_steps(action.steps());
        }
        run_command(action.command(self.git(), self), action.command_line())
    }

    /// Runs `steps` in order and gives what all of them printed; a failure
    /// names its own command.
    fn run_steps(&self, steps: Vec<GitStep>) -> Result<String, ActionError> {
        let mut text = String::new();
        for step in steps {
            let mut cmd = self.git().command(Some(self.root()));
            cmd.args(&step.args);
            let also_ok: &[i32] = if step.missing_ok { &[5] } else { &[] };
            text.push_str(&run_command_with(cmd, step.command_line(), also_ok)?);
        }
        Ok(text)
    }

    /// `merge --squash`, then Ramal's message in `SQUASH_MSG` and, if git
    /// merged without conflicts and `commit`, the commit (PRD 02, "Squash,
    /// No Commit y Record Origin"). With nothing to squash git writes no
    /// `SQUASH_MSG`, and nothing is written or committed.
    fn run_squash(
        &self,
        action: &Action,
        message: &str,
        commit: bool,
    ) -> Result<String, ActionError> {
        let merged = run_command(action.command(self.git(), self), action.command_line());
        let fail = |output: String| ActionError {
            command: action.command_line(),
            output,
            cancelled: false,
        };
        let (git_dir, _) = self.git_dirs().map_err(|e| fail(e.to_string()))?;
        let file = git_dir.join("SQUASH_MSG");
        if !file.is_file() {
            return merged;
        }
        let mut text = message.trim_end().to_string();
        text.push('\n');
        std::fs::write(&file, text).map_err(|e| fail(e.to_string()))?;
        let out = merged?;
        if !commit || !self.index_differs().map_err(|e| fail(e.to_string()))? {
            return Ok(out);
        }
        let file = file.to_string_lossy().into_owned();
        let args = ["commit", "--cleanup=whitespace", "-F", file.as_str()];
        let mut cmd = self.git().command(Some(self.root()));
        cmd.args(args).env("GIT_EDITOR", ":");
        let committed = run_command(cmd, format!("git {}", args.join(" ")))?;
        Ok(out + &committed)
    }

    /// The subjects of the commits a merge of `rev` would bring
    /// (`HEAD..rev`), oldest first: the message of a Squash (PRD 02,
    /// story 54). Blocks on git.
    pub fn subjects_to_merge(&self, rev: &str) -> Result<Vec<String>, GitError> {
        let mut cmd = self.git().command(Some(self.root()));
        cmd.args([
            "log",
            "--no-color",
            "--format=%s",
            "--reverse",
            &format!("HEAD..{rev}"),
            "--",
        ]);
        let out = self.git().run(cmd)?;
        Ok(String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::to_string)
            .collect())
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

    /// Whether git accepts `name` for a remote (PRD 04, story 8): as
    /// `git remote add` checks it, `refs/remotes/<name>/x` must be a valid
    /// ref name.
    pub fn is_valid_remote_name(&self, name: &str) -> Result<bool, GitError> {
        if name.is_empty() || name.starts_with('-') {
            return Ok(false);
        }
        self.is_valid_ref_name("refs/remotes/", &format!("{name}/x"))
    }

    /// What [`Action::Clean`] would remove, as `git clean -nd` lists it: a
    /// folder with nothing tracked counts once, with its trailing `/`.
    /// Blocks on git.
    pub fn clean_preview(&self) -> Result<Vec<String>, GitError> {
        let mut cmd = self.git().command(Some(self.root()));
        cmd.args(["-c", "core.quotePath=false", "clean", "-nd"]);
        let out = self.git().run(cmd)?;
        Ok(String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|l| l.strip_prefix("Would remove "))
            .map(str::to_string)
            .collect())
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
