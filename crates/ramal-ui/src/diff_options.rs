//! Choices of the diff view that need no window (PRD stories 33, 35, 36).

use gpui_kit::component::diff::{DiffInlineUnit, DiffMode};
use ramal_core::state::{DiffLayout, InlineMarks};

/// Files with more changed lines than this start collapsed (story 35).
pub const LARGE_FILE_LINES: usize = 2000;

pub fn starts_collapsed(additions: usize, deletions: usize) -> bool {
    additions + deletions > LARGE_FILE_LINES
}

/// How diffs are shown. The first diff is side by side (story 33); after
/// that, whatever was chosen last. Kept for the session until state.json
/// (#14) remembers it between sessions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffPrefs {
    pub mode: DiffMode,
    /// Changes marked inside lines; `None` marks whole lines only.
    pub inline: Option<DiffInlineUnit>,
}

impl Default for DiffPrefs {
    fn default() -> Self {
        Self {
            mode: DiffMode::Split,
            inline: Some(DiffInlineUnit::Word),
        }
    }
}

/// The "Open in <tool>" button of a file header (story 36).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DifftoolButton {
    pub label: String,
    pub enabled: bool,
    /// Tooltip: the command it runs, or why it is disabled.
    pub hint: String,
}

impl DifftoolButton {
    pub fn new(tool: Option<&str>, untracked: bool) -> Self {
        let label = format!("Open in {}", tool.unwrap_or("difftool"));
        let (enabled, hint) = match (tool, untracked) {
            (None, _) => (
                false,
                "Set diff.tool (or merge.tool) in your git config to open files in an external tool"
                    .to_string(),
            ),
            (Some(_), true) => (
                false,
                "An untracked file has no version in git to compare with".to_string(),
            ),
            (Some(_), false) => (true, "git difftool --no-prompt".to_string()),
        };
        Self {
            label,
            enabled,
            hint,
        }
    }
}

/// A file size for people: bytes, KB or MB with one decimal.
pub fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    match bytes as f64 {
        b if b < KB => format!("{bytes} B"),
        b if b < KB * KB => format!("{:.1} KB", b / KB),
        b => format!("{:.1} MB", b / (KB * KB)),
    }
}

impl From<DiffLayout> for DiffPrefs {
    fn from(l: DiffLayout) -> Self {
        Self {
            mode: if l.side_by_side {
                DiffMode::Split
            } else {
                DiffMode::Unified
            },
            inline: match l.inline {
                InlineMarks::Words => Some(DiffInlineUnit::Word),
                InlineMarks::Characters => Some(DiffInlineUnit::Character),
                InlineMarks::Lines => None,
            },
        }
    }
}

impl From<DiffPrefs> for DiffLayout {
    fn from(p: DiffPrefs) -> Self {
        Self {
            side_by_side: p.mode == DiffMode::Split,
            inline: match p.inline {
                Some(DiffInlineUnit::Character) => InlineMarks::Characters,
                Some(_) => InlineMarks::Words,
                None => InlineMarks::Lines,
            },
        }
    }
}
