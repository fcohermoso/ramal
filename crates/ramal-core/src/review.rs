//! The code review (PRD 03, ADR 0007): which files of a commit, a stash or a
//! comparison are left to review. Plain data without gpui, kept in
//! `state.json` inside the [`RepoState`](crate::state::RepoState) of each
//! repo.
//!
//! What is kept are the files reviewed, not the pending ones: the pending
//! ones are the files of the diff less the reviewed ones. A file is named
//! by its path on the new side of when the review started.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{SystemTime, UNIX_EPOCH};

use ramal_git::ObjectId;
use serde::{Deserialize, Serialize};

/// A review without activity for this long goes away when Ramal starts
/// (PRD 03, story 16).
pub const EXPIRY_SECS: u64 = 90 * 24 * 60 * 60;

/// What a review is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReviewId {
    /// A commit or a stash.
    Commit(#[serde(with = "hex")] ObjectId),
    /// A comparison, with its ends as they were when it started: A→B, B→A
    /// and ⇄ are the same review.
    Compare {
        #[serde(with = "hex")]
        from: ObjectId,
        #[serde(with = "hex")]
        to: ObjectId,
    },
}

impl ReviewId {
    /// Its key in [`RepoState::reviews`](crate::state::RepoState): the full
    /// hash, or `<lower>..<higher>` for a comparison, so that both ways
    /// give the same key.
    pub fn key(&self) -> String {
        match self {
            ReviewId::Commit(id) => id.to_string(),
            ReviewId::Compare { from, to } => {
                let (a, b) = if from <= to { (from, to) } else { (to, from) };
                format!("{a}..{b}")
            }
        }
    }

    /// Whether a comparison seen now from `from` goes the other way round
    /// from how this review started: its renamed files are then found by
    /// their other path.
    pub fn inverted(&self, from: ObjectId) -> bool {
        matches!(self, ReviewId::Compare { from: f, .. } if *f != from)
    }
}

/// The path of a changed file in a review: the path on the new side, or
/// the old one of a rename when the comparison is seen inverted.
pub fn review_path<'a>(path: &'a str, old_path: Option<&'a str>, inverted: bool) -> &'a str {
    match old_path {
        Some(old) if inverted => old,
        _ => path,
    }
}

/// A review under way.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Review {
    pub id: ReviewId,
    /// The files when it started, or when the list was last seen to
    /// change: "3 of 12" without reading git.
    pub total: usize,
    pub reviewed: BTreeSet<String>,
    /// The last file clicked, opened or marked.
    #[serde(default)]
    pub last_viewed: Option<String>,
    /// Seconds since the Unix epoch.
    pub last_active: u64,
    /// The subject of the commit, or both of a comparison, to list it
    /// without reading git.
    #[serde(default)]
    pub subjects: Vec<String>,
}

impl Review {
    /// A review of `files` with none of them reviewed yet.
    pub fn start(id: ReviewId, files: &[String], subjects: Vec<String>, now: u64) -> Self {
        Self {
            id,
            total: files.len(),
            reviewed: BTreeSet::new(),
            last_viewed: None,
            last_active: now,
            subjects,
        }
    }

    pub fn key(&self) -> String {
        self.id.key()
    }

    /// `path` is reviewed, and the last one seen.
    pub fn mark(&mut self, path: &str, now: u64) {
        self.reviewed.insert(path.to_string());
        self.viewed(path, now);
    }

    /// `path` is pending again, and the last one seen.
    pub fn unmark(&mut self, path: &str, now: u64) {
        self.reviewed.remove(path);
        self.viewed(path, now);
    }

    /// `path` was seen without marking it ("Diff with Working File").
    pub fn viewed(&mut self, path: &str, now: u64) {
        self.last_viewed = Some(path.to_string());
        self.touch(now);
    }

    /// Something showing the review opened: it counts as activity.
    pub fn touch(&mut self, now: u64) {
        self.last_active = now;
    }

    pub fn is_reviewed(&self, path: &str) -> bool {
        self.reviewed.contains(path)
    }

    /// The files of the diff not reviewed yet, in their order. A reviewed
    /// file no longer in the diff does not count.
    pub fn pending<'a>(&self, files: &'a [String]) -> Vec<&'a str> {
        files
            .iter()
            .map(String::as_str)
            .filter(|f| !self.is_reviewed(f))
            .collect()
    }

    /// The pending file after `current` in `files` (before it, if not
    /// `forward`), round the end (story 10). Without a current file, the
    /// first pending one (the last, going back); the current one only when
    /// it is the only one pending.
    pub fn next_pending<'a>(
        &self,
        files: &'a [String],
        current: Option<&str>,
        forward: bool,
    ) -> Option<&'a str> {
        let n = files.len();
        let at = current.and_then(|c| files.iter().position(|f| f == c));
        let order: Box<dyn Iterator<Item = usize>> = match (at, forward) {
            (Some(i), true) => Box::new((1..=n).map(move |k| (i + k) % n)),
            (Some(i), false) => Box::new((1..=n).map(move |k| (i + n - k) % n)),
            (None, true) => Box::new(0..n),
            (None, false) => Box::new((0..n).rev()),
        };
        order
            .map(|i| files[i].as_str())
            .find(|f| !self.is_reviewed(f))
    }

    /// No file of the diff is left to review.
    pub fn is_done(&self, files: &[String]) -> bool {
        files.iter().all(|f| self.is_reviewed(f))
    }

    /// "n of m" for the files of the diff.
    pub fn progress(&self, files: &[String]) -> (usize, usize) {
        let done = files.iter().filter(|f| self.is_reviewed(f)).count();
        (done, files.len())
    }

    /// The total follows the list of files when it changes. Whether it did.
    pub fn sync_total(&mut self, files: &[String]) -> bool {
        let changed = self.total != files.len();
        self.total = files.len();
        changed
    }

    /// Without activity for longer than [`EXPIRY_SECS`] at `now`.
    pub fn expired(&self, now: u64) -> bool {
        now.saturating_sub(self.last_active) > EXPIRY_SECS
    }

    /// "n of m" without the files of the diff, as the palette and the
    /// graph show it (stories 11 and 14): the files reviewed, never more
    /// than the total kept.
    pub fn saved_progress(&self) -> (usize, usize) {
        (self.reviewed.len().min(self.total), self.total)
    }

    /// The first file of `files` still pending, to resume the review there
    /// (story 11).
    pub fn first_pending<'a>(&self, files: &'a [String]) -> Option<&'a str> {
        self.pending(files).into_iter().next()
    }

    /// The commit or stash whose row in the graph shows the review (story
    /// 14); a comparison has none.
    pub fn own_commit(&self) -> Option<ObjectId> {
        match self.id {
            ReviewId::Commit(id) => Some(id),
            ReviewId::Compare { .. } => None,
        }
    }
}

/// The reviews of a repo as "Resume a Review…" and "End a Review…" list
/// them (stories 11 and 12): the most recent activity first.
pub fn by_activity(reviews: &BTreeMap<String, Review>) -> Vec<&Review> {
    let mut out: Vec<&Review> = reviews.values().collect();
    out.sort_by(|a, b| {
        b.last_active
            .cmp(&a.last_active)
            .then(a.key().cmp(&b.key()))
    });
    out
}

/// Marks `path` in the review of `key` and, when nothing is left pending
/// in `files`, ends it (story 4). Then it returns the review as it was
/// before this mark, which [`undo`] puts back.
pub fn mark_file(
    reviews: &mut BTreeMap<String, Review>,
    key: &str,
    path: &str,
    files: &[String],
    now: u64,
) -> Option<Review> {
    let review = reviews.get_mut(key)?;
    let before = review.clone();
    review.mark(path, now);
    if !review.is_done(files) {
        return None;
    }
    reviews.remove(key);
    Some(before)
}

/// Puts back a review that [`mark_file`] ended ("Undo").
pub fn undo(reviews: &mut BTreeMap<String, Review>, before: Review) {
    reviews.insert(before.key(), before);
}

/// Removes the reviews without activity for longer than [`EXPIRY_SECS`]
/// (story 16). How many went.
pub fn purge(reviews: &mut BTreeMap<String, Review>, now: u64) -> usize {
    let before = reviews.len();
    reviews.retain(|_, r| !r.expired(now));
    before - reviews.len()
}

/// Now, in seconds since the Unix epoch.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// An [`ObjectId`] as its full hash in `state.json`.
mod hex {
    use ramal_git::ObjectId;
    use serde::de::Error as _;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(id: &ObjectId, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&id.to_string())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<ObjectId, D::Error> {
        let text = String::deserialize(d)?;
        ObjectId::from_hex(text.as_bytes()).ok_or_else(|| D::Error::custom("not a hash"))
    }
}
