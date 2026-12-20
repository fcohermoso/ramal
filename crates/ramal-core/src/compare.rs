//! The comparison of two points of the history (PRD 02, stories 35-38) and
//! what the menu of a file needs (stories 39-42). Which end is which is
//! decided here, without git: the older row is the start, and the
//! uncommitted changes are always the newest end.

use std::path::{Path, PathBuf};

use ramal_git::{ChangedFile, ObjectId};

/// One end of a comparison, as the graph shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The uncommitted changes row: the working tree.
    Uncommitted,
    /// A commit or a stash, by its row (lower is older) and hash.
    Commit { row: usize, id: ObjectId },
}

/// What git compares: from commit `from` to commit `to`, or to the working
/// tree when `to` is `None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ends {
    pub from: ObjectId,
    pub to: Option<ObjectId>,
}

/// The ends of comparing `a` with `b`: from the older to the newer, or the
/// other way round if `reversed` (⇄). `None` if there is nothing to
/// compare, or if the working tree would be the start: it only compares
/// as the newer end.
pub fn ends(a: Side, b: Side, reversed: bool) -> Option<Ends> {
    match (a, b) {
        (Side::Commit { row: ra, id: ia }, Side::Commit { row: rb, id: ib }) if ia != ib => {
            let (older, newer) = if ra > rb { (ia, ib) } else { (ib, ia) };
            let (from, to) = if reversed {
                (newer, older)
            } else {
                (older, newer)
            };
            Some(Ends { from, to: Some(to) })
        }
        (Side::Commit { id, .. }, Side::Uncommitted)
        | (Side::Uncommitted, Side::Commit { id, .. })
            if !reversed =>
        {
            Some(Ends { from: id, to: None })
        }
        _ => None,
    }
}

/// The files that change between the ends of a comparison.
#[derive(Debug, Default)]
pub struct Comparison {
    pub files: Vec<ChangedFile>,
    /// Untracked files of the working tree, all added, when it is the end
    /// (story 37).
    pub untracked: Vec<ChangedFile>,
}

/// Files of a revision larger than this are not shown (story 42).
pub const FILE_LIMIT: u64 = 5 * 1024 * 1024;

/// A file as it is in a revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileAt {
    Text(String),
    /// Its size in bytes.
    Binary(u64),
    /// Over the limit, by its size in bytes: not read.
    TooLarge(u64),
}

/// The path on disk of `path`, relative to the repo and with `/`, as the
/// system writes it ("Copy Absolute Path", story 39).
pub fn absolute_path(root: &Path, path: &str) -> PathBuf {
    let mut p = root.to_path_buf();
    p.extend(path.split('/').filter(|s| !s.is_empty()));
    p
}
