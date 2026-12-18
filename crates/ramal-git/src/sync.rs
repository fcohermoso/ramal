//! Pull and Push of the tab bar (PRD 01, stories 15-19): the upstream of
//! each branch, the counters ↓n ↑n of the current one, read in local, and
//! what Pull and Push run.

use std::collections::{BTreeMap, BTreeSet};

use crate::{Action, GitError, ObjectId, ParseError, Repo};

/// `pull.ff`, which Pull follows (story 16).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PullFf {
    /// Not set: a fast-forward when possible, a merge commit otherwise.
    #[default]
    Default,
    /// `true`: the same, said out loud (`--ff`).
    FastForward,
    /// `only`: fails unless it can fast-forward.
    Only,
    /// `false`: always a merge commit.
    NoFf,
}

impl PullFf {
    /// The flag of `git merge`, if any.
    pub fn flag(self) -> Option<&'static str> {
        match self {
            Self::Default => None,
            Self::FastForward => Some("--ff"),
            Self::Only => Some("--ff-only"),
            Self::NoFf => Some("--no-ff"),
        }
    }

    /// As git reads the value: `only` or a boolean. Anything else is left
    /// to git, as if it were not set.
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "only" => Self::Only,
            "true" | "yes" | "on" | "1" => Self::FastForward,
            "false" | "no" | "off" | "0" => Self::NoFf,
            _ => Self::Default,
        }
    }
}

/// How Push Branch… overwrites the remote (story 18). Always starts in
/// [`PushMode::Normal`] (story 47).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PushMode {
    #[default]
    Normal,
    /// Overwrites only if the remote branch is still at `expected`, the
    /// hash Ramal shows; `None` when Ramal has never seen it, which then
    /// must not exist (story 19).
    ForceWithLease {
        expected: Option<ObjectId>,
    },
    Force,
}

/// The remote branch a local branch follows (`branch.<name>.remote` and
/// `branch.<name>.merge`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Upstream {
    /// `origin`, or `.` when it is another local branch.
    pub remote: String,
    /// The branch on the remote, without `refs/heads/`.
    pub branch: String,
    /// The ref that follows it here: `refs/remotes/origin/main`.
    pub tracking: String,
}

impl Upstream {
    /// `origin/main`, as the graph names it.
    pub fn name(&self) -> &str {
        self.tracking
            .strip_prefix("refs/remotes/")
            .or_else(|| self.tracking.strip_prefix("refs/heads/"))
            .unwrap_or(&self.tracking)
    }

    /// Another local branch: there is nothing to fetch.
    pub fn is_local(&self) -> bool {
        self.remote == "."
    }
}

/// What Pull and Push need to know of the repo, read at each refresh.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncState {
    /// The branch HEAD is on; `None` when it is detached.
    pub branch: Option<String>,
    /// Every local branch, by name.
    pub branches: BTreeSet<String>,
    /// The upstream of each local branch that has one.
    pub upstreams: BTreeMap<String, Upstream>,
    /// Where each remote branch (`origin/main`) points, as Ramal sees it.
    pub remote_heads: BTreeMap<String, ObjectId>,
    /// Commits of the current branch that its upstream lacks, and the
    /// other way round; `None` without an upstream (or when its ref is
    /// gone).
    pub ahead_behind: Option<(usize, usize)>,
    pub pull_ff: PullFf,
}

impl SyncState {
    /// The upstream of the current branch.
    pub fn upstream(&self) -> Option<&Upstream> {
        self.upstreams.get(self.branch.as_deref()?)
    }

    /// Fetch of the upstream and merge of it (story 16); `None` when HEAD
    /// is detached or the branch has no upstream.
    pub fn pull(&self) -> Option<Vec<Action>> {
        let up = self.upstream()?;
        let merge = Action::MergeUpstream {
            upstream: up.name().to_string(),
            ff: self.pull_ff,
        };
        if up.is_local() {
            return Some(vec![merge]);
        }
        Some(vec![
            Action::FetchUpstream {
                remote: up.remote.clone(),
                branch: up.branch.clone(),
                tracking: up.tracking.clone(),
            },
            merge,
        ])
    }

    /// Push of the current branch to its upstream (story 15); `None` when
    /// HEAD is detached or there is no upstream (the dialog asks then).
    pub fn push(&self) -> Option<Action> {
        let branch = self.branch.clone()?;
        let up = self.upstream()?;
        Some(Action::Push {
            remote: up.remote.clone(),
            branch,
            dst: up.branch.clone(),
            set_upstream: false,
            mode: PushMode::Normal,
        })
    }
}

impl SyncState {
    /// Pull into current branch… of a remote branch (PRD 01, story 23):
    /// fetch of `branch` of `remote` and merge of it, with `--no-ff` if
    /// `no_ff`. Like Pull, not `git pull`: `pull.rebase` is ignored.
    pub fn pull_from(remote: &str, branch: &str, no_ff: bool) -> Vec<Action> {
        vec![
            Action::FetchUpstream {
                remote: remote.to_string(),
                branch: branch.to_string(),
                tracking: format!("refs/remotes/{remote}/{branch}"),
            },
            Action::MergeUpstream {
                upstream: format!("{remote}/{branch}"),
                ff: if no_ff { PullFf::NoFf } else { PullFf::Default },
            },
        ]
    }

    /// The checkout of the local `branch` named as the remote branch
    /// `remote_branch` (`origin/x`), and a fast-forward to it (story 24).
    /// If they have diverged the merge fails and the checkout stays.
    pub fn checkout_and_pull(branch: &str, remote_branch: &str) -> Vec<Action> {
        vec![
            Action::CheckoutBranch {
                name: branch.to_string(),
            },
            Action::MergeUpstream {
                upstream: remote_branch.to_string(),
                ff: PullFf::Only,
            },
        ]
    }
}

/// The remote and the branch of a remote branch as the graph names it
/// (`origin/feature/x`): the longest of `remotes` that prefixes it.
pub fn split_remote_branch<'a>(name: &'a str, remotes: &[String]) -> Option<(&'a str, &'a str)> {
    remotes
        .iter()
        .filter_map(|r| {
            let branch = name.strip_prefix(r.as_str())?.strip_prefix('/')?;
            (!branch.is_empty()).then(|| (&name[..r.len()], branch))
        })
        .max_by_key(|(r, _)| r.len())
}

impl Repo {
    /// Reads the upstreams, the remote branches, the counters of the
    /// current branch and `pull.ff`. Blocks on git; only reads, in local.
    pub fn sync_state(&self) -> Result<SyncState, GitError> {
        let mut cmd = self.git().command(Some(self.root()));
        cmd.args([
            "for-each-ref",
            "--format=%(refname)%00%(objectname)%00%(upstream)%00%(upstream:remotename)%00%(upstream:remoteref)",
            "refs/heads",
            "refs/remotes",
        ]);
        let out = self.git().run(cmd)?;
        let mut state = parse_refs(&out.stdout)?;
        state.branch = self.head_branch()?;
        state.pull_ff = self.pull_ff()?;
        state.ahead_behind = match (&state.branch, state.upstream()) {
            (Some(branch), Some(up)) if self.has_ref(&up.tracking, &state) => {
                Some(self.ahead_behind(branch, &up.tracking)?)
            }
            _ => None,
        };
        Ok(state)
    }

    fn has_ref(&self, full: &str, state: &SyncState) -> bool {
        match full.strip_prefix("refs/remotes/") {
            Some(name) => state.remote_heads.contains_key(name),
            // A local upstream: it is there unless it was deleted.
            None => full
                .strip_prefix("refs/heads/")
                .is_some_and(|b| state.branch.as_deref() == Some(b) || self.branch_exists(b)),
        }
    }

    fn branch_exists(&self, name: &str) -> bool {
        let mut cmd = self.git().command(Some(self.root()));
        cmd.args([
            "show-ref",
            "--verify",
            "--quiet",
            &format!("refs/heads/{name}"),
        ]);
        self.git().run(cmd).is_ok()
    }

    /// `git rev-list --left-right --count <branch>...<upstream>`.
    fn ahead_behind(&self, branch: &str, upstream: &str) -> Result<(usize, usize), GitError> {
        let mut cmd = self.git().command(Some(self.root()));
        cmd.args(["rev-list", "--left-right", "--count"])
            .arg(format!("refs/heads/{branch}...{upstream}"))
            .arg("--");
        let out = self.git().run(cmd)?;
        let err = || ParseError::new("rev-list --left-right --count", &out.stdout);
        let text = std::str::from_utf8(&out.stdout).map_err(|_| err())?;
        let mut n = text.split_whitespace().map(str::parse::<usize>);
        match (n.next(), n.next()) {
            (Some(Ok(ahead)), Some(Ok(behind))) => Ok((ahead, behind)),
            _ => Err(err().into()),
        }
    }

    /// `git config --get pull.ff`.
    fn pull_ff(&self) -> Result<PullFf, GitError> {
        let mut cmd = self.git().command(Some(self.root()));
        cmd.args(["config", "--get", "pull.ff"]);
        match self.git().run(cmd) {
            Ok(out) => Ok(PullFf::parse(&String::from_utf8_lossy(&out.stdout))),
            Err(GitError::Failed { code: Some(1), .. }) => Ok(PullFf::Default),
            Err(e) => Err(e),
        }
    }
}

/// Lines of `refname NUL objectname NUL upstream NUL remote NUL remoteref`.
fn parse_refs(out: &[u8]) -> Result<SyncState, ParseError> {
    let mut state = SyncState::default();
    for line in out.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let err = || ParseError::new("for-each-ref line", line);
        let text = std::str::from_utf8(line).map_err(|_| err())?;
        let mut f = text.split('\0');
        let (Some(name), Some(hash), Some(tracking), Some(remote), Some(merge)) =
            (f.next(), f.next(), f.next(), f.next(), f.next())
        else {
            return Err(err());
        };
        if let Some(branch) = name.strip_prefix("refs/heads/") {
            state.branches.insert(branch.to_string());
            let merge = merge.strip_prefix("refs/heads/").unwrap_or(merge);
            if !tracking.is_empty() && !remote.is_empty() && !merge.is_empty() {
                state.upstreams.insert(
                    branch.to_string(),
                    Upstream {
                        remote: remote.to_string(),
                        branch: merge.to_string(),
                        tracking: tracking.to_string(),
                    },
                );
            }
        } else if let Some(remote) = name.strip_prefix("refs/remotes/") {
            // The symbolic `origin/HEAD` is not a branch.
            if remote.ends_with("/HEAD") {
                continue;
            }
            let id = ObjectId::from_hex(hash.as_bytes()).ok_or_else(err)?;
            state.remote_heads.insert(remote.to_string(), id);
        }
    }
    Ok(state)
}
