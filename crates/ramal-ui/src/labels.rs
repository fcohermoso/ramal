//! Texts of a commit row: ref labels and dates.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use ramal_core::History;
use ramal_git::RefKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelKind {
    Branch,
    Remote,
    Tag,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefLabel {
    pub kind: LabelKind,
    pub text: String,
    /// The branch HEAD is on, drawn in bold (story 13).
    pub current: bool,
}

/// Labels of `row`: the current branch first, then the other branches,
/// the remote branches and the tags, each group in git's order.
pub fn row_labels(h: &History, row: usize) -> Vec<RefLabel> {
    let current = h.current_branch();
    let mut labels: Vec<RefLabel> = h
        .refs_at(row)
        .iter()
        .map(|r| RefLabel {
            kind: match r.kind {
                RefKind::Branch => LabelKind::Branch,
                RefKind::Remote => LabelKind::Remote,
                RefKind::Tag => LabelKind::Tag,
            },
            current: r.kind == RefKind::Branch && current == Some(r.name.as_str()),
            text: r.name.clone(),
        })
        .collect();
    // Stable: refs_at already groups by kind in git's order.
    labels.sort_by_key(|l| (!l.current, l.kind as u8));
    labels
}

/// "Date & time", the default date format of neo (story 49).
pub fn format_date(secs: i64, tz: &TimeZone) -> String {
    match Timestamp::from_second(secs) {
        Ok(t) => t
            .to_zoned_datetime(tz.clone())
            .strftime("%-d %b %Y %H:%M")
            .to_string(),
        Err(_) => String::new(),
    }
}
