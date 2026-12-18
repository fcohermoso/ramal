//! The detail of a commit or of the uncommitted changes, open under its
//! row (PRD stories 27-31).

use std::collections::HashSet;
use std::sync::Arc;

use gpui_kit::base::SelectableText;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::link::Link;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ramal_core::CommitDetail;
use ramal_git::{ChangeKind, ChangedFile, Lines, ObjectId};

use super::RepoView;
use crate::file_tree::{FileTree, TreeRow};
use crate::i18n::{format_number, t_count, tr};
use crate::labels::format_date;
use ramal_core::settings::DateFormat;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Uncommitted,
    /// A commit, by its row and hash. Loading more never moves rows; a
    /// refresh may, and then finds the commit again by its hash.
    Commit {
        row: usize,
        id: ObjectId,
    },
}

pub(crate) enum Loaded {
    Loading,
    Commit(Arc<CommitDetail>),
    Uncommitted(Arc<Vec<ChangedFile>>),
    Failed(String),
}

pub(crate) struct OpenDetail {
    pub target: Target,
    pub loaded: Loaded,
    pub tree: Option<FileTree>,
    /// The untracked files of a stash, apart (PRD 01, story 39).
    pub untracked: Option<FileTree>,
    pub collapsed: HashSet<String>,
}

impl OpenDetail {
    pub fn new(target: Target) -> Self {
        Self {
            target,
            loaded: Loaded::Loading,
            tree: None,
            untracked: None,
            collapsed: HashSet::new(),
        }
    }

    fn files(&self) -> &[ChangedFile] {
        match &self.loaded {
            Loaded::Commit(d) => &d.files,
            Loaded::Uncommitted(f) => f,
            Loaded::Loading | Loaded::Failed(_) => &[],
        }
    }

    fn untracked_files(&self) -> &[ChangedFile] {
        match &self.loaded {
            Loaded::Commit(d) => &d.untracked,
            _ => &[],
        }
    }

    pub fn set_loaded(&mut self, loaded: Loaded) {
        self.loaded = loaded;
        self.tree = Some(FileTree::new(self.files()));
        let untracked = self.untracked_files();
        self.untracked = (!untracked.is_empty()).then(|| FileTree::new(untracked));
    }
}

impl RepoView {
    pub(super) fn render_detail(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let Some(open) = &self.open else {
            return div().into_any_element();
        };
        let summary: AnyElement = match &open.loaded {
            Loaded::Loading => div()
                .text_color(theme.muted_foreground)
                .child(tr!("common.loading"))
                .into_any_element(),
            Loaded::Failed(e) => div()
                .id("detail-error")
                .test_support()
                .text_color(theme.danger)
                .child(e.clone())
                .into_any_element(),
            Loaded::Uncommitted(f) => v_flex()
                .gap_1()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr!("common.uncommitted")),
                )
                .child(
                    div()
                        .text_color(theme.muted_foreground)
                        .child(t_count!("detail.changed_files", f.len())),
                )
                .into_any_element(),
            Loaded::Commit(d) => match self.open_stash() {
                Some(n) => self.render_stash_summary(d, n, cx),
                None => self.render_summary(d, cx),
            },
        };
        let conflicts = match open.target {
            Target::Uncommitted => self.render_conflicts(cx),
            Target::Commit { .. } => None,
        };
        // With only conflicts, their group says it all.
        let files = if conflicts.is_some() && open.files().is_empty() {
            div().into_any_element()
        } else {
            self.render_files(open, cx)
        };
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
                    .id("detail-summary")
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
                    .children(conflicts)
                    .child(files),
            )
            .child(
                Button::new("detail-close")
                    .small()
                    .ghost()
                    .label("✕")
                    .on_click(cx.listener(|this, _, _, cx| this.close_detail(cx))),
            )
            .into_any_element()
    }

    fn render_summary(&self, d: &CommitDetail, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let s = &d.summary;
        let field = |label: SharedString, value: AnyElement| {
            h_flex()
                .gap_2()
                .items_start()
                .child(
                    div()
                        .flex_none()
                        .w(px(80.))
                        .text_color(theme.muted_foreground)
                        .child(label),
                )
                .child(div().min_w_0().child(value))
        };
        let person = |id: &'static str, name: &str, email: &str| {
            Link::new(id)
                .href(format!("mailto:{email}"))
                .child(format!("{name} <{email}>"))
                .into_any_element()
        };
        let parents = if s.parents.is_empty() {
            tr!("detail.no_parents").to_string()
        } else {
            s.parents
                .iter()
                .map(|p| p.to_string()[..10].to_string())
                .collect::<Vec<_>>()
                .join(", ")
        };
        v_flex()
            .gap_1()
            .child(field(
                tr!("detail.commit"),
                SelectableText::new("detail-hash", s.hash.to_string()).into_any_element(),
            ))
            .child(field(
                tr!("detail.parents"),
                div().child(parents).into_any_element(),
            ))
            .child(field(
                tr!("detail.author"),
                person("detail-author", &s.author_name, &s.author_email),
            ))
            .child(field(
                tr!("detail.date"),
                div()
                    .child(format_date(
                        s.author_time,
                        &self.tz,
                        DateFormat::DateTime,
                        s.author_time,
                    ))
                    .into_any_element(),
            ))
            .child(field(
                tr!("detail.committer"),
                person("detail-committer", &s.committer_name, &s.committer_email),
            ))
            .child(
                div()
                    .id("detail-message")
                    .test_support()
                    .pt_2()
                    .mt_1()
                    .border_t_1()
                    .border_color(theme.border)
                    .child(SelectableText::new(
                        "detail-message-text",
                        s.message.clone(),
                    )),
            )
            .into_any_element()
    }

    fn render_files(&self, open: &OpenDetail, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let Some(tree) = &open.tree else {
            return div().into_any_element();
        };
        let files = open.files();
        let untracked = open.untracked.as_ref().map(|t| (t, open.untracked_files()));
        if files.is_empty() && untracked.is_none() {
            return div()
                .text_color(theme.muted_foreground)
                .child(tr!("detail.no_files"))
                .into_any_element();
        }
        v_flex()
            .child(self.render_tree(tree, files, &open.collapsed, "", cx))
            .when_some(untracked, |d, (tree, files)| {
                d.child(
                    div()
                        .id("detail-untracked")
                        .test_support()
                        .pt_2()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr!("detail.untracked")),
                )
                .child(self.render_tree(
                    tree,
                    files,
                    &open.collapsed,
                    UNTRACKED,
                    cx,
                ))
            })
            .into_any_element()
    }

    /// The rows of a file tree. `group` goes before the ids of its rows and
    /// the keys of its folders, so two trees of one detail stay apart.
    fn render_tree(
        &self,
        tree: &FileTree,
        files: &[ChangedFile],
        collapsed: &HashSet<String>,
        group: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let collapsed: HashSet<String> = collapsed
            .iter()
            .filter_map(|k| k.strip_prefix(group))
            .map(str::to_string)
            .collect();
        let rows = tree.rows(&collapsed);
        v_flex()
            .children(rows.into_iter().map(|row| {
                let line = h_flex().h(px(22.)).gap_2();
                match row {
                    TreeRow::Folder {
                        path,
                        name,
                        depth,
                        expanded,
                        added,
                        deleted,
                    } => line
                        .id(SharedString::from(format!("{group}folder:{path}")))
                        .test_support()
                        .pl(px(depth as f32 * 14.))
                        .cursor_pointer()
                        .hover(|d| d.bg(theme.list_hover))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_folder(&format!("{group}{path}"), cx);
                        }))
                        .child(div().w(px(10.)).child(if expanded { "▾" } else { "▸" }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(format!("{name}/")),
                        )
                        .children(
                            (added + deleted > 0)
                                .then(|| counts(&theme, Lines::Counted { added, deleted })),
                        )
                        .into_any_element(),
                    TreeRow::File { file, name, depth } => {
                        let f = &files[file];
                        let (letter, colour) = match f.kind {
                            ChangeKind::Added => ("A", theme.success),
                            ChangeKind::Modified => ("M", theme.warning),
                            ChangeKind::Deleted => ("D", theme.danger),
                            ChangeKind::Renamed => ("R", theme.info),
                        };
                        let shown = match &f.old_path {
                            Some(old) => format!("{name}  ← {old}"),
                            None => name,
                        };
                        let path = f.path.clone();
                        line.id(SharedString::from(format!("{group}file:{}", f.path)))
                            .test_support()
                            .cursor_pointer()
                            .hover(|d| d.bg(theme.list_hover))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_diff(path.clone(), window, cx);
                            }))
                            .pl(px(depth as f32 * 14. + 10.))
                            .child(div().w(px(12.)).text_color(colour).child(letter))
                            .child(div().flex_1().min_w_0().truncate().child(shown))
                            .child(counts(&theme, f.lines))
                            .into_any_element()
                    }
                }
            }))
            .into_any_element()
    }
}

/// The group of the untracked files of a stash.
const UNTRACKED: &str = "untracked:";

fn counts(theme: &gpui_kit::component::Theme, lines: Lines) -> AnyElement {
    match lines {
        Lines::Counted { added, deleted } => h_flex()
            .flex_none()
            .gap_1()
            .text_xs()
            .child(
                div()
                    .text_color(theme.success)
                    .child(format!("+{}", format_number(added as usize))),
            )
            .child(
                div()
                    .text_color(theme.danger)
                    .child(format!("−{}", format_number(deleted as usize))),
            )
            .into_any_element(),
        Lines::Binary => div()
            .flex_none()
            .text_xs()
            .text_color(theme.muted_foreground)
            .child(tr!("detail.binary"))
            .into_any_element(),
        Lines::Unknown => div().into_any_element(),
    }
}
