//! Watching a repo for changes made outside Ramal (#13, PRD story 46).
//! Two levels: changes to refs refresh the graph; changes to the working
//! tree or the index only recount the uncommitted row. `.git/objects` is
//! never looked at.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};
use ramal_git::{GitError, Repo};

/// What a change on disk asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Change {
    /// HEAD, a branch, a tag, the stash or the config moved: reload the
    /// history.
    Refs,
    /// A file, the index or an operation in progress changed: recount the
    /// uncommitted changes and read the operation again.
    WorkTree,
    /// `.ramal.toml` or `.vscode/vscode-git-graph.json` changed (PRD 04,
    /// story 28): read the shared configuration again. They are files of
    /// the working tree too, so the uncommitted changes are recounted.
    RepoConfig,
}

/// Where a repo keeps its files. In a linked worktree `git_dir` is
/// `.git/worktrees/<name>` of the main repo and `common_dir` its `.git`.
#[derive(Clone, Debug)]
pub struct GitPaths {
    pub root: PathBuf,
    pub git_dir: PathBuf,
    pub common_dir: PathBuf,
}

/// What a change at `path` asks for, if anything.
pub fn classify(paths: &GitPaths, path: &Path) -> Option<Change> {
    if path.extension().is_some_and(|e| e == "lock") {
        return None;
    }
    // The worktree's own files first: in a linked worktree they live
    // inside the common dir.
    if let Ok(rel) = path.strip_prefix(&paths.git_dir) {
        if rel == Path::new("HEAD") {
            return Some(Change::Refs);
        }
        // The index, and an operation in progress starting, stopping or
        // moving on (PRD story 31).
        if rel == Path::new("index") || is_operation_file(rel) {
            return Some(Change::WorkTree);
        }
        if paths.git_dir != paths.common_dir {
            return None;
        }
    }
    if let Ok(rel) = path.strip_prefix(&paths.common_dir) {
        let refs = rel == Path::new("packed-refs")
            || rel == Path::new("config")
            || rel == Path::new("logs/refs/stash")
            || (rel.starts_with("refs") && rel != Path::new("refs"));
        return refs.then_some(Change::Refs);
    }
    let rel = path.strip_prefix(&paths.root).ok()?;
    if crate::shared_config::is_shared_file(rel) {
        return Some(Change::RepoConfig);
    }
    let in_git = rel
        .components()
        .next()
        .is_none_or(|c| c.as_os_str() == ".git");
    (!in_git).then_some(Change::WorkTree)
}

/// The files of the git dir that say an operation is in progress: the
/// marks of merge, cherry-pick and revert, the state of a rebase or `git
/// am`, and the messages of a squash or a cherry-pick without commit (PRD
/// 02, stories 49-53).
fn is_operation_file(rel: &Path) -> bool {
    [
        "MERGE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "SQUASH_MSG",
        "MERGE_MSG",
    ]
    .iter()
    .any(|f| rel == Path::new(f))
        || ["sequencer", "rebase-merge", "rebase-apply"]
            .iter()
            .any(|d| rel.starts_with(d))
}

/// Quiet time after the last change to refs before the graph reloads.
pub const REFS_DEBOUNCE: Duration = Duration::from_millis(250);
/// Quiet time after the last change to the working tree before the
/// uncommitted row is recounted.
pub const WORKTREE_DEBOUNCE: Duration = Duration::from_millis(500);
/// A stream of changes that never goes quiet (a long build, a checkout of
/// thousands of files) is still reported this often.
const MAX_DELAY: Duration = Duration::from_secs(2);

/// Changes the system reports late, after an action of Ramal ended, are
/// still its own.
const MUTE_GRACE: Duration = Duration::from_millis(500);

/// Silences a watcher while Ramal itself writes to the repo (#13). The
/// action's own refresh covers what it changed.
#[derive(Clone, Debug, Default)]
pub struct Muter(Arc<Mutex<Mute>>);

#[derive(Debug, Default)]
struct Mute {
    on: bool,
    until: Option<Instant>,
}

impl Muter {
    pub fn mute(&self) {
        if let Ok(mut m) = self.0.lock() {
            m.on = true;
        }
    }

    pub fn unmute(&self) {
        if let Ok(mut m) = self.0.lock() {
            m.on = false;
            m.until = Some(Instant::now() + MUTE_GRACE);
        }
    }

    fn is_muted(&self, now: Instant) -> bool {
        self.0
            .lock()
            .map(|m| m.on || m.until.is_some_and(|u| now < u))
            .unwrap_or(false)
    }
}

/// Watches a repo while it lives. Dropping it stops the watching.
pub struct RepoWatcher {
    _watcher: RecommendedWatcher,
    muter: Muter,
}

impl RepoWatcher {
    /// The handle that silences this watcher.
    pub fn muter(&self) -> Muter {
        self.muter.clone()
    }

    /// Starts watching `repo`. `on_change` is called from a background
    /// thread, at most once per burst of changes of each kind.
    pub fn start(
        repo: &Repo,
        on_change: impl FnMut(Change) + Send + 'static,
    ) -> Result<Self, WatchError> {
        let (git_dir, common_dir) = repo.git_dirs()?;
        let canonical = |p: &Path| dunce::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let paths = GitPaths {
            root: canonical(repo.root()),
            git_dir: canonical(&git_dir),
            common_dir: canonical(&common_dir),
        };
        let (tx, rx) = mpsc::channel();
        let mut watcher = notify::recommended_watcher(move |e: notify::Result<Event>| {
            let _ = tx.send(e);
        })?;
        watcher.watch(&paths.root, RecursiveMode::Recursive)?;
        for dir in [&paths.git_dir, &paths.common_dir] {
            if !dir.starts_with(&paths.root) {
                watcher.watch(dir, RecursiveMode::Recursive)?;
            }
        }
        let repo = repo.clone();
        let muter = Muter::default();
        let quiet = muter.clone();
        std::thread::Builder::new()
            .name("ramal-watch".into())
            .spawn(move || debounce(&repo, &paths, &quiet, &rx, on_change))
            .map_err(|e| WatchError::Notify(notify::Error::io(e)))?;
        Ok(Self {
            _watcher: watcher,
            muter,
        })
    }
}

#[derive(Debug)]
pub enum WatchError {
    Git(GitError),
    Notify(notify::Error),
}

impl std::fmt::Display for WatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Git(e) => e.fmt(f),
            Self::Notify(e) => write!(f, "cannot watch the repo: {e}"),
        }
    }
}

impl std::error::Error for WatchError {}

impl From<GitError> for WatchError {
    fn from(e: GitError) -> Self {
        Self::Git(e)
    }
}

impl From<notify::Error> for WatchError {
    fn from(e: notify::Error) -> Self {
        Self::Notify(e)
    }
}

/// A burst of changes of one kind, waiting for quiet.
#[derive(Default)]
struct Pending {
    first: Option<Instant>,
    last: Option<Instant>,
}

impl Pending {
    fn touch(&mut self, now: Instant) {
        self.first.get_or_insert(now);
        self.last = Some(now);
    }

    fn due(&self, quiet: Duration) -> Option<Instant> {
        Some((self.last? + quiet).min(self.first? + MAX_DELAY))
    }
}

/// Runs until the watcher is dropped (its sender goes away).
fn debounce(
    repo: &Repo,
    paths: &GitPaths,
    muter: &Muter,
    rx: &mpsc::Receiver<notify::Result<Event>>,
    mut on_change: impl FnMut(Change),
) {
    let mut refs = Pending::default();
    let mut tree = Pending::default();
    let mut config = Pending::default();
    // Files changed in this burst, relative to the root; `None` once the
    // index changed, which always counts.
    let mut files: Option<BTreeSet<String>> = Some(BTreeSet::new());
    loop {
        let next = [
            refs.due(REFS_DEBOUNCE),
            tree.due(WORKTREE_DEBOUNCE),
            config.due(WORKTREE_DEBOUNCE),
        ]
        .into_iter()
        .flatten()
        .min();
        let event = match next {
            Some(at) => match rx.recv_timeout(at.saturating_duration_since(Instant::now())) {
                Ok(e) => Some(e),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            },
            None => match rx.recv() {
                Ok(e) => Some(e),
                Err(_) => return,
            },
        };
        let now = Instant::now();
        if muter.is_muted(now) {
            // Ramal's own action: nothing of this burst counts.
            refs = Pending::default();
            tree = Pending::default();
            config = Pending::default();
            files = Some(BTreeSet::new());
            continue;
        }
        if let Some(Ok(event)) = event {
            if matches!(event.kind, EventKind::Access(_)) {
                continue;
            }
            for path in &event.paths {
                match classify(paths, path) {
                    Some(Change::Refs) => refs.touch(now),
                    Some(Change::RepoConfig) => config.touch(now),
                    Some(Change::WorkTree) => {
                        tree.touch(now);
                        match path.strip_prefix(&paths.root) {
                            Ok(rel) if !path.starts_with(&paths.git_dir) => {
                                if let Some(f) = &mut files {
                                    f.insert(rel.to_string_lossy().replace('\\', "/"));
                                }
                            }
                            _ => files = None,
                        }
                    }
                    None => {}
                }
            }
            continue;
        }
        if refs.due(REFS_DEBOUNCE).is_some_and(|d| d <= now) {
            refs = Pending::default();
            on_change(Change::Refs);
        }
        if tree.due(WORKTREE_DEBOUNCE).is_some_and(|d| d <= now) {
            tree = Pending::default();
            let counts = match files.replace(BTreeSet::new()) {
                None => true,
                Some(f) => {
                    let f: Vec<String> = f.into_iter().collect();
                    // If git cannot tell, recount anyway.
                    repo.ignored(&f).map_or(true, |i| i.len() < f.len())
                }
            };
            if counts {
                on_change(Change::WorkTree);
            }
        }
        if config.due(WORKTREE_DEBOUNCE).is_some_and(|d| d <= now) {
            config = Pending::default();
            on_change(Change::RepoConfig);
        }
    }
}
