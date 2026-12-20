//! The session of one open repository. For now it only loads the history;
//! refresh, details and the action queue come in later slices.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ramal_git::{GitError, Operation, Repo};

use crate::detail::DetailReader;
use crate::loader::{HistoryConfig, LoadEvent, LoadHandle};

/// What the working tree is like, for the uncommitted changes row and the
/// bar of the operation in progress.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorktreeState {
    /// Files that differ from HEAD, conflicts included.
    pub uncommitted: usize,
    /// Of those, the untracked ones (PRD 01, stories 45 and 46).
    pub untracked: usize,
    /// Files with unresolved conflicts, also outside an operation (a stash
    /// that did not apply cleanly).
    pub conflicts: Vec<String>,
    pub operation: Option<Operation>,
}

pub struct RepoSession {
    repo: Repo,
    generation: Arc<AtomicU64>,
    loading: Option<LoadHandle>,
    details: Arc<crate::detail::Cache>,
}

impl RepoSession {
    pub fn new(repo: Repo) -> Self {
        Self {
            repo,
            generation: Arc::default(),
            loading: None,
            details: DetailReader::new_cache(),
        }
    }

    /// Reads commit details from any thread; every reader of this session
    /// shares one LRU cache.
    pub fn details(&self) -> DetailReader {
        DetailReader::new(self.repo.clone(), self.details.clone())
    }

    /// Reads patches for the diff view from any thread.
    pub fn diffs(&self) -> crate::DiffReader {
        crate::DiffReader::new(self.repo.clone())
    }

    pub fn repo(&self) -> &Repo {
        &self.repo
    }

    /// Starts loading the history from scratch. The previous load, if any,
    /// is discarded: its process is killed and none of its events reach
    /// `sink` any more. Returns the generation of the new load.
    pub fn load_history(
        &mut self,
        config: HistoryConfig,
        mut sink: impl FnMut(LoadEvent) + Send + 'static,
    ) -> u64 {
        self.loading = None;
        let generation = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        let current = self.generation.clone();
        let forward = move |e: LoadEvent| {
            if current.load(Ordering::Acquire) == generation {
                sink(e);
            }
        };
        self.loading = Some(LoadHandle::start(
            self.repo.clone(),
            config,
            generation,
            forward,
        ));
        generation
    }

    /// Whether to show the "Acelera este repo" advice (PRD story 25): the
    /// repo has more than `min_commits` commits, no commit-graph, and git
    /// may use one (`core.commitGraph`). Only reads; blocks on git.
    pub fn should_offer_commit_graph(&self, min_commits: usize) -> Result<bool, GitError> {
        let graph = self.repo.commit_graph()?;
        if graph.present || !graph.enabled {
            return Ok(false);
        }
        self.repo.has_more_commits_than(min_commits)
    }

    /// Files that differ from HEAD (staged, unstaged and untracked), for
    /// the uncommitted changes row (PRD story 24). Blocks on git.
    pub fn uncommitted_files(&self) -> Result<usize, GitError> {
        let git = self.repo.git();
        let out = git.run(ramal_git::status_command(git, self.repo.root()))?;
        Ok(ramal_git::count_status_entries(&out.stdout))
    }

    /// The uncommitted files, those in conflict and the operation in
    /// progress (PRD 01, stories 31-33), from one `git status`. Blocks on
    /// git.
    pub fn worktree_state(&self) -> Result<WorktreeState, GitError> {
        let git = self.repo.git();
        let out = git.run(ramal_git::status_command(git, self.repo.root()))?;
        Ok(WorktreeState {
            uncommitted: ramal_git::count_status_entries(&out.stdout),
            untracked: ramal_git::count_untracked(&out.stdout),
            conflicts: ramal_git::parse_conflicts(&out.stdout),
            operation: self.repo.operation()?,
        })
    }

    /// Writes the commit-graph once the user accepted the advice. Blocks
    /// on git (seconds in a large repo).
    pub fn write_commit_graph(&self) -> Result<(), GitError> {
        self.repo.write_commit_graph()
    }

    /// Asks the current load for one more page (`HistoryConfig::more`).
    pub fn load_more(&self) {
        if let Some(l) = &self.loading {
            l.load_more();
        }
    }

    /// Lets the current load read the whole history.
    pub fn load_all(&self) {
        if let Some(l) = &self.loading {
            l.load_all();
        }
    }
}

impl Drop for RepoSession {
    fn drop(&mut self) {
        // Events of a load that outlives its session are dropped.
        self.generation.fetch_add(1, Ordering::AcqRel);
    }
}
