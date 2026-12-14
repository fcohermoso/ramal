//! Choices of the diff view that need no window (PRD stories 33, 35, 36):
//! the first mode, which files start collapsed and the difftool button.

use gpui_kit::component::diff::{DiffInlineUnit, DiffMode};
use ramal_ui::diff_options::{DiffPrefs, DifftoolButton, LARGE_FILE_LINES, starts_collapsed};

#[test]
fn the_first_diff_is_side_by_side_with_words_marked() {
    let p = DiffPrefs::default();
    assert_eq!(p.mode, DiffMode::Split);
    assert_eq!(p.inline, Some(DiffInlineUnit::Word));
}

#[test]
fn files_with_more_than_2000_changed_lines_start_collapsed() {
    assert_eq!(LARGE_FILE_LINES, 2000);
    assert!(!starts_collapsed(1500, 500));
    assert!(starts_collapsed(1500, 501));
    assert!(starts_collapsed(0, 2001));
}

#[test]
fn the_difftool_button_names_the_tool_or_says_how_to_set_one() {
    let b = DifftoolButton::new(Some("meld"), false);
    assert_eq!(b.label, "Open in meld");
    assert!(b.enabled);

    let b = DifftoolButton::new(None, false);
    assert_eq!(b.label, "Open in difftool");
    assert!(!b.enabled);
    assert!(b.hint.contains("diff.tool"), "{}", b.hint);
}

#[test]
fn untracked_files_cannot_open_in_the_difftool() {
    let b = DifftoolButton::new(Some("meld"), true);
    assert_eq!(b.label, "Open in meld");
    assert!(!b.enabled);
    assert!(b.hint.contains("untracked"), "{}", b.hint);
}

#[test]
fn sizes_read_in_kilobytes_or_megabytes() {
    use ramal_ui::diff_options::format_size;
    assert_eq!(format_size(900), "900 B");
    assert_eq!(format_size(1536), "1.5 KB");
    assert_eq!(format_size(3 * 1024 * 1024 + 300_000), "3.3 MB");
}

#[test]
fn the_diff_layout_is_saved_and_read_back() {
    use gpui_kit::component::diff::{DiffInlineUnit, DiffMode};
    use ramal_core::state::DiffLayout;
    for mode in [DiffMode::Split, DiffMode::Unified] {
        for inline in [
            None,
            Some(DiffInlineUnit::Word),
            Some(DiffInlineUnit::Character),
        ] {
            let p = DiffPrefs { mode, inline };
            assert_eq!(DiffPrefs::from(DiffLayout::from(p)), p);
        }
    }
    assert_eq!(DiffPrefs::from(DiffLayout::default()), DiffPrefs::default());
}
