//! The branch filter (PRD 02, stories 16, 17, 20 and 25): the current
//! branch, branches by name and branch patterns, resolved on each load
//! against the refs of the repo into the full names `git log` starts from.

use ramal_git::{RefKind, Refs};
use serde::{Deserialize, Serialize};

/// One thing ticked in the branch filter.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterItem {
    /// The branch HEAD is on at each load; HEAD itself when detached.
    Current,
    /// A local or remote branch by its full name (`refs/heads/main`).
    Branch(String),
    /// A branch pattern (`release/*`), matched against the short names of
    /// the local and remote branches.
    Pattern(String),
}

/// The branches and patterns whose commits the graph shows; none ticked
/// means all of them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BranchFilter {
    items: Vec<FilterItem>,
}

/// What a filter comes to against the refs of one load.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resolved {
    /// The filter without the branches that no longer exist. All of them
    /// when nothing it names is there.
    pub filter: BranchFilter,
    /// Full names of the refs to load from (or `HEAD`), each once, in the
    /// order of the filter; empty for all of them.
    pub refs: Vec<String>,
}

impl BranchFilter {
    pub fn all() -> Self {
        Self::default()
    }

    /// Only the current branch, as `only_current_branch` opens a repo.
    pub fn current() -> Self {
        Self::new([FilterItem::Current])
    }

    /// Only one branch, by its full name.
    pub fn branch(full_name: impl Into<String>) -> Self {
        Self::new([FilterItem::Branch(full_name.into())])
    }

    /// The items in order, each once.
    pub fn new(items: impl IntoIterator<Item = FilterItem>) -> Self {
        let mut f = Self::all();
        for i in items {
            if !f.items.contains(&i) {
                f.items.push(i);
            }
        }
        f
    }

    pub fn items(&self) -> &[FilterItem] {
        &self.items
    }

    pub fn is_all(&self) -> bool {
        self.items.is_empty()
    }

    pub fn contains(&self, item: &FilterItem) -> bool {
        self.items.contains(item)
    }

    /// Ticks `item`, or unticks it if it was ticked. Unticking the last one
    /// leaves all of them.
    pub fn toggle(&self, item: FilterItem) -> Self {
        let mut f = self.clone();
        match f.items.iter().position(|i| *i == item) {
            Some(k) => {
                f.items.remove(k);
            }
            None => f.items.push(item),
        }
        f
    }

    /// The filter without `pattern`, after it was deleted.
    pub fn without_pattern(&self, pattern: &str) -> Self {
        Self::new(
            self.items
                .iter()
                .filter(|i| !matches!(i, FilterItem::Pattern(p) if p == pattern))
                .cloned(),
        )
    }

    /// Resolves the filter against `refs` (from which hidden kinds are
    /// already gone). A branch that is not there is dropped; patterns and
    /// the current branch stay. If nothing is left to load, it is all of
    /// them (story 25).
    pub fn resolve(&self, refs: &Refs) -> Resolved {
        let mut out: Vec<String> = Vec::new();
        let mut push = |name: String| {
            if !out.contains(&name) {
                out.push(name);
            }
        };
        let mut kept = Vec::new();
        for item in &self.items {
            match item {
                FilterItem::Current => {
                    let on = refs.head_branch.as_ref().map(|b| format!("refs/heads/{b}"));
                    match on.filter(|full| {
                        refs.refs
                            .iter()
                            .any(|r| r.branch_name().as_ref() == Some(full))
                    }) {
                        Some(full) => push(full),
                        None if refs.head.is_some() => push("HEAD".into()),
                        None => {}
                    }
                    kept.push(item.clone());
                }
                FilterItem::Branch(full) => {
                    if refs
                        .refs
                        .iter()
                        .any(|r| r.branch_name().as_ref() == Some(full))
                    {
                        push(full.clone());
                        kept.push(item.clone());
                    }
                }
                FilterItem::Pattern(p) => {
                    for r in &refs.refs {
                        if matches!(r.kind, RefKind::Branch | RefKind::Remote)
                            && pattern_matches(p, &r.name)
                            && let Some(full) = r.branch_name()
                        {
                            push(full);
                        }
                    }
                    kept.push(item.clone());
                }
            }
        }
        if out.is_empty() {
            return Resolved::default();
        }
        Resolved {
            filter: Self::new(kept),
            refs: out,
        }
    }
}

/// Whether `text` reads as a branch pattern rather than a name.
pub fn is_pattern(text: &str) -> bool {
    text.contains(['*', '?'])
}

/// The glob of branch patterns (PRD 02, story 17), over a short name such
/// as `release/1.2` or `origin/release/1.2`:
/// - `*`: any characters within one segment (not `/`);
/// - `**`: any characters, `/` included; `**/` also matches no segment;
/// - `?`: one character other than `/`.
///
/// Everything else matches itself.
pub fn pattern_matches(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let n: Vec<char> = name.chars().collect();
    glob(&p, &n)
}

fn glob(p: &[char], n: &[char]) -> bool {
    match p {
        [] => n.is_empty(),
        ['*', '*', rest @ ..] => {
            if let ['/', after @ ..] = rest
                && glob(after, n)
            {
                return true;
            }
            (0..=n.len()).any(|k| glob(rest, &n[k..]))
        }
        ['*', rest @ ..] => {
            let segment = n.iter().position(|c| *c == '/').unwrap_or(n.len());
            (0..=segment).any(|k| glob(rest, &n[k..]))
        }
        ['?', rest @ ..] => matches!(n, [c, more @ ..] if *c != '/' && glob(rest, more)),
        [c, rest @ ..] => matches!(n, [d, more @ ..] if d == c && glob(rest, more)),
    }
}
