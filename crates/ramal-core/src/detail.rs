//! The commit detail (PRD stories 27-31). Reading one starts three git
//! processes in parallel; commits are cached (LRU of 50) because their
//! detail never changes, the uncommitted changes are not.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use ramal_git::{
    ChangeKind, ChangedFile, CommitSummary, GitError, Lines, ObjectId, Repo, Signature,
    commit_object_command, commit_summary_command, compare_name_status_command,
    compare_numstat_command, is_signed, merge_changes, name_status_command, numstat_command,
    parse_commit_summary, parse_conflicts, parse_name_status, parse_numstat, parse_paths,
    parse_signature, parse_status_entries, signature_command, signature_command_without_trust,
    status_command, trust_bug, uncommitted_numstat_command, untracked_files_command,
};

use crate::compare::{Comparison, Ends};

/// Commit details kept per session.
pub const DETAIL_CACHE: usize = 50;

#[derive(Debug)]
pub struct CommitDetail {
    pub summary: CommitSummary,
    /// Compared with the first parent (or the empty tree for a root).
    pub files: Vec<ChangedFile>,
    /// Of a stash: the untracked files it keeps, all added. Empty for a
    /// commit.
    pub untracked: Vec<ChangedFile>,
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
        self.read(id, false)
    }

    /// The detail of a stash (PRD 01, story 39): its changes against its
    /// base, and the untracked files of its third parent apart. Blocks on
    /// git unless it is cached.
    pub fn stash(&self, id: ObjectId) -> Result<Arc<CommitDetail>, GitError> {
        self.read(id, true)
    }

    fn read(&self, id: ObjectId, stash: bool) -> Result<Arc<CommitDetail>, GitError> {
        if let Some(d) = self.cached(&id) {
            return Ok(d);
        }
        let (summary, files) = std::thread::scope(|s| {
            let files = s.spawn(|| self.files(&id));
            let git = self.repo.git();
            let summary = git.run(commit_summary_command(git, self.repo.root(), &id));
            (summary, join(files))
        });
        let summary = parse_commit_summary(&summary?.stdout)?;
        // The untracked files are a root commit: all of them are added.
        let untracked = match summary.parents.get(2) {
            Some(u) if stash => self.files(u)?,
            _ => Vec::new(),
        };
        let detail = Arc::new(CommitDetail {
            summary,
            files: files?,
            untracked,
        });
        let mut cache = self.cache.lock().unwrap();
        if cache.len() == DETAIL_CACHE {
            cache.pop_back();
        }
        cache.push_front((id, detail.clone()));
        Ok(detail)
    }

    /// The signature state of a commit (PRD 02, stories 43 and 44), `None` if
    /// it is not signed. Asked apart from [`Self::commit`], so that checking
    /// it (≈ 50 ms with gpg or ssh-keygen) does not hold the rest of the
    /// detail back. Blocks on git; never cached, so a key imported meanwhile
    /// counts the next time.
    pub fn signature(&self, id: ObjectId) -> Result<Option<Signature>, GitError> {
        let git = self.repo.git();
        let root = self.repo.root();
        let raw = git.run(commit_object_command(git, root, &id))?;
        if !is_signed(&raw.stdout) {
            return Ok(None);
        }
        let out = match git.run(signature_command(git, root, &id)) {
            Err(GitError::Failed { stderr, .. }) if trust_bug(&stderr) => {
                git.run(signature_command_without_trust(git, root, &id))?
            }
            out => out?,
        };
        Ok(Some(parse_signature(&out.stdout, &out.stderr)?))
    }

    /// The files of a commit against its first parent.
    fn files(&self, id: &ObjectId) -> Result<Vec<ChangedFile>, GitError> {
        let git = self.repo.git();
        let root = self.repo.root();
        let (names, stats) = std::thread::scope(|s| {
            let stats = s.spawn(|| git.run(numstat_command(git, root, id)));
            (git.run(name_status_command(git, root, id)), join(stats))
        });
        Ok(merge_changes(
            parse_name_status(&names?.stdout)?,
            parse_numstat(&stats?.stdout)?,
        ))
    }

    fn cached(&self, id: &ObjectId) -> Option<Arc<CommitDetail>> {
        let mut cache = self.cache.lock().unwrap();
        let i = cache.iter().position(|(k, _)| k == id)?;
        let entry = cache.remove(i)?;
        let d = entry.1.clone();
        cache.push_front(entry);
        Some(d)
    }

    /// The files that change between the ends of a comparison (PRD 02,
    /// stories 35-38): tree against tree, or a commit against the working
    /// tree with its untracked files apart. Blocks on git; never cached.
    pub fn compare(&self, ends: Ends) -> Result<Comparison, GitError> {
        let git = self.repo.git();
        let root = self.repo.root();
        let to = ends.to.as_ref();
        let (names, stats, untracked) = std::thread::scope(|s| {
            let stats = s.spawn(|| git.run(compare_numstat_command(git, root, &ends.from, to)));
            let untracked = s.spawn(|| match to {
                Some(_) => None,
                None => Some(git.run(untracked_files_command(git, root))),
            });
            (
                git.run(compare_name_status_command(git, root, &ends.from, to)),
                join(stats),
                join(untracked),
            )
        });
        let files = merge_changes(
            parse_name_status(&names?.stdout)?,
            parse_numstat(&stats?.stdout)?,
        );
        let untracked = match untracked {
            Some(out) => parse_paths(&out?.stdout)
                .into_iter()
                .map(|path| ChangedFile {
                    kind: ChangeKind::Added,
                    path,
                    old_path: None,
                    lines: Lines::Unknown,
                })
                .collect(),
            None => Vec::new(),
        };
        Ok(Comparison { files, untracked })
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
