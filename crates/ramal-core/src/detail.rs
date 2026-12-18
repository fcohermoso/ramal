//! The commit detail (PRD stories 27-31). Reading one starts three git
//! processes in parallel; commits are cached (LRU of 50) because their
//! detail never changes, the uncommitted changes are not.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use ramal_git::{
    ChangedFile, CommitSummary, GitError, ObjectId, Repo, commit_summary_command, merge_changes,
    name_status_command, numstat_command, parse_commit_summary, parse_conflicts, parse_name_status,
    parse_numstat, parse_status_entries, status_command, uncommitted_numstat_command,
};

/// Commit details kept per session.
pub const DETAIL_CACHE: usize = 50;

#[derive(Debug)]
pub struct CommitDetail {
    pub summary: CommitSummary,
    /// Compared with the first parent (or the empty tree for a root).
    pub files: Vec<ChangedFile>,
}

pub(crate) type Cache = Mutex<VecDeque<(ObjectId, Arc<CommitDetail>)>>;

/// Reads details of one repo, from any thread. Clones share the cache.
#[derive(Clone)]
pub struct DetailReader {
    repo: Repo,
    cache: Arc<Cache>,
}

impl DetailReader {
    pub(crate) fn new(repo: Repo, cache: Arc<Cache>) -> Self {
        Self { repo, cache }
    }

    pub(crate) fn new_cache() -> Arc<Cache> {
        Arc::new(Mutex::new(VecDeque::with_capacity(DETAIL_CACHE)))
    }

    /// The detail of a commit. Blocks on git unless it is cached.
    pub fn commit(&self, id: ObjectId) -> Result<Arc<CommitDetail>, GitError> {
        if let Some(d) = self.cached(&id) {
            return Ok(d);
        }
        let git = self.repo.git();
        let root = self.repo.root();
        let (summary, names, stats) = std::thread::scope(|s| {
            let names = s.spawn(|| git.run(name_status_command(git, root, &id)));
            let stats = s.spawn(|| git.run(numstat_command(git, root, &id)));
            let summary = git.run(commit_summary_command(git, root, &id));
            (summary, join(names), join(stats))
        });
        let detail = Arc::new(CommitDetail {
            summary: parse_commit_summary(&summary?.stdout)?,
            files: merge_changes(
                parse_name_status(&names?.stdout)?,
                parse_numstat(&stats?.stdout)?,
            ),
        });
        let mut cache = self.cache.lock().unwrap();
        if cache.len() == DETAIL_CACHE {
            cache.pop_back();
        }
        cache.push_front((id, detail.clone()));
        Ok(detail)
    }

    fn cached(&self, id: &ObjectId) -> Option<Arc<CommitDetail>> {
        let mut cache = self.cache.lock().unwrap();
        let i = cache.iter().position(|(k, _)| k == id)?;
        let entry = cache.remove(i)?;
        let d = entry.1.clone();
        cache.push_front(entry);
        Some(d)
    }

    /// The uncommitted changes against HEAD, untracked files as added
    /// (story 31). Blocks on git; never cached.
    pub fn uncommitted(&self) -> Result<Vec<ChangedFile>, GitError> {
        let git = self.repo.git();
        let root = self.repo.root();
        let (status, stats) = std::thread::scope(|s| {
            let stats = s.spawn(|| git.run(uncommitted_numstat_command(git, root)));
            (git.run(status_command(git, root)), join(stats))
        });
        // Without commits there is no HEAD to compare with: no counts.
        let stats = match stats {
            Ok(out) => parse_numstat(&out.stdout)?,
            Err(GitError::Failed { .. }) => Vec::new(),
            Err(e) => return Err(e),
        };
        let status = status?.stdout;
        // Files in conflict have their own group (PRD 01, story 33).
        let conflicts = parse_conflicts(&status);
        let mut changes = parse_status_entries(&status)?;
        changes.retain(|c| !conflicts.contains(&c.path));
        Ok(merge_changes(changes, stats))
    }
}

fn join<T>(h: std::thread::ScopedJoinHandle<'_, T>) -> T {
    h.join().expect("git reader thread panicked")
}
