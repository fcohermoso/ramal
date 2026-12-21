//! The comparison (PRD 02, stories 35-38): the detail of the row selected
//! against a second row, picked with Ctrl+click or from the menu of a commit
//! or stash. It goes from the older to the newer, tree against tree, and
//! with the uncommitted changes always towards them. Both rows show
//! selected; Ctrl+click on one of them, Esc or ✕ go back to the detail.

use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use ramal_core::compare::{self as cmp, Ends, Side};
use ramal_core::message::shown_text;
use ramal_git::ObjectId;

use super::detail::{FileGroups, Target};
use super::*;
use crate::file_tree::FileTree;

pub(super) enum CompareLoad {
    Loading,
    Loaded(Arc<cmp::Comparison>),
    Failed(String),
}

/// The second row of a comparison; the first is the row of the detail.
pub(super) struct Comparison {
    pub other: Target,
    /// ⇄: from the newer to the older.
    pub reversed: bool,
    pub loaded: CompareLoad,
    pub tree: Option<FileTree>,
    pub untracked: Option<FileTree>,
}

/// The groups of a comparison in the folders the detail keeps closed.
pub(super) const COMPARE: &str = "compare:";
pub(super) const COMPARE_UNTRACKED: &str = "compare-untracked:";

fn side(t: Target) -> Side {
    match t {
        Target::Uncommitted => Side::Uncommitted,
        Target::Commit { row, id } => Side::Commit { row, id },
    }
}

impl RepoView {
    /// The ends git compares, from the detail and the second row.
    pub(super) fn compare_ends(&self) -> Option<Ends> {
        let (open, c) = (self.open.as_ref()?, self.compare.as_ref()?);
        cmp::ends(side(open.target), side(c.other), c.reversed)
    }

    /// The second row of the comparison, if there is one.
    pub fn compare_other(&self) -> Option<DetailTarget> {
        self.compare.as_ref().map(|c| match c.other {
            Target::Uncommitted => DetailTarget::Uncommitted,
            Target::Commit { row, .. } => DetailTarget::Commit(row),
        })
    }

    /// The paths of the comparison, once read: the changed files, and the
    /// untracked ones apart.
    pub fn compare_files(&self) -> Option<(Vec<String>, Vec<String>)> {
        match &self.compare.as_ref()?.loaded {
            CompareLoad::Loaded(c) => Some((
                c.files.iter().map(|f| f.path.clone()).collect(),
                c.untracked.iter().map(|f| f.path.clone()).collect(),
            )),
            _ => None,
        }
    }

    /// Whether the comparison goes from the newer to the older (⇄).
    pub fn compare_reversed(&self) -> bool {
        self.compare.as_ref().is_some_and(|c| c.reversed)
    }

    /// Ctrl+click on a row with a detail open (story 36): the first one
    /// compares; another changes the second row; one of the two ends it.
    pub(super) fn compare_click(&mut self, target: Target, cx: &mut Context<Self>) {
        let Some(open) = self.open.as_ref().map(|o| o.target) else {
            return;
        };
        let same = |a: Target, b: Target| match (a, b) {
            (Target::Commit { id: x, .. }, Target::Commit { id: y, .. }) => x == y,
            (a, b) => a == b,
        };
        if same(target, open) {
            if self.compare.is_some() {
                self.end_compare(cx);
            }
            return;
        }
        if self.compare.as_ref().is_some_and(|c| same(c.other, target)) {
            self.end_compare(cx);
            return;
        }
        self.start_compare(target, cx);
    }

    /// Compares the detail with `other`, from the older to the newer.
    pub(super) fn start_compare(&mut self, other: Target, cx: &mut Context<Self>) {
        let Some(open) = &self.open else { return };
        if open.target == other {
            return;
        }
        self.compare = Some(Comparison {
            other,
            reversed: false,
            loaded: CompareLoad::Loading,
            tree: None,
            untracked: None,
        });
        self.load_compare(cx);
    }

    /// Back to the detail of the first row.
    pub(super) fn end_compare(&mut self, cx: &mut Context<Self>) {
        self.compare = None;
        cx.notify();
    }

    /// ⇄ (story 35): not with the uncommitted changes, which are always the
    /// newer end.
    pub(super) fn swap_compare(&mut self, cx: &mut Context<Self>) {
        if !self.can_swap() {
            return;
        }
        if let Some(c) = &mut self.compare {
            c.reversed = !c.reversed;
        }
        self.load_compare(cx);
    }

    fn can_swap(&self) -> bool {
        let uncommitted = |t: Target| t == Target::Uncommitted;
        match (&self.open, &self.compare) {
            (Some(o), Some(c)) => !uncommitted(o.target) && !uncommitted(c.other),
            _ => false,
        }
    }

    /// Reads the files of the comparison again: when it starts, is swapped
    /// or, with the uncommitted changes, when they change (story 37).
    pub(super) fn load_compare(&mut self, cx: &mut Context<Self>) {
        let (Some(ends), Some(reader)) = (self.compare_ends(), self.details.clone()) else {
            if let Some(c) = &mut self.compare {
                c.loaded = CompareLoad::Failed(String::new());
            }
            cx.notify();
            return;
        };
        let read = cx.background_spawn(async move { reader.compare(ends) });
        self._tasks.push(cx.spawn(async move |this, cx| {
            let result = read.await;
            let _ = this.update(cx, |v, cx| {
                // A comparison changed meanwhile reads its own.
                if v.compare_ends() != Some(ends) {
                    return;
                }
                let Some(c) = v.compare.as_mut() else { return };
                match result {
                    Ok(found) => {
                        c.tree = Some(FileTree::new(&found.files));
                        c.untracked =
                            (!found.untracked.is_empty()).then(|| FileTree::new(&found.untracked));
                        c.loaded = CompareLoad::Loaded(Arc::new(found));
                    }
                    Err(e) => c.loaded = CompareLoad::Failed(error_text(&e)),
                }
                // Opening a comparison under review is activity (PRD 03).
                v.touch_review(cx);
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// The uncommitted changes changed: a comparison with them reads again.
    pub(super) fn recompare_uncommitted(&mut self, cx: &mut Context<Self>) {
        if self.compare_ends().is_some_and(|e| e.to.is_none()) {
            self.load_compare(cx);
        }
    }

    /// After a refresh: the second row by its hash, or no comparison.
    pub(super) fn refind_compare(&mut self) {
        let Some(c) = &mut self.compare else { return };
        if let Target::Commit { id, .. } = c.other {
            match self.history.as_ref().and_then(|h| h.find(&id)) {
                Some(row) => c.other = Target::Commit { row, id },
                None => self.compare = None,
            }
        }
    }

    /// The list item of the second row, to show it selected (story 36).
    pub(super) fn compared_item(&self) -> Option<usize> {
        self.compare.as_ref().and_then(|c| self.item_of(c.other))
    }

    /// The commit or stash of the menu against the row selected ("Compare
    /// with Selected", story 35).
    pub(super) fn compare_with_selected(&mut self, hash: &str, cx: &mut Context<Self>) {
        let Some(first) = self.selected_target() else {
            return;
        };
        let Some(other) = self.target_of_hash(hash) else {
            return;
        };
        if self.open.as_ref().map(|o| o.target) != Some(first) {
            self.select_row(first, false, cx);
        }
        self.start_compare(other, cx);
    }

    /// The commit or stash of the menu against the uncommitted changes
    /// (story 37).
    pub(super) fn compare_with_uncommitted(&mut self, hash: &str, cx: &mut Context<Self>) {
        let Some(first) = self.target_of_hash(hash) else {
            return;
        };
        if self.open.as_ref().map(|o| o.target) != Some(first) {
            self.select_row(first, false, cx);
        }
        self.start_compare(Target::Uncommitted, cx);
    }

    fn target_of_hash(&self, hash: &str) -> Option<Target> {
        let id = ObjectId::from_hex(hash.as_bytes())?;
        let row = self.history.as_ref()?.find(&id)?;
        Some(Target::Commit { row, id })
    }

    /// "a1b2c3d4  subject" of an end, or the uncommitted changes.
    pub(super) fn end_label(&self, id: Option<ObjectId>) -> (String, String) {
        let Some(id) = id else {
            return (String::new(), tr!("compare.uncommitted").to_string());
        };
        let hash = id.to_string()[..8].to_string();
        let subject = self
            .history
            .as_ref()
            .and_then(|h| Some(h.subject(h.find(&id)?).to_string()))
            .map(|s| shown_text(&s, self.message_format()))
            .unwrap_or_default();
        (hash, subject)
    }

    /// The title of the diff view of the comparison.
    pub(super) fn compare_title(&self, ends: Ends) -> String {
        let name = |id: Option<ObjectId>| match id {
            Some(id) => id.to_string()[..8].to_string(),
            None => tr!("compare.uncommitted").to_string(),
        };
        tr!(
            "compare.diff_title",
            from = name(Some(ends.from)),
            to = name(ends.to)
        )
        .to_string()
    }

    /// The comparison in place of the detail: "a → b" with both subjects
    /// and ⇄ on the left, the files on the right, ✕ to go back.
    pub(super) fn render_comparison(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let (Some(open), Some(c)) = (&self.open, &self.compare) else {
            return div().into_any_element();
        };
        let ends = self.compare_ends();
        let from = self.end_label(ends.map(|e| e.from));
        let to = self.end_label(ends.and_then(|e| e.to));
        let name = |(hash, subject): &(String, String)| {
            if hash.is_empty() {
                subject.clone()
            } else {
                hash.clone()
            }
        };
        let side_row = |id: &'static str, (hash, subject): (String, String)| {
            h_flex()
                .id(id)
                .test_support()
                .gap_2()
                .min_w_0()
                .child(
                    div()
                        .flex_none()
                        .font_family("monospace")
                        .text_color(theme.muted_foreground)
                        .child(hash),
                )
                .child(div().min_w_0().truncate().child(subject))
        };
        let can_swap = self.can_swap();
        let swap_tip = if can_swap {
            tr!("compare.swap_hint")
        } else {
            tr!("compare.swap_uncommitted")
        };
        let count = match &c.loaded {
            CompareLoad::Loading => tr!("common.loading").to_string(),
            CompareLoad::Failed(e) => e.clone(),
            CompareLoad::Loaded(l) if l.files.is_empty() && l.untracked.is_empty() => {
                tr!("compare.same").to_string()
            }
            CompareLoad::Loaded(l) => {
                crate::i18n::t_count!("compare.files", l.files.len() + l.untracked.len())
            }
        };
        let summary = v_flex()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.muted_foreground)
                    .child(tr!("compare.title")),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div()
                            .id("compare-header")
                            .test_support()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr!("compare.ends", from = name(&from), to = name(&to))),
                    )
                    .child(
                        Button::new("compare-swap")
                            .xsmall()
                            .ghost()
                            .label(tr!("compare.swap"))
                            .disabled(!can_swap)
                            .tooltip(swap_tip)
                            .on_click(cx.listener(|this, _, _, cx| this.swap_compare(cx))),
                    ),
            )
            .child(side_row("compare-from", from))
            .child(side_row("compare-to", to))
            .child(
                div()
                    .id("compare-count")
                    .test_support()
                    .pt_1()
                    .text_color(match c.loaded {
                        CompareLoad::Failed(_) => theme.danger,
                        _ => theme.muted_foreground,
                    })
                    .child(count),
            );
        let files = match &c.loaded {
            CompareLoad::Loaded(l) => self.render_files(
                &FileGroups {
                    tree: c.tree.as_ref(),
                    files: &l.files,
                    untracked: c.untracked.as_ref().map(|t| (t, l.untracked.as_slice())),
                    collapsed: &open.collapsed,
                    group: COMPARE,
                    untracked_group: COMPARE_UNTRACKED,
                    rev: ends.and_then(|e| e.to),
                    untracked_rev: None,
                },
                cx,
            ),
            _ => div().into_any_element(),
        };
        let close_tip = tr!("compare.close_hint");
        h_flex()
            .id("detail")
            .test_support()
            .h(px(self.detail_px()))
            .w_full()
            .items_start()
            .gap_3()
            .p_3()
            .text_sm()
            .bg(theme.secondary)
            .border_y_1()
            .border_color(theme.border)
            .child(
                div()
                    .id("compare-summary")
                    .test_support()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .child(summary),
            )
            .child(
                div()
                    .id("detail-files")
                    .test_support()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .child(files),
            )
            .child(
                Button::new("compare-close")
                    .small()
                    .ghost()
                    .label("✕")
                    .tooltip(close_tip)
                    .on_click(cx.listener(|this, _, _, cx| this.end_compare(cx))),
            )
            .into_any_element()
    }
}
