//! Texts of a commit row: ref labels and dates.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use ramal_core::History;
use ramal_core::settings::DateFormat;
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

/// A date in the format chosen (story 49). `now` is for the relative one.
pub fn format_date(secs: i64, tz: &TimeZone, format: DateFormat, now: i64) -> String {
    let pattern = match format {
        DateFormat::DateTime => "%-d %b %Y %H:%M",
        DateFormat::Date => "%-d %b %Y",
        DateFormat::IsoDateTime => "%Y-%m-%d %H:%M",
        DateFormat::IsoDate => "%Y-%m-%d",
        DateFormat::Relative => return relative_date(secs, now),
    };
    match Timestamp::from_second(secs) {
        Ok(t) => t
            .to_zoned_datetime(tz.clone())
            .strftime(pattern)
            .to_string(),
        Err(_) => String::new(),
    }
}

/// "5 minutes ago", with the largest unit that fits and neo's lengths of a
/// month and a year.
fn relative_date(secs: i64, now: i64) -> String {
    const UNITS: [(i64, &str); 7] = [
        (31_557_600, "year"),
        (2_629_800, "month"),
        (604_800, "week"),
        (86_400, "day"),
        (3_600, "hour"),
        (60, "minute"),
        (1, "second"),
    ];
    let diff = now - secs;
    let (length, unit) = UNITS
        .into_iter()
        .find(|(length, _)| diff.abs() >= *length)
        .unwrap_or((1, "second"));
    let n = (diff.abs() as f64 / length as f64).round() as i64;
    let s = if n == 1 { "" } else { "s" };
    if diff < 0 {
        format!("in {n} {unit}{s}")
    } else {
        format!("{n} {unit}{s} ago")
    }
}
