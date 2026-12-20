//! The finder (PRD 02, stories 2-5): which loaded rows match a query, and
//! how Enter and Shift+Enter go from one match to another. Without gpui:
//! the view gives it the date of a row as it shows it.
//!
//! A row matches by its subject (as stored, before shortcodes and
//! Markdown), its author's name and email (with `.mailmap`), the date
//! shown, the names of its branches, remote branches and tags, the name of
//! a stash, and a prefix of its hash of 4 or more characters.

use std::ops::Range;

use regex::{Regex, RegexBuilder};

use ramal_git::RefKind;

use crate::History;

/// What the user typed, and how to read it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    pub text: String,
    /// Aa: tell upper from lower case.
    pub match_case: bool,
    /// .*: a regular expression, not plain text.
    pub regex: bool,
}

/// The query is a regular expression that does not compile: the field
/// shows it and nothing is searched (story 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidPattern;

/// A query ready to match.
#[derive(Clone, Debug)]
pub struct Pattern {
    re: Regex,
    /// Lowercase hex of 4 to 40 characters, for a plain text query.
    hash: Option<String>,
}

/// Shortest prefix of a hash that is searched (story 2).
pub const HASH_PREFIX: usize = 4;

impl Pattern {
    /// `None` for an empty query, which matches nothing.
    pub fn new(q: &Query) -> Result<Option<Self>, InvalidPattern> {
        if q.text.is_empty() {
            return Ok(None);
        }
        let source = if q.regex {
            q.text.clone()
        } else {
            regex::escape(&q.text)
        };
        let re = RegexBuilder::new(&source)
            .case_insensitive(!q.match_case)
            .build()
            .map_err(|_| InvalidPattern)?;
        let trimmed = q.text.trim();
        let hash = (!q.regex
            && (HASH_PREFIX..=40).contains(&trimmed.len())
            && trimmed.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| trimmed.to_ascii_lowercase());
        Ok(Some(Self { re, hash }))
    }

    pub fn is_match(&self, text: &str) -> bool {
        self.re.is_match(text)
    }

    /// Where `text` matches, to mark it; empty matches are left out.
    pub fn ranges(&self, text: &str) -> Vec<Range<usize>> {
        self.re
            .find_iter(text)
            .filter(|m| !m.is_empty())
            .map(|m| m.range())
            .collect()
    }

    /// Whether the query is a prefix of `hash` (full, lowercase hex).
    pub fn hash_matches(&self, hash: &str) -> bool {
        self.hash.as_deref().is_some_and(|p| hash.starts_with(p))
    }

    /// How many characters of a shown hash it marks: its length when it is
    /// a prefix of `hash`.
    pub fn hash_marked(&self, hash: &str) -> usize {
        match &self.hash {
            Some(p) if hash.starts_with(p.as_str()) => p.len(),
            _ => 0,
        }
    }
}

/// Whether row `row` matches, with `date` the date it shows. The date is
/// only formatted if nothing else matched.
pub fn row_matches(h: &History, row: usize, p: &Pattern, date: impl FnOnce() -> String) -> bool {
    let (name, email) = h.author(row);
    p.is_match(h.subject(row))
        || p.is_match(name)
        || p.is_match(email)
        || p.hash_matches(&h.hash(row).to_string())
        || h.stash(row)
            .is_some_and(|n| p.is_match(&ramal_git::Stash::name(n)))
        || h.refs_at(row)
            .iter()
            .any(|r| r.kind != RefKind::RemoteHead && p.is_match(&r.name))
        || p.is_match(&date())
}

/// The rows of `rows` that match, in order; `date` gives the date a row
/// shows.
pub fn scan(
    h: &History,
    rows: Range<usize>,
    p: &Pattern,
    date: impl Fn(usize) -> String,
) -> Vec<usize> {
    rows.filter(|&r| row_matches(h, r, p, || date(r))).collect()
}

/// Where Enter or Shift+Enter goes (story 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// To the match on this row.
    To(usize),
    /// Back round to the match on this row, with a note.
    Wrapped(usize),
    /// No more matches in what is loaded, and more could load: "Search the
    /// whole history" is offered (story 5).
    End,
    /// No match at all.
    Nothing,
}

/// From row `from` (the current match, or `None` before the first one),
/// the next match down (`forward`, older) or up. Past the end it wraps
/// only if the whole history is loaded (`complete`).
pub fn step(matches: &[usize], from: Option<usize>, forward: bool, complete: bool) -> Step {
    let next = match (from, forward) {
        (None, true) => matches.first().copied(),
        (None, false) => None,
        (Some(f), true) => matches.iter().copied().find(|&m| m > f),
        (Some(f), false) => matches.iter().rev().copied().find(|&m| m < f),
    };
    match next {
        Some(m) => Step::To(m),
        None if !complete => Step::End,
        None => {
            let round = if forward {
                matches.first()
            } else {
                matches.last()
            };
            round.map_or(Step::Nothing, |&m| Step::Wrapped(m))
        }
    }
}

/// The match to go to as the query changes: the first one at or below
/// `row` (the selected one), or else the first.
pub fn first_from(matches: &[usize], row: usize) -> Option<usize> {
    matches
        .iter()
        .copied()
        .find(|&m| m >= row)
        .or_else(|| matches.first().copied())
}

/// "n" of "n of m": the place of the match on `row`, from 1.
pub fn position(matches: &[usize], row: Option<usize>) -> Option<usize> {
    matches.binary_search(&row?).ok().map(|i| i + 1)
}
