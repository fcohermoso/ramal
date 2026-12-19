//! Ancestry over the loaded rows (PRD 02, stories 28 and 34): what HEAD
//! reaches, to dim the rest, and the children of a commit, to go up the
//! graph from the detail.
//!
//! Rows go newest first and a parent is always below its children (every
//! order Ramal loads keeps that), so one sweep down from HEAD finds its
//! ancestors and the children of a row are above it. Only loaded parents
//! count; in first parent mode, only first parents.

use crate::{History, ParentRef};

/// Which of the `len` rows `start` reaches through `parents`, itself
/// included. Nothing without a start.
pub fn ancestors<P>(len: usize, start: Option<usize>, parents: impl Fn(usize) -> P) -> Vec<bool>
where
    P: IntoIterator<Item = usize>,
{
    let mut reached = vec![false; len];
    let Some(start) = start.filter(|&s| s < len) else {
        return reached;
    };
    reached[start] = true;
    for r in start..len {
        if !reached[r] {
            continue;
        }
        for p in parents(r) {
            if let Some(slot) = reached.get_mut(p) {
                *slot = true;
            }
        }
    }
    reached
}

/// The rows that have `row` as a parent, nearest first.
pub fn children<P>(row: usize, parents: impl Fn(usize) -> P) -> Vec<usize>
where
    P: IntoIterator<Item = usize>,
{
    (0..row)
        .rev()
        .filter(|&r| parents(r).into_iter().any(|p| p == row))
        .collect()
}

/// The child to go up to (Ctrl+↑): the nearest one that has `row` as its
/// first parent, or else the nearest one.
pub fn main_child<P>(row: usize, parents: impl Fn(usize) -> P) -> Option<usize>
where
    P: IntoIterator<Item = usize>,
{
    let all = children(row, &parents);
    let first = |&c: &usize| parents(c).into_iter().next() == Some(row);
    all.iter().copied().find(first).or(all.first().copied())
}

/// Another child (Ctrl+Shift+↑): the nearest one that is not
/// [`main_child`].
pub fn other_child<P>(row: usize, parents: impl Fn(usize) -> P) -> Option<usize>
where
    P: IntoIterator<Item = usize>,
{
    let main = main_child(row, &parents)?;
    children(row, &parents).into_iter().find(|&c| c != main)
}

/// The same, on a loaded history.
pub trait Lineage {
    /// The loaded parents of `row`, as rows.
    fn loaded_parents(&self, row: usize) -> Vec<usize>;
    /// Which loaded rows HEAD reaches; nothing when HEAD is not loaded.
    fn head_ancestry(&self) -> Vec<bool>;
    fn children(&self, row: usize) -> Vec<usize>;
    fn main_child(&self, row: usize) -> Option<usize>;
    fn other_child(&self, row: usize) -> Option<usize>;
}

impl Lineage for History {
    fn loaded_parents(&self, row: usize) -> Vec<usize> {
        self.parents(row)
            .filter_map(|p| match p {
                ParentRef::Loaded(p) => Some(p as usize),
                ParentRef::NotLoaded => None,
            })
            .collect()
    }

    fn head_ancestry(&self) -> Vec<bool> {
        ancestors(self.len(), self.head_row(), |r| self.loaded_parents(r))
    }

    fn children(&self, row: usize) -> Vec<usize> {
        children(row, |r| self.loaded_parents(r))
    }

    fn main_child(&self, row: usize) -> Option<usize> {
        main_child(row, |r| self.loaded_parents(r))
    }

    fn other_child(&self, row: usize) -> Option<usize> {
        other_child(row, |r| self.loaded_parents(r))
    }
}
