//! Streams `git log` into the column model on a system thread (ADR 0004).
//!
//! One `git log` process per load, read as far as the UI asks for: the
//! first page, then more on demand (PRD story 16). While the loader waits,
//! git blocks on the full pipe. Each time it stops or fills a block it
//! publishes a snapshot.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Read;
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

use ramal_git::{GitError, LogReader, LogScope, ObjectId, RefKind, Refs, Repo, Stash, log_command};
use ramal_graph::{DEFAULT_CUT_AFTER, GraphLayout, LayoutConfig, Row as GraphRow};

use crate::history::{Block, History, NOT_LOADED, RefIndex};

/// The branches a history starts from (PRD stories 22 and 23).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum BranchFilter {
    #[default]
    All,
    /// The branch HEAD is on when the load starts.
    Current,
    /// The full name of a local or remote branch (`refs/heads/main`).
    One(String),
}

#[derive(Clone, Debug)]
pub struct HistoryConfig {
    /// Rows of the first page (PRD story 16: 300).
    pub initial: usize,
    /// Rows added by each [`crate::RepoSession::load_more`] (100).
    pub more: usize,
    /// A branch that does not exist, or is hidden, means all of them.
    pub branch: BranchFilter,
    /// Remote branches and their labels.
    pub remotes: bool,
    /// Look-ahead window of the graph layout.
    pub cut_after: u32,
    /// Rows per block when loading without pauses.
    pub block_rows: usize,
}

impl Default for HistoryConfig {
    fn default() -> Self {
        Self {
            initial: 300,
            more: 100,
            branch: BranchFilter::All,
            remotes: true,
            cut_after: DEFAULT_CUT_AFTER,
            block_rows: 8192,
        }
    }
}

/// What a load reports. Events of a discarded load are never delivered.
#[derive(Debug)]
pub enum LoadEvent {
    Snapshot(History),
    Failed(GitError),
}

#[derive(Default)]
struct Control {
    target: Mutex<usize>,
    wake: Condvar,
    cancelled: AtomicBool,
    child: Mutex<Option<Child>>,
}

/// A running load. Dropping it cancels the load and kills its process.
pub(crate) struct LoadHandle {
    control: Arc<Control>,
    more: usize,
    _thread: JoinHandle<()>,
}

impl LoadHandle {
    pub(crate) fn start(
        repo: Repo,
        config: HistoryConfig,
        generation: u64,
        sink: impl FnMut(LoadEvent) + Send + 'static,
    ) -> Self {
        let more = config.more;
        let control = Arc::new(Control {
            target: Mutex::new(config.initial),
            ..Control::default()
        });
        let c = control.clone();
        let thread = std::thread::Builder::new()
            .name(format!("ramal-history-{generation}"))
            .spawn(move || {
                let mut sink = sink;
                if let Err(e) = Loader::new(&repo, config, generation, &c).run(&mut sink)
                    && !c.cancelled.load(Ordering::Acquire)
                {
                    sink(LoadEvent::Failed(e));
                }
            })
            .expect("spawn history thread");
        Self {
            control,
            more,
            _thread: thread,
        }
    }

    pub(crate) fn load_more(&self) {
        self.raise(|t| t.saturating_add(self.more));
    }

    pub(crate) fn load_all(&self) {
        self.raise(|_| usize::MAX);
    }

    fn raise(&self, f: impl FnOnce(usize) -> usize) {
        let mut t = self.control.target.lock().unwrap();
        *t = f(*t);
        self.control.wake.notify_all();
    }

    pub(crate) fn cancel(&self) {
        self.control.cancelled.store(true, Ordering::Release);
        self.control.wake.notify_all();
        if let Some(child) = self.control.child.lock().unwrap().as_mut() {
            let _ = child.kill();
        }
    }
}

impl Drop for LoadHandle {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// A commit read from git, waiting for its graph row.
struct Pending {
    hash: ObjectId,
    parents: Vec<ObjectId>,
    author: u32,
    author_time: i64,
    commit_time: i64,
    subject: String,
    /// The `n` of `stash@{n}` for a stash.
    stash: Option<u32>,
}

/// Block being filled. Its parent slots are atomics already, so the slots
/// keep their place when the block is sealed.
#[derive(Default)]
struct Builder {
    block: Block,
    parents: Vec<AtomicU32>,
}

struct Loader<'a> {
    repo: &'a Repo,
    config: HistoryConfig,
    generation: u64,
    control: &'a Control,
    sealed: Vec<Arc<Block>>,
    current: Builder,
    rows: usize,
    published: Option<usize>,
    /// Parent slots waiting for a commit: (block, slot).
    waiting: HashMap<ObjectId, Vec<(u32, u32)>>,
    authors: HashMap<Box<[u8]>, u32>,
    next_author: u32,
    window: VecDeque<Pending>,
    layout: GraphLayout<ObjectId>,
    refs: Arc<RefIndex>,
    branch: Option<Arc<str>>,
    /// Stashes still to place, newest first, with their `n`.
    stashes: VecDeque<(u32, Stash)>,
    /// Hashes of every stash shown.
    stash_ids: HashSet<ObjectId>,
    /// Rows of the stashes placed, with their `n`.
    stash_rows: Vec<(u32, u32)>,
}

impl<'a> Loader<'a> {
    fn new(repo: &'a Repo, config: HistoryConfig, generation: u64, control: &'a Control) -> Self {
        Self {
            repo,
            layout: GraphLayout::new(LayoutConfig {
                cut_after: config.cut_after,
            }),
            config,
            generation,
            control,
            sealed: Vec::new(),
            current: Builder::default(),
            rows: 0,
            published: None,
            waiting: HashMap::new(),
            authors: HashMap::new(),
            next_author: 0,
            window: VecDeque::new(),
            refs: Arc::default(),
            branch: None,
            stashes: VecDeque::new(),
            stash_ids: HashSet::new(),
            stash_rows: Vec::new(),
        }
    }

    fn cancelled(&self) -> bool {
        self.control.cancelled.load(Ordering::Acquire)
    }

    fn run(mut self, sink: &mut dyn FnMut(LoadEvent)) -> Result<(), GitError> {
        let git = self.repo.git();
        // To know whether the branch exists the refs come first; for all
        // of them show-ref runs while git log starts producing.
        let known = match self.config.branch {
            BranchFilter::All => None,
            _ => Some(self.read_refs()?),
        };
        let branch = known.as_ref().and_then(|r| self.pick_branch(r));
        self.branch = branch.as_deref().map(Arc::from);
        let also = self.read_stashes(branch.as_deref());
        let scope = LogScope {
            remotes: self.config.remotes,
            branch,
            also,
        };
        let mut cmd = log_command(git, self.repo.root(), scope);
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
        let command = format!("git log --date-order ({})", self.repo.root().display());
        let mut child = cmd.spawn().map_err(|source| GitError::Spawn {
            command: command.clone(),
            source,
        })?;
        let stdout = child.stdout.take().unwrap();
        let mut stderr = child.stderr.take().unwrap();
        let stderr = std::thread::spawn(move || {
            let mut s = String::new();
            let _ = stderr.read_to_string(&mut s);
            s
        });
        *self.control.child.lock().unwrap() = Some(child);
        if self.cancelled() {
            self.kill();
        }

        let refs = match known {
            Some(refs) => refs,
            None => self.read_refs().inspect_err(|_| self.kill())?,
        };
        self.refs = Arc::new(RefIndex::new(refs));

        let mut reader = LogReader::new(stdout);
        let mut eof = false;
        loop {
            if self.cancelled() {
                self.kill();
                return Ok(());
            }
            let target = *self.control.target.lock().unwrap();
            while self.rows < target {
                match self.layout.pop_ready() {
                    Some(row) => self.append(row),
                    None => break,
                }
                if self.current.block.len() >= self.config.block_rows {
                    self.seal();
                    self.publish(false, sink);
                }
            }
            let drained = eof && self.window.is_empty();
            if drained {
                self.finish_process(&command, stderr)?;
                self.publish(true, sink);
                return Ok(());
            }
            if self.rows >= target {
                self.publish(false, sink);
                self.wait_for_more(target);
                continue;
            }
            match reader.next_record() {
                Ok(Some(r)) => {
                    self.place_stashes(Some((&r.hash, r.commit_time)));
                    // A commit that is also a stash (a branch made at it) is
                    // shown once, as the stash.
                    if self.stash_ids.contains(&r.hash) {
                        continue;
                    }
                    let author = intern(
                        &mut self.authors,
                        &mut self.next_author,
                        &mut self.current.block,
                        r.author_name,
                        r.author_email,
                    );
                    let parents: Vec<ObjectId> = r.parents().collect();
                    self.layout.push(r.hash, parents.iter().copied());
                    self.window.push_back(Pending {
                        hash: r.hash,
                        parents,
                        author,
                        author_time: r.author_time,
                        commit_time: r.commit_time,
                        subject: String::from_utf8_lossy(r.subject).into_owned(),
                        stash: None,
                    });
                }
                Ok(None) => {
                    // Those whose base never came: drawn as not loaded.
                    self.place_stashes(None);
                    eof = true;
                    self.layout.finish();
                }
                Err(_) if self.cancelled() => return Ok(()),
                Err(e) => {
                    self.kill();
                    return Err(e);
                }
            }
        }
    }

    fn read_refs(&self) -> Result<Refs, GitError> {
        let mut refs = self.repo.refs()?;
        if !self.config.remotes {
            refs.refs.retain(|r| r.kind != RefKind::Remote);
        }
        Ok(refs)
    }

    /// Reads the stashes to show (PRD 01, story 38) and returns the commits
    /// whose history must be loaded for them: with all branches, their
    /// bases; with one branch, nothing, and only the stashes whose base is in
    /// its history are kept. A failure leaves the graph without stashes.
    fn read_stashes(&mut self, branch: Option<&str>) -> Vec<ObjectId> {
        let all = self.repo.stashes().unwrap_or_default();
        let shown: Vec<bool> = match branch {
            None => vec![true; all.len()],
            Some(branch) => {
                let repo = self.repo;
                std::thread::scope(|s| {
                    let checks: Vec<_> = all
                        .iter()
                        .map(|st| s.spawn(move || repo.is_ancestor(&st.base, branch)))
                        .collect();
                    checks
                        .into_iter()
                        .map(|c| c.join().ok().and_then(Result::ok).unwrap_or(false))
                        .collect()
                })
            }
        };
        let mut stashes: Vec<(u32, Stash)> = all
            .into_iter()
            .enumerate()
            .filter(|(i, _)| shown[*i])
            .map(|(i, s)| (i as u32, s))
            .collect();
        // Placed by date; equal dates keep the order of the list.
        stashes.sort_by_key(|(_, s)| std::cmp::Reverse(s.commit_time));
        self.stash_ids = stashes.iter().map(|(_, s)| s.hash).collect();
        let mut also: Vec<ObjectId> = Vec::new();
        if branch.is_none() {
            for (_, s) in &stashes {
                if !also.contains(&s.base) {
                    also.push(s.base);
                }
            }
        }
        self.stashes = stashes.into();
        also
    }

    /// Places the stashes that go before the commit `next` (its hash and
    /// date): the newer ones, and any whose base it is, so a stash is always
    /// above its base. `None` at the end of the history places the rest.
    fn place_stashes(&mut self, next: Option<(&ObjectId, i64)>) {
        let forced = match next {
            None => self.stashes.len(),
            Some((hash, _)) => self
                .stashes
                .iter()
                .rposition(|(_, s)| s.base == *hash || s.hash == *hash)
                .map_or(0, |i| i + 1),
        };
        let mut placed = 0;
        while let Some((_, s)) = self.stashes.front() {
            let newer = next.is_some_and(|(_, time)| s.commit_time > time);
            if placed >= forced && !newer {
                break;
            }
            let (n, s) = self.stashes.pop_front().expect("checked above");
            placed += 1;
            let author = intern(
                &mut self.authors,
                &mut self.next_author,
                &mut self.current.block,
                s.author_name.as_bytes(),
                s.author_email.as_bytes(),
            );
            self.layout.push_stash(s.hash, s.base);
            self.window.push_back(Pending {
                hash: s.hash,
                parents: vec![s.base],
                author,
                author_time: s.author_time,
                commit_time: s.commit_time,
                subject: s.message,
                stash: Some(n),
            });
        }
    }

    /// The branch to show, if it exists; `None` for all of them.
    fn pick_branch(&self, refs: &Refs) -> Option<String> {
        let name = match &self.config.branch {
            BranchFilter::All => return None,
            BranchFilter::Current => format!("refs/heads/{}", refs.head_branch.as_ref()?),
            BranchFilter::One(name) => name.clone(),
        };
        refs.refs
            .iter()
            .any(|r| r.branch_name().as_deref() == Some(&name))
            .then_some(name)
    }

    fn kill(&self) {
        if let Some(child) = self.control.child.lock().unwrap().as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    fn finish_process(&self, command: &str, stderr: JoinHandle<String>) -> Result<(), GitError> {
        let child = self.control.child.lock().unwrap().take();
        let status = match child {
            Some(mut c) => c.wait().map_err(|source| GitError::Spawn {
                command: command.into(),
                source,
            })?,
            None => return Ok(()),
        };
        let stderr = stderr.join().unwrap_or_default();
        if status.success() {
            Ok(())
        } else {
            Err(GitError::Failed {
                command: command.into(),
                code: status.code(),
                stderr,
            })
        }
    }

    fn wait_for_more(&self, served: usize) {
        let mut t = self.control.target.lock().unwrap();
        while *t <= served && !self.cancelled() {
            t = self.control.wake.wait(t).unwrap();
        }
    }

    /// Adds the next laid out row to the model.
    fn append(&mut self, graph: GraphRow) {
        let c = self
            .window
            .pop_front()
            .expect("a laid out row has its commit");
        let row = self.rows as u32;
        self.rows += 1;
        let block_index = self.sealed.len() as u32;
        if let Some(n) = c.stash {
            self.stash_rows.push((row, n));
        }

        if let Some(slots) = self.waiting.remove(&c.hash) {
            for (b, s) in slots {
                let slot = match self.sealed.get(b as usize) {
                    Some(block) => &block.parents[s as usize],
                    None => &self.current.parents[s as usize],
                };
                slot.store(row, Ordering::Release);
            }
        }

        let b = &mut self.current.block;
        if b.hashes.is_empty() {
            b.start = row;
            b.parent_start.push(0);
            b.subject_start.push(0);
            b.edge_start.push(0);
        }
        b.hashes.push(c.hash);
        for p in c.parents {
            let slot = self.current.parents.len() as u32;
            self.current.parents.push(AtomicU32::new(NOT_LOADED));
            self.waiting.entry(p).or_default().push((block_index, slot));
        }
        b.parent_start.push(self.current.parents.len() as u32);
        b.author.push(c.author);
        b.author_time.push(c.author_time);
        b.commit_time.push(c.commit_time);
        b.subjects.push_str(&c.subject);
        b.subject_start.push(b.subjects.len() as u32);
        b.lane.push(graph.lane);
        b.colour.push(graph.colour);
        b.edges.extend_from_slice(&graph.edges);
        b.edge_start.push(b.edges.len() as u32);
    }

    /// Closes the current block so it can be shared.
    fn seal(&mut self) {
        if self.current.block.hashes.is_empty() && self.current.block.author_end.is_empty() {
            return;
        }
        let next_base = self.next_author;
        let Builder { mut block, parents } = std::mem::take(&mut self.current);
        if block.hashes.is_empty() {
            // Only authors (of rows still in the window): keep them in a
            // block of no rows, placed at the current end.
            block.start = self.rows as u32;
            block.parent_start.push(0);
            block.subject_start.push(0);
            block.edge_start.push(0);
        }
        let mut by_hash: Vec<u32> = (0..block.hashes.len() as u32).collect();
        by_hash.sort_unstable_by_key(|&i| block.hashes[i as usize]);
        block.by_hash = by_hash;
        block.parents = parents.into_boxed_slice();
        shrink(&mut block);
        self.sealed.push(Arc::new(block));
        self.current.block.author_base = next_base;
    }

    fn publish(&mut self, complete: bool, sink: &mut dyn FnMut(LoadEvent)) {
        self.seal();
        if self.published == Some(self.rows) && !complete {
            return;
        }
        self.published = Some(self.rows);
        sink(LoadEvent::Snapshot(History {
            generation: self.generation,
            blocks: self.sealed.iter().cloned().collect(),
            refs: self.refs.clone(),
            branch: self.branch.clone(),
            stashes: self.stash_rows.as_slice().into(),
            len: self.rows,
            complete,
        }));
    }
}

fn intern(
    authors: &mut HashMap<Box<[u8]>, u32>,
    next: &mut u32,
    block: &mut Block,
    name: &[u8],
    email: &[u8],
) -> u32 {
    let mut key = Vec::with_capacity(name.len() + email.len() + 1);
    key.extend_from_slice(name);
    key.push(0);
    key.extend_from_slice(email);
    if let Some(&id) = authors.get(&key[..]) {
        return id;
    }
    let id = *next;
    *next += 1;
    block.author_text.push_str(&String::from_utf8_lossy(name));
    block.author_end.push(block.author_text.len() as u32);
    block.author_text.push_str(&String::from_utf8_lossy(email));
    block.author_end.push(block.author_text.len() as u32);
    authors.insert(key.into_boxed_slice(), id);
    id
}

fn shrink(b: &mut Block) {
    b.hashes.shrink_to_fit();
    b.parent_start.shrink_to_fit();
    b.author.shrink_to_fit();
    b.author_time.shrink_to_fit();
    b.commit_time.shrink_to_fit();
    b.subject_start.shrink_to_fit();
    b.subjects.shrink_to_fit();
    b.lane.shrink_to_fit();
    b.colour.shrink_to_fit();
    b.edge_start.shrink_to_fit();
    b.edges.shrink_to_fit();
    b.author_end.shrink_to_fit();
    b.author_text.shrink_to_fit();
}
