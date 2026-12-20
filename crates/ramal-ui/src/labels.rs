//! Texts of a commit row: ref labels and dates.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use ramal_core::History;
use ramal_core::settings::DateFormat;
use std::collections::BTreeMap;

use ramal_git::{RefKind, Upstream};
use rust_i18n::t;

use crate::i18n::t_count;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelKind {
    Branch,
    Remote,
    Tag,
    /// `origin/HEAD`: a label without a menu (PRD 02, story 19).
    RemoteHead,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefLabel {
    pub kind: LabelKind,
    pub text: String,
    /// The branch HEAD is on, drawn in bold (story 13).
    pub current: bool,
    /// A local branch whose upstream is on the same commit: one label for
    /// both (PRD 02, story 30).
    pub paired: Option<Paired>,
}

/// The upstream that shares the label of a local branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paired {
    /// `origin/main`, the remote branch its menu acts on.
    pub name: String,
    /// `origin` when the branch has the same name there, else `origin/fix-1`.
    pub shown: String,
}

impl RefLabel {
    /// What the label says: `main ⇅ origin` for a combined one.
    pub fn shown(&self) -> String {
        match &self.paired {
            Some(p) => format!("{} ⇅ {}", self.text, p.shown),
            None => self.text.clone(),
        }
    }
}

/// Each local branch whose upstream (by `upstreams`) is among `labels` takes
/// it into its own label (PRD 02, story 30). A local upstream never pairs.
pub fn combine(mut labels: Vec<RefLabel>, upstreams: &BTreeMap<String, Upstream>) -> Vec<RefLabel> {
    let remotes: Vec<String> = labels
        .iter()
        .filter(|r| r.kind == LabelKind::Remote)
        .map(|r| r.text.clone())
        .collect();
    let mut taken = Vec::new();
    for l in labels.iter_mut().filter(|l| l.kind == LabelKind::Branch) {
        let Some(up) = upstreams.get(&l.text).filter(|u| !u.is_local()) else {
            continue;
        };
        let name = up.name().to_string();
        if !remotes.contains(&name) {
            continue;
        }
        let shown = if up.branch == l.text {
            up.remote.clone()
        } else {
            name.clone()
        };
        taken.push(name.clone());
        l.paired = Some(Paired { name, shown });
    }
    labels.retain(|r| !(r.kind == LabelKind::Remote && taken.contains(&r.text)));
    labels
}

/// Labels of `row`: the current branch first, then the other branches,
/// the remote branches and the tags, each group in git's order. The
/// `origin/HEAD` labels go unless `remote_heads` (PRD 02, story 19).
pub fn row_labels(h: &History, row: usize, remote_heads: bool) -> Vec<RefLabel> {
    let current = h.current_branch();
    let mut labels: Vec<RefLabel> = h
        .refs_at(row)
        .iter()
        .filter(|r| remote_heads || r.kind != RefKind::RemoteHead)
        .map(|r| RefLabel {
            kind: match r.kind {
                RefKind::Branch => LabelKind::Branch,
                RefKind::Remote => LabelKind::Remote,
                RefKind::Tag => LabelKind::Tag,
                RefKind::RemoteHead => LabelKind::RemoteHead,
            },
            current: r.kind == RefKind::Branch && current == Some(r.name.as_str()),
            text: r.name.clone(),
            paired: None,
        })
        .collect();
    // Stable: refs_at already groups by kind in git's order.
    labels.sort_by_key(|l| (!l.current, l.kind as u8));
    labels
}

/// A date in the format chosen (story 49), in the current language. `now` is
/// for the relative one.
pub fn format_date(secs: i64, tz: &TimeZone, format: DateFormat, now: i64) -> String {
    let pattern = match format {
        DateFormat::DateTime => t!("format.date_time"),
        DateFormat::Date => t!("format.date"),
        DateFormat::IsoDateTime => "%Y-%m-%d %H:%M".into(),
        DateFormat::IsoDate => "%Y-%m-%d".into(),
        DateFormat::Relative => return relative_date(secs, now),
    };
    let Ok(t) = Timestamp::from_second(secs) else {
        return String::new();
    };
    let date = t.to_zoned_datetime(tz.clone());
    // jiff only has the English months.
    let months = t!("format.months");
    let month = months.split(' ').nth(date.month() as usize - 1);
    date.strftime(&pattern.replace("%b", month.unwrap_or("%m")))
        .to_string()
}

/// "5 minutes ago", with the largest unit that fits and neo's lengths of a
/// month and a year.
fn relative_date(secs: i64, now: i64) -> String {
    const UNITS: [(i64, &str, &str); 7] = [
        (31_557_600, "ago.year", "within.year"),
        (2_629_800, "ago.month", "within.month"),
        (604_800, "ago.week", "within.week"),
        (86_400, "ago.day", "within.day"),
        (3_600, "ago.hour", "within.hour"),
        (60, "ago.minute", "within.minute"),
        (1, "ago.second", "within.second"),
    ];
    let diff = now - secs;
    let (length, ago, within) = UNITS
        .into_iter()
        .find(|(length, ..)| diff.abs() >= *length)
        .unwrap_or(UNITS[UNITS.len() - 1]);
    let n = (diff.abs() as f64 / length as f64).round() as usize;
    t_count!(if diff < 0 { within } else { ago }, n)
}

/// What the branch filter says when closed (PRD 02, story 16): the first
/// two ticked, and how many more, as in "main, release/* +2". `all` when
/// nothing is.
pub fn filter_summary(titles: &[&str], all: &str, more: impl Fn(usize) -> String) -> String {
    match titles {
        [] => all.to_string(),
        [a] => a.to_string(),
        [a, b] => format!("{a}, {b}"),
        [a, b, rest @ ..] => format!("{a}, {b} {}", more(rest.len())),
    }
}
