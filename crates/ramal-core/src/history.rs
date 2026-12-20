//! The history of a repository, stored by columns (ADR 0004).
//!
//! The history only grows. It is split in blocks; each block is immutable
//! once published, except for the parent slots, which go from "not loaded"
//! to a row exactly once, when that parent arrives. A [`History`] is a cheap
//! snapshot (a list of `Arc`s) that the UI can read without locks.

use std::collections::HashMap;
use std::mem::size_of;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use ramal_git::{GitRef, ObjectId, Refs};
use ramal_graph::{Colour, Edge, Lane, Row as GraphRow};

use crate::filter::BranchFilter;

/// Marks a parent slot whose parent has not been loaded yet.
pub(crate) const NOT_LOADED: u32 = u32::MAX;

/// Memory budget of the model: 64 MB for 175k commits, proportionally
/// (ADR 0004).
pub fn memory_budget(commits: usize) -> usize {
    const BYTES: u128 = 64 * 1024 * 1024;
    (BYTES * commits as u128 / 175_000) as usize
}

/// A parent of a commit, as seen from a snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParentRef {
    Loaded(u32),
    /// The parent is not among the loaded rows (yet): the line fades out.
    NotLoaded,
}

/// Refs by the commit they point at.
#[derive(Debug, Default)]
pub(crate) struct RefIndex {
    pub(crate) refs: Refs,
    by_target: HashMap<ObjectId, (u32, u32)>,
}

impl RefIndex {
    pub(crate) fn new(mut refs: Refs) -> Self {
        // Group by target so each commit's refs are one slice.
        refs.refs.sort_by(|a, b| {
            a.target
                .cmp(&b.target)
                .then((a.kind as u8).cmp(&(b.kind as u8)))
        });
        let mut by_target = HashMap::new();
        let mut i = 0;
        while i < refs.refs.len() {
            let t = refs.refs[i].target;
            let start = i;
            while i < refs.refs.len() && refs.refs[i].target == t {
                i += 1;
            }
            by_target.insert(t, (start as u32, i as u32));
        }
        Self { refs, by_target }
    }

    fn at(&self, id: &ObjectId) -> &[GitRef] {
        match self.by_target.get(id) {
            Some(&(a, b)) => &self.refs.refs[a as usize..b as usize],
            None => &[],
        }
    }

    fn heap_bytes(&self) -> usize {
        let refs: usize = self
            .refs
            .refs
            .iter()
            .map(|r| size_of::<GitRef>() + r.name.capacity())
            .sum();
        refs + self.by_target.capacity() * (size_of::<(ObjectId, (u32, u32))>() + 1)
    }
}

/// Rows `start..start + len` of the history.
#[derive(Debug, Default)]
pub(crate) struct Block {
    pub(crate) start: u32,
    pub(crate) hashes: Vec<ObjectId>,
    /// Offsets in `hashes` sorted by hash, to find a commit by its hash.
    pub(crate) by_hash: Vec<u32>,
    /// `parents[parent_start[i]..parent_start[i + 1]]`.
    pub(crate) parent_start: Vec<u32>,
    pub(crate) parents: Box<[AtomicU32]>,
    pub(crate) author: Vec<u32>,
    pub(crate) author_time: Vec<i64>,
    pub(crate) commit_time: Vec<i64>,
    pub(crate) subject_start: Vec<u32>,
    pub(crate) subjects: String,
    pub(crate) lane: Vec<Lane>,
    pub(crate) colour: Vec<Colour>,
    pub(crate) edge_start: Vec<u32>,
    pub(crate) edges: Vec<Edge>,
    /// Authors first seen in this block, ids `author_base..`. Each one is
    /// `name` then `email` in `author_text`, ending at `author_end`.
    pub(crate) author_base: u32,
    pub(crate) author_end: Vec<u32>,
    pub(crate) author_text: String,
    /// In first parent mode, the rows that have more parents than their
    /// slots, by offset in the block, with how many they really have.
    pub(crate) parent_count: Vec<(u32, u32)>,
}

impl Block {
    pub(crate) fn len(&self) -> usize {
        self.hashes.len()
    }

    pub(crate) fn author_count(&self) -> usize {
        self.author_end.len() / 2
    }

    fn heap_bytes(&self) -> usize {
        fn v<T>(v: &Vec<T>) -> usize {
            v.capacity() * size_of::<T>()
        }
        size_of::<Self>()
            + v(&self.hashes)
            + v(&self.by_hash)
            + v(&self.parent_start)
            + self.parents.len() * size_of::<AtomicU32>()
            + v(&self.author)
            + v(&self.author_time)
            + v(&self.commit_time)
            + v(&self.subject_start)
            + self.subjects.capacity()
            + v(&self.lane)
            + v(&self.colour)
            + v(&self.edge_start)
            + v(&self.edges)
            + v(&self.author_end)
            + self.author_text.capacity()
            + v(&self.parent_count)
    }
}

/// An immutable snapshot of the loaded history.
#[derive(Clone, Debug, Default)]
pub struct History {
    pub(crate) generation: u64,
    pub(crate) blocks: Arc<[Arc<Block>]>,
    pub(crate) refs: Arc<RefIndex>,
    /// The branch filter as it loaded, and the refs it came to (empty for
    /// all of them).
    pub(crate) filter: Arc<BranchFilter>,
    pub(crate) tips: Arc<[String]>,
    /// Rows of the stashes, in order, with the `n` of `stash@{n}`.
    pub(crate) stashes: Arc<[(u32, u32)]>,
    pub(crate) len: usize,
    pub(crate) complete: bool,
}

impl History {
    /// Number of the load that produced this snapshot. A newer load has a
    /// higher number.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Whether the whole history is loaded.
    pub fn is_complete(&self) -> bool {
        self.complete
    }

    fn locate(&self, row: usize) -> (&Block, usize) {
        assert!(row < self.len, "row {row} out of {} loaded", self.len);
        let b = self.blocks.partition_point(|b| b.start as usize <= row) - 1;
        let block = &self.blocks[b];
        (block, row - block.start as usize)
    }

    pub fn hash(&self, row: usize) -> ObjectId {
        let (b, i) = self.locate(row);
        b.hashes[i]
    }

    pub fn parents(&self, row: usize) -> impl Iterator<Item = ParentRef> + '_ {
        let (b, i) = self.locate(row);
        let slots = &b.parents[b.parent_start[i] as usize..b.parent_start[i + 1] as usize];
        slots.iter().map(|s| match s.load(Ordering::Acquire) {
            p if p != NOT_LOADED && (p as usize) < self.len => ParentRef::Loaded(p),
            _ => ParentRef::NotLoaded,
        })
    }

    /// How many parents the commit has. In first parent mode
    /// [`Self::parents`] only gives the first one, the one the graph
    /// follows (PRD 02, story 23); this still counts them all.
    pub fn parent_count(&self, row: usize) -> usize {
        let (b, i) = self.locate(row);
        match b
            .parent_count
            .binary_search_by_key(&(i as u32), |&(r, _)| r)
        {
            Ok(k) => b.parent_count[k].1 as usize,
            Err(_) => (b.parent_start[i + 1] - b.parent_start[i]) as usize,
        }
    }

    /// Author name and email.
    pub fn author(&self, row: usize) -> (&str, &str) {
        let (b, i) = self.locate(row);
        let id = b.author[i];
        // Author ranges of the blocks are contiguous and increasing.
        let k = self
            .blocks
            .partition_point(|b| b.author_base + b.author_count() as u32 <= id);
        let owner = &self.blocks[k];
        let k = (id - owner.author_base) as usize * 2;
        let start = if k == 0 {
            0
        } else {
            owner.author_end[k - 1] as usize
        };
        let name = &owner.author_text[start..owner.author_end[k] as usize];
        let email =
            &owner.author_text[owner.author_end[k] as usize..owner.author_end[k + 1] as usize];
        (name, email)
    }

    pub fn author_time(&self, row: usize) -> i64 {
        let (b, i) = self.locate(row);
        b.author_time[i]
    }

    pub fn commit_time(&self, row: usize) -> i64 {
        let (b, i) = self.locate(row);
        b.commit_time[i]
    }

    pub fn subject(&self, row: usize) -> &str {
        let (b, i) = self.locate(row);
        &b.subjects[b.subject_start[i] as usize..b.subject_start[i + 1] as usize]
    }

    /// The lane, colour and lines of the row in the graph.
    pub fn graph_row(&self, row: usize) -> GraphRow {
        let (b, i) = self.locate(row);
        GraphRow {
            lane: b.lane[i],
            colour: b.colour[i],
            edges: self.edges(row).to_vec(),
        }
    }

    /// Lanes needed to draw the row.
    pub fn graph_width(&self, row: usize) -> u16 {
        let (b, i) = self.locate(row);
        self.edges(row)
            .iter()
            .map(|e| e.from.max(e.to) + 1)
            .fold(b.lane[i] + 1, u16::max)
    }

    /// The lines of the row, without copying.
    pub fn edges(&self, row: usize) -> &[Edge] {
        let (b, i) = self.locate(row);
        &b.edges[b.edge_start[i] as usize..b.edge_start[i + 1] as usize]
    }

    /// Branches, remote branches and tags pointing at the commit of `row`.
    pub fn refs_at(&self, row: usize) -> &[GitRef] {
        self.refs.at(&self.hash(row))
    }

    pub fn refs(&self) -> &Refs {
        &self.refs.refs
    }

    /// The `n` of `stash@{n}` if the row is a stash (PRD 01, story 36). Its
    /// only parent is its commit base; its subject is the stash message.
    pub fn stash(&self, row: usize) -> Option<usize> {
        let k = self
            .stashes
            .binary_search_by_key(&(row as u32), |&(r, _)| r)
            .ok()?;
        Some(self.stashes[k].1 as usize)
    }

    /// The rows of the stashes, top first.
    pub fn stash_rows(&self) -> impl Iterator<Item = usize> + '_ {
        self.stashes.iter().map(|&(r, _)| r as usize)
    }

    /// The branch filter this history loaded with, without the branches
    /// that were gone; all of them when nothing it named was there.
    pub fn filter(&self) -> &BranchFilter {
        &self.filter
    }

    /// The refs the history starts from, by their full names (or `HEAD`);
    /// empty when it shows all of them.
    pub fn tips(&self) -> &[String] {
        &self.tips
    }

    /// The branch HEAD is on; `None` when HEAD is detached.
    pub fn current_branch(&self) -> Option<&str> {
        self.refs.refs.head_branch.as_deref()
    }

    /// Row of the commit HEAD points at, if it is loaded.
    pub fn head_row(&self) -> Option<usize> {
        self.find(self.refs.refs.head.as_ref()?)
    }

    /// Row of a commit, if it is loaded.
    pub fn find(&self, id: &ObjectId) -> Option<usize> {
        self.blocks.iter().find_map(|b| {
            let k = b
                .by_hash
                .binary_search_by(|&o| b.hashes[o as usize].cmp(id))
                .ok()?;
            Some(b.start as usize + b.by_hash[k] as usize)
        })
    }

    /// Heap memory of the model, counted from the capacity of its buffers.
    pub fn heap_bytes(&self) -> usize {
        self.blocks
            .iter()
            .map(|b| b.heap_bytes() + 2 * size_of::<usize>())
            .sum::<usize>()
            + self.refs.heap_bytes()
            + self.stashes.len() * size_of::<(u32, u32)>()
    }
}
