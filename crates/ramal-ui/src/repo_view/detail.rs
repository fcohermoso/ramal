//! The detail of a commit or of the uncommitted changes, open under its
//! row (PRD stories 27-31).

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::base::text::{TextView, TextViewState};
use gpui_kit::base::{Selectable as _, SelectableText};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::link::Link;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ramal_core::CommitDetail;
use ramal_core::message::{MessageFormat, shown_text, spans, spans_linked};

use crate::issue_linking::open_url;
use ramal_git::{ChangeKind, ChangedFile, Lines, ObjectId, Signature};

use super::RepoView;
use super::review::ReviewMarks;
use crate::commands::Command;
use crate::file_tree::{FileTree, TreeRow, list_rows};
use crate::file_view::FileTarget;
use crate::i18n::{format_number, t_count, tr};
use crate::labels::format_date;
use crate::message_text::{MarkdownSource, Tone, flatten, signature_text, to_markdown};
use ramal_core::settings::{DateFormat, FileView};

/// The files of a detail or of a comparison, in their groups (the changed
/// ones and the untracked ones), with the revision their menu acts on.
pub(super) struct FileGroups<'a> {
    pub tree: Option<&'a FileTree>,
    pub files: &'a [ChangedFile],
    pub untracked: Option<(&'a FileTree, &'a [ChangedFile])>,
    pub collapsed: &'a HashSet<String>,
    /// Before the ids of the rows and the keys of the folders.
    pub group: &'static str,
    pub untracked_group: &'static str,
    pub rev: Option<ObjectId>,
    pub untracked_rev: Option<ObjectId>,
}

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

pub(crate) enum SignatureLoad {
    /// Off in the preferences, or a stash.
    NotAsked,
    Loading,
    /// `None`: not signed, so no row.
    Loaded(Option<Signature>),
    /// Git failed: no row either; the rest of the detail is what counts.
    Failed,
}

/// The message of a commit as the Kit's `TextView` draws it (PRD 02,
/// stories 46-48).
pub(crate) struct MessageView {
    state: Entity<TextViewState>,
    source: Rc<MarkdownSource>,
    /// The link under the last right click, for its menu.
    link: Rc<RefCell<Option<String>>>,
}

pub(crate) struct OpenDetail {
    pub target: Target,
    pub loaded: Loaded,
    pub tree: Option<FileTree>,
    /// The untracked files of a stash, apart (PRD 01, story 39).
    pub untracked: Option<FileTree>,
    pub collapsed: HashSet<String>,
    pub signature: SignatureLoad,
    pub message: Option<MessageView>,
}

impl OpenDetail {
    pub fn new(target: Target) -> Self {
        Self {
            target,
            loaded: Loaded::Loading,
            tree: None,
            untracked: None,
            collapsed: HashSet::new(),
            signature: SignatureLoad::NotAsked,
            message: None,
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
    /// The URLs of the links of the message of the open commit, in order
    /// (PRD 02, story 48; PRD 04, story 19).
    pub fn message_links(&self) -> Vec<String> {
        let message = self.open.as_ref().and_then(|o| o.message.as_ref());
        message.map_or_else(Vec::new, |m| {
            m.source.links.iter().map(|(_, url)| url.clone()).collect()
        })
    }

    /// How messages show now (PRD 02, stories 46 and 47).
    pub(super) fn message_format(&self) -> MessageFormat {
        MessageFormat {
            markdown: self.config.messages.markdown,
            shortcodes: self.config.messages.shortcodes,
        }
    }

    /// Asks for the signature of the open commit apart from the rest of its
    /// detail, so that gpg or ssh-keygen do not hold it back (story 43).
    pub(super) fn load_signature(&mut self, cx: &mut Context<Self>) {
        let wanted = self.config.messages.signature && self.open_stash().is_none();
        let Some(reader) = self.details.clone() else {
            return;
        };
        let Some(open) = self.open.as_mut() else {
            return;
        };
        let Target::Commit { id, .. } = open.target else {
            return;
        };
        if !wanted {
            open.signature = SignatureLoad::NotAsked;
            return;
        }
        if !matches!(open.signature, SignatureLoad::NotAsked) {
            return;
        }
        open.signature = SignatureLoad::Loading;
        let read = cx.background_spawn(async move { reader.signature(id) });
        self._tasks.push(cx.spawn(async move |this, cx| {
            let result = read.await;
            let _ = this.update(cx, |v, cx| {
                // By hash: a refresh meanwhile may move its row.
                let same = |o: &&mut OpenDetail| {
                    matches!(o.target, Target::Commit { id: i, .. } if i == id)
                };
                if let Some(open) = v.open.as_mut().filter(same) {
                    open.signature = match result {
                        Ok(s) => SignatureLoad::Loaded(s),
                        Err(_) => SignatureLoad::Failed,
                    };
                    cx.notify();
                }
            });
        }));
    }

    /// The message of the open commit for its `TextView`, again when the
    /// preferences change how it shows.
    pub(super) fn build_message(&mut self, cx: &mut Context<Self>) {
        let format = self.message_format();
        let Some(open) = self.open.as_mut() else {
            return;
        };
        let Loaded::Commit(d) = &open.loaded else {
            return;
        };
        let linker = self.linker.clone();
        let source = to_markdown(&spans_linked(&d.summary.message, format, linker.as_deref()));
        match &mut open.message {
            Some(m) if m.source.source == source.source => {}
            Some(m) => {
                m.state.update(cx, |s, cx| s.set_text(&source.source, cx));
                m.source = Rc::new(source);
            }
            None => {
                let state =
                    cx.new(|cx| TextViewState::markdown(&source.source, cx).hit_testable(true));
                open.message = Some(MessageView {
                    state,
                    source: Rc::new(source),
                    link: Rc::default(),
                });
            }
        }
    }

    /// The message: marks, emoji and links that open the browser, with
    /// "Open Link" and "Copy Link" on a right click (story 48).
    fn render_message(&self, d: &CommitDetail) -> AnyElement {
        let Some(m) = self.open.as_ref().and_then(|o| o.message.as_ref()) else {
            return SelectableText::new("detail-message-text", d.summary.message.clone())
                .into_any_element();
        };
        let (state, source, link) = (m.state.clone(), m.source.clone(), m.link.clone());
        let at = link.clone();
        div()
            .id("detail-message-links")
            .context_menu(move |menu, _, _| {
                let Some(url) = at.borrow().clone() else {
                    return menu;
                };
                let open = url.clone();
                menu.item(
                    PopupMenuItem::new(tr!("detail.open_link"))
                        .on_click(move |_, window, cx| open_url(&open, window, cx)),
                )
                .item(
                    PopupMenuItem::new(tr!("detail.copy_link")).on_click(move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(url.clone()))
                    }),
                )
            })
            .child(
                div()
                    .id("detail-message-text")
                    .test_support()
                    // Before the menu opens: which link is under the pointer.
                    .on_mouse_down(MouseButton::Right, move |e, _, cx| {
                        let hit = state.read(cx).source_offset_for_point(e.position);
                        let url = hit.and_then(|h| source.link_at(h.offset()).map(str::to_string));
                        link.replace(url);
                    })
                    .child(TextView::new(&m.state)),
            )
            .into_any_element()
    }

    /// The "Signature" row (stories 43 and 44), once it is known that the
    /// commit is signed.
    fn render_signature(&self, cx: &mut Context<Self>) -> Option<(SharedString, AnyElement)> {
        let theme = cx.theme().clone();
        let s = match &self.open.as_ref()?.signature {
            SignatureLoad::Loaded(Some(s)) => s.clone(),
            _ => return None,
        };
        let (text, tone, details) = signature_text(&s);
        let colour = match tone {
            Tone::Good => theme.success,
            Tone::Unknown => theme.success.opacity(0.7),
            Tone::Warning => theme.warning,
            Tone::Danger => theme.danger,
            Tone::Muted => theme.muted_foreground,
        };
        let details = SharedString::from(details);
        let value = div()
            .id("detail-signature")
            .test_support()
            .text_color(colour)
            .child(text)
            .tooltip(move |window, cx| Tooltip::new(details.clone()).build(window, cx))
            .into_any_element();
        Some((tr!("detail.signature"), value))
    }

    pub(super) fn render_detail(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let Some(open) = &self.open else {
            return div().into_any_element();
        };
        // A comparison takes the place of the detail (PRD 02, story 35).
        if self.compare.is_some() {
            return self.render_comparison(cx);
        }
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
            self.render_files(&self.detail_groups(open), cx)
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
        let parents = self.render_parents(&s.parents, cx);
        let signature = self.render_signature(cx);
        let message = self.render_message(d);
        v_flex()
            .gap_1()
            .child(field(
                tr!("detail.commit"),
                SelectableText::new("detail-hash", s.hash.to_string()).into_any_element(),
            ))
            .child(field(tr!("detail.parents"), parents))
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
            .children(signature.map(|(label, value)| field(label, value)))
            .child(
                div()
                    .id("detail-message")
                    .test_support()
                    .pt_2()
                    .mt_1()
                    .border_t_1()
                    .border_color(theme.border)
                    .child(message),
            )
            .into_any_element()
    }

    /// The parents as short hashes that select their commit, loading until
    /// it shows, with its subject in a tooltip (PRD 02, story 33).
    fn render_parents(&self, parents: &[ObjectId], cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        if parents.is_empty() {
            return div().child(tr!("detail.no_parents")).into_any_element();
        }
        let h = self.history.as_ref();
        h_flex()
            .flex_wrap()
            .gap_2()
            .children(parents.iter().enumerate().map(|(i, &id)| {
                let hash = id.to_string();
                let subject = h
                    .and_then(|h| Some(h.subject(h.find(&id)?).to_string()))
                    .map(|s| shown_text(&s, self.message_format()));
                let tip = SharedString::from(match subject {
                    Some(s) => format!("{}\n{s}", &hash[..10]),
                    None => format!("{hash}\n({})", tr!("detail.not_loaded")),
                });
                div()
                    .id(("detail-parent", i))
                    .test_support()
                    .cursor_pointer()
                    .text_color(theme.link)
                    .hover(|d| d.underline())
                    .child(hash[..10].to_string())
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                    .on_click(cx.listener(move |this, _, _, cx| this.go_to_commit(id, cx)))
            }))
            .into_any_element()
    }

    /// The files of the open detail, in the revision of its commit or stash
    /// (PRD 02, story 40); the untracked ones of a stash in its third parent.
    fn detail_groups<'a>(&self, open: &'a OpenDetail) -> FileGroups<'a> {
        let (rev, untracked_rev) = match (&open.target, &open.loaded) {
            (Target::Commit { id, .. }, Loaded::Commit(d)) => {
                (Some(*id), d.summary.parents.get(2).copied())
            }
            (Target::Commit { id, .. }, _) => (Some(*id), None),
            (Target::Uncommitted, _) => (None, None),
        };
        FileGroups {
            tree: open.tree.as_ref(),
            files: open.files(),
            untracked: open.untracked.as_ref().map(|t| (t, open.untracked_files())),
            collapsed: &open.collapsed,
            group: "",
            untracked_group: UNTRACKED,
            rev,
            untracked_rev,
        }
    }

    pub(super) fn render_files(&self, g: &FileGroups<'_>, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let Some(tree) = g.tree else {
            return div().into_any_element();
        };
        let (files, untracked) = (g.files, g.untracked);
        if files.is_empty() && untracked.is_none() {
            return div()
                .text_color(theme.muted_foreground)
                .child(tr!("detail.no_files"))
                .into_any_element();
        }
        let list = self.config.presentation.files == FileView::List;
        let marks = self.review_marks();
        let group = |tree: &FileTree,
                     files: &[ChangedFile],
                     group: &'static str,
                     rev: Option<ObjectId>,
                     cx: &mut Context<Self>| {
            let at = Place {
                group,
                rev,
                marks: marks.as_ref(),
            };
            if list {
                self.render_list(files, at, cx)
            } else {
                self.render_tree(tree, files, g.collapsed, at, cx)
            }
        };
        v_flex()
            .children(self.render_review_line(cx))
            .child(self.render_files_header(list, cx))
            .child(group(tree, files, g.group, g.rev, cx))
            .when_some(untracked, |d, (tree, files)| {
                d.child(
                    div()
                        .id("detail-untracked")
                        .test_support()
                        .pt_2()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr!("detail.untracked")),
                )
                .child(group(tree, files, g.untracked_group, g.untracked_rev, cx))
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
        at: Place<'_>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let group = at.group;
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
                        // Bold with a file pending inside (PRD 03, story 2).
                        .when(at.marks.is_some_and(|m| m.folder_pending(&path)), |d| {
                            d.font_weight(FontWeight::BOLD)
                        })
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
                        self.render_file(&files[file], None, name, depth as f32 * 14. + 10., at, cx)
                    }
                }
            }))
            .into_any_element()
    }
}

impl RepoView {
    /// A changed file: its kind, its name (after its folder, dimmed, in the
    /// list) and its lines. A click opens its diff; a right click, its menu
    /// in revision `rev` (PRD 02, stories 39 and 40).
    fn render_file(
        &self,
        f: &ChangedFile,
        folder: Option<String>,
        name: String,
        indent: f32,
        at: Place<'_>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let (group, rev) = (at.group, at.rev);
        let pending = at.marks.is_some_and(|m| m.pending.contains(&f.path));
        let viewed = at
            .marks
            .is_some_and(|m| m.last_viewed.as_deref() == Some(f.path.as_str()));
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
        let target = FileTarget {
            path: f.path.clone(),
            rev,
            in_revision: f.kind != ChangeKind::Deleted,
        };
        let view = cx.entity().downgrade();
        h_flex()
            .h(px(22.))
            .gap_2()
            .id(SharedString::from(format!("{group}file:{}", f.path)))
            .test_support()
            .cursor_pointer()
            .hover(|d| d.bg(theme.list_hover))
            .on_click(cx.listener(move |this, _, window, cx| {
                // A click reviews it (PRD 03, story 6).
                this.review_mark(&path, window, cx);
                this.open_diff(path.clone(), window, cx);
            }))
            .pl(px(indent))
            .child(div().w(px(12.)).text_color(colour).child(letter))
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .children(folder.map(|d| {
                        div()
                            .flex_none()
                            .text_color(theme.muted_foreground)
                            .child(d)
                    }))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .when(pending, |d| d.font_weight(FontWeight::BOLD))
                            .child(shown),
                    )
                    // The last viewed (PRD 03, story 9).
                    .when(viewed, |d| {
                        d.child(
                            div()
                                .id(SharedString::from(format!("{group}viewed:{}", f.path)))
                                .test_support()
                                .flex_none()
                                .pl_1()
                                .text_color(theme.muted_foreground)
                                .child(Icon::new(IconName::Eye).xsmall())
                                .tooltip(|window, cx| {
                                    Tooltip::new(tr!("review.last_viewed")).build(window, cx)
                                }),
                        )
                    }),
            )
            .child(counts(&theme, f.lines))
            .context_menu(move |menu, _, cx| {
                Self::select_file_for_menu(&view, target.clone(), menu, cx)
            })
            .into_any_element()
    }

    /// The files by full path (PRD 02, story 32).
    fn render_list(
        &self,
        files: &[ChangedFile],
        at: Place<'_>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        v_flex()
            .children(list_rows(files).into_iter().map(|r| {
                let folder = (!r.folder.is_empty()).then_some(r.folder);
                self.render_file(&files[r.file], folder, r.name, 10., at, cx)
            }))
            .into_any_element()
    }

    /// The title of the files, with the switch between tree and list (PRD
    /// 02, story 32), which is a preference of the app.
    fn render_files_header(&self, list: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let switch = |id: &'static str, label: SharedString, on: bool, command: Command| {
            let focus = self.focus.clone();
            Button::new(id)
                .xsmall()
                .ghost()
                .label(label)
                .selected(on)
                // Not from inside this view: the window runs it, and it
                // updates every tab.
                .on_click(move |_, window, cx| {
                    focus.dispatch_action(command.action().as_ref(), window, cx);
                })
        };
        h_flex()
            .id("detail-files-header")
            .test_support()
            .pb_1()
            .gap_1()
            .child(
                div()
                    .flex_1()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.muted_foreground)
                    .child(tr!("detail.files")),
            )
            .child(switch(
                "detail-files-tree",
                tr!("detail.files_tree"),
                !list,
                Command::FilesAsTree,
            ))
            .child(switch(
                "detail-files-list",
                tr!("detail.files_list"),
                list,
                Command::FilesAsList,
            ))
            .into_any_element()
    }
}

/// Where a file is drawn: its group, the revision of its menu and the
/// marks of the review (PRD 03).
#[derive(Clone, Copy)]
struct Place<'a> {
    group: &'static str,
    rev: Option<ObjectId>,
    marks: Option<&'a ReviewMarks>,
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

impl RepoView {
    /// A subject in the graph (stories 46 and 47): emoji and marks; links
    /// are plain text there. If its row `matched`, what the finder found in
    /// the text shown is marked too (story 4).
    pub(super) fn subject_marked(&self, subject: &str, matched: bool, cx: &App) -> StyledText {
        let theme = cx.theme();
        let flat = flatten(&spans(subject, self.message_format()));
        let found_style = HighlightStyle {
            background_color: Some(theme.warning.opacity(0.45)),
            ..HighlightStyle::default()
        };
        let found: Vec<_> = self
            .found_in(matched, &flat.text)
            .into_iter()
            .map(|r| (r, found_style))
            .collect();
        let marks = flat.marks.into_iter().map(|(range, m)| {
            let mut style = HighlightStyle::default();
            if m.bold {
                style.font_weight = Some(FontWeight::BOLD);
            }
            if m.italic {
                style.font_style = Some(FontStyle::Italic);
            }
            if m.strike {
                style.strikethrough = Some(StrikethroughStyle {
                    thickness: px(1.),
                    color: None,
                });
            }
            if m.code {
                style.background_color = Some(theme.muted);
            }
            (range, style)
        });
        let highlights: Vec<_> = combine_highlights(marks, found).collect();
        StyledText::new(flat.text).with_highlights(highlights)
    }
}
