//! The diff view (PRD stories 32-36, ADR 0003): it takes the whole tab, with
//! the list of files on the left and every diff in one scroll on the right,
//! using GPUI Kit's `Diff`. Esc goes back to the graph.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui_kit::base::{Disableable as _, Selectable as _};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::diff::{
    Diff, DiffFile, DiffFileStatus, DiffHoverHighlight, DiffInlineUnit, DiffMode, DiffSide,
    DiffState,
};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ramal_core::DiffReader;
use ramal_core::compare::Ends;
use ramal_git::{DifftoolTarget, ObjectId};

use crate::diff_options::{DiffPrefs, DifftoolButton, format_size, starts_collapsed};
use crate::file_view::FileTarget;
use crate::i18n::{error_text, format_number, tr};

/// What the diff view compares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffSource {
    /// A commit against its first parent.
    Commit {
        id: ObjectId,
        parent: Option<ObjectId>,
        /// Short hash and subject, for the toolbar.
        title: String,
    },
    /// A stash against its base, and the untracked files it keeps (its
    /// third parent) as added (PRD 01, story 39).
    Stash {
        id: ObjectId,
        base: Option<ObjectId>,
        untracked: Option<ObjectId>,
        /// `stash@{n}` and the message, for the toolbar.
        title: String,
    },
    /// The uncommitted changes against HEAD, untracked files as added.
    Uncommitted,
    /// A comparison (PRD 02, stories 35-38): from commit `from` to commit
    /// `to`, tree against tree, or to the working tree when `to` is `None`.
    Compare {
        from: ObjectId,
        to: Option<ObjectId>,
        /// "a1b2c3d4 → e5f6a7b8", for the toolbar.
        title: String,
    },
    /// One file from `rev` to the working tree ("Diff with Working File",
    /// story 39).
    Working {
        rev: ObjectId,
        path: String,
        title: String,
    },
}

impl DiffSource {
    fn title(&self) -> SharedString {
        match self {
            DiffSource::Commit { title, .. }
            | DiffSource::Stash { title, .. }
            | DiffSource::Compare { title, .. }
            | DiffSource::Working { title, .. } => title.clone().into(),
            DiffSource::Uncommitted => tr!("common.uncommitted"),
        }
    }

    /// The file `path` of this diff as its menu acts on it (story 40): in
    /// the revision of the new side, if it is not the working tree. An
    /// untracked file of a stash is in its third parent.
    fn file_target(&self, path: &str, deleted: bool, untracked: bool) -> FileTarget {
        let rev = match self {
            DiffSource::Commit { id, .. } => Some(*id),
            DiffSource::Stash { untracked: u, .. } if untracked => *u,
            DiffSource::Stash { id, .. } => Some(*id),
            DiffSource::Compare { to, .. } if !untracked => *to,
            DiffSource::Compare { .. } | DiffSource::Uncommitted | DiffSource::Working { .. } => {
                None
            }
        };
        FileTarget {
            path: path.to_string(),
            rev,
            in_revision: !deleted,
        }
    }

    fn difftool_target(&self) -> DifftoolTarget {
        match self {
            DiffSource::Commit { id, parent, .. } => DifftoolTarget::Commit {
                id: *id,
                parent: *parent,
            },
            DiffSource::Stash { id, base, .. } => DifftoolTarget::Commit {
                id: *id,
                parent: *base,
            },
            DiffSource::Uncommitted => DifftoolTarget::Uncommitted,
            DiffSource::Compare {
                from, to: Some(to), ..
            } => DifftoolTarget::Commit {
                id: *to,
                parent: Some(*from),
            },
            DiffSource::Compare { from, to: None, .. } => DifftoolTarget::Working { base: *from },
            DiffSource::Working { rev, .. } => DifftoolTarget::Working { base: *rev },
        }
    }
}

/// Fills the menu of a file of the list (PRD 02, story 39): the view that
/// opened the diff selects the file and offers the commands of files.
pub(crate) type FileMenu = std::rc::Rc<dyn Fn(FileTarget, PopupMenu, &mut App) -> PopupMenu>;

/// What the diff view shows of the code review (PRD 03, stories 1, 2, 7
/// and 9). The tab owns the review and gives the view this snapshot after
/// each change; the view tells the tab what the user did with
/// [`DiffViewEvent`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum DiffReview {
    /// Nothing to review: the uncommitted changes, a file against the
    /// working tree, a comparison with them, or no files.
    #[default]
    None,
    /// "Start Review".
    Startable,
    Active(ReviewShown),
}

/// A review under way, as the diff view shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewShown {
    /// "n of m".
    pub done: usize,
    pub total: usize,
    /// Each file of the review, by the path shown, and whether it is
    /// reviewed. A file of the diff not in it has no box.
    pub files: Arc<HashMap<String, bool>>,
    /// The file selected in the list, with the eye: the last viewed.
    pub last_viewed: Option<String>,
}

impl ReviewShown {
    fn pending(&self, path: &str) -> bool {
        self.files.get(path) == Some(&false)
    }
}

/// What the diff view tells the view that opened it.
#[derive(Clone, Debug)]
pub enum DiffViewEvent {
    /// Esc or the back button.
    Close,
    /// The mode or the marking inside lines changed: the next diff opens
    /// the same way.
    Prefs(DiffPrefs),
    /// "Start Review" or "End" in the toolbar (PRD 03, stories 1 and 3).
    StartReview,
    EndReview,
    /// A file of the list clicked: it is reviewed (story 6).
    ReviewClicked(String),
    /// The box "Reviewed" of a file ticked or not; the view has already
    /// folded or unfolded it (story 7).
    ReviewChecked(String, bool),
}

struct Patch {
    files: Vec<DiffFile>,
    untracked: Arc<HashSet<String>>,
    /// Untracked files too large to read with the rest, by size; each has
    /// an "Open large diff" button.
    large: Arc<HashMap<String, u64>>,
    tool: Option<Arc<str>>,
}

pub struct DiffView {
    source: DiffSource,
    reader: DiffReader,
    state: Entity<DiffState>,
    prefs: DiffPrefs,
    patch: Option<Result<Patch, String>>,
    focus: FocusHandle,
    _load: Task<()>,
    /// Large files being read, or why they could not be.
    large_reads: HashMap<String, Option<String>>,
    _large_tasks: Vec<Task<()>>,
    file_menu: Option<FileMenu>,
    /// The code review shown (PRD 03).
    review: DiffReview,
}

impl EventEmitter<DiffViewEvent> for DiffView {}

impl DiffView {
    /// Starts reading the patch of `source`; once parsed, `file` is
    /// scrolled into view.
    pub(crate) fn new(
        source: DiffSource,
        reader: DiffReader,
        file: String,
        prefs: DiffPrefs,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let state = cx.new(|cx| {
            DiffState::new(Vec::<DiffFile>::new(), cx)
                .with_mode(prefs.mode)
                .with_inline_unit(prefs.inline)
        });
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let read = {
            let (reader, source) = (reader.clone(), source.clone());
            cx.background_spawn(async move { read_patch(&reader, &source) })
        };
        let load = cx.spawn(async move |this, cx| {
            let patch = read.await;
            let _ = this.update(cx, |v, cx| v.set_patch(patch, &file, cx));
        });
        Self {
            source,
            reader,
            state,
            prefs,
            patch: None,
            focus,
            _load: load,
            large_reads: HashMap::new(),
            _large_tasks: Vec::new(),
            file_menu: None,
            review: DiffReview::None,
        }
    }

    /// Gives it the focus back, for Esc.
    pub(crate) fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    /// The menu of each file of the list (PRD 02, story 39).
    pub(crate) fn with_file_menu(mut self, menu: FileMenu) -> Self {
        self.file_menu = Some(menu);
        self
    }

    fn set_patch(&mut self, patch: Result<Patch, String>, file: &str, cx: &mut Context<Self>) {
        if let Ok(p) = &patch {
            let large: Vec<SharedString> = p
                .files
                .iter()
                .filter(|f| starts_collapsed(f.additions(), f.deletions()))
                .map(|f| f.path().clone())
                .collect();
            // The reviewed ones start folded, except the one it opens on,
            // which a click has just reviewed (PRD 03, story 7).
            let reviewed: Vec<SharedString> = match &self.review {
                DiffReview::Active(r) => p
                    .files
                    .iter()
                    .map(|f| f.path().clone())
                    .filter(|f| f.as_ref() != file && r.files.get(f.as_ref()) == Some(&true))
                    .collect(),
                _ => Vec::new(),
            };
            let files = p.files.clone();
            self.state.update(cx, |s, cx| {
                s.set_files(files, cx);
                s.set_files_collapsed(large, true, cx);
                s.set_files_collapsed(reviewed, true, cx);
                s.scroll_to_file(file, cx);
            });
        }
        self.patch = Some(patch);
        cx.notify();
    }

    /// "Open large diff": reads the whole untracked file and puts it in
    /// place of the empty one.
    fn open_large(&mut self, path: String, cx: &mut Context<Self>) {
        if self.large_reads.get(&path).is_some_and(Option::is_none) {
            return;
        }
        self.large_reads.insert(path.clone(), None);
        let reader = self.reader.clone();
        let read = {
            let path = path.clone();
            cx.background_spawn(async move {
                let text = reader.untracked_file(&path).map_err(|e| e.to_string())?;
                let file = DiffFile::parse(&text)
                    .map_err(|e| e.to_string())?
                    .into_iter()
                    .next()
                    .ok_or_else(|| tr!("diff.patch_empty").to_string())?;
                Ok::<_, String>(file)
            })
        };
        self._large_tasks.push(cx.spawn(async move |this, cx| {
            let file = read.await;
            let _ = this.update(cx, |v, cx| v.large_read(path, file, cx));
        }));
        cx.notify();
    }

    fn large_read(&mut self, path: String, file: Result<DiffFile, String>, cx: &mut Context<Self>) {
        let Some(Ok(p)) = &mut self.patch else { return };
        let file = match file {
            Ok(f) => f,
            Err(e) => {
                self.large_reads.insert(path, Some(e));
                cx.notify();
                return;
            }
        };
        self.large_reads.remove(&path);
        if let Some(slot) = p.files.iter_mut().find(|f| f.path().as_ref() == path) {
            *slot = file;
        }
        let mut large = (*p.large).clone();
        large.remove(&path);
        p.large = Arc::new(large);
        let files = p.files.clone();
        self.state.update(cx, |s, cx| {
            s.set_files(files, cx);
            s.set_file_collapsed(&path, false, cx);
            s.scroll_to_file(&path, cx);
        });
        cx.notify();
    }

    /// Lines added to a file, as shown.
    pub fn additions(&self, path: &str, cx: &App) -> Option<usize> {
        self.state
            .read(cx)
            .files()
            .iter()
            .find(|f| f.path().as_ref() == path)
            .map(|f| f.additions())
    }

    /// The patch is read and parsed.
    pub fn loaded(&self) -> bool {
        matches!(self.patch, Some(Ok(_)))
    }

    /// The file of the first line in view.
    pub fn top_file(&self, cx: &App) -> Option<String> {
        let s = self.state.read(cx);
        s.top_visible_line(DiffSide::Modified)
            .or_else(|| s.top_visible_line(DiffSide::Original))
            .map(|p| p.path().to_string())
    }

    pub fn mode(&self, cx: &App) -> DiffMode {
        self.state.read(cx).mode()
    }

    pub fn is_collapsed(&self, path: &str, cx: &App) -> bool {
        self.state.read(cx).is_file_collapsed(path)
    }

    /// What it shows of the code review (PRD 03).
    pub fn review(&self) -> &DiffReview {
        &self.review
    }

    /// The tab gives it the review after each change.
    pub(crate) fn set_review(&mut self, review: DiffReview, cx: &mut Context<Self>) {
        if self.review != review {
            self.review = review;
            cx.notify();
        }
    }

    /// The files of the diff, in its order; none until the patch is read.
    pub(crate) fn file_paths(&self) -> Vec<String> {
        match &self.patch {
            Some(Ok(p)) => p.files.iter().map(|f| f.path().to_string()).collect(),
            _ => Vec::new(),
        }
    }

    /// Brings `path` to the top, without marking it (PRD 03, story 10).
    pub(crate) fn scroll_to(&mut self, path: &str, cx: &mut Context<Self>) {
        self.state.update(cx, |s, cx| s.scroll_to_file(path, cx));
    }

    /// Folds `path`, or unfolds it (PRD 03, stories 7 and 10).
    pub(crate) fn set_collapsed(&mut self, path: &str, collapsed: bool, cx: &mut Context<Self>) {
        self.state
            .update(cx, |s, cx| s.set_file_collapsed(path, collapsed, cx));
    }

    /// The box "Reviewed" of `path` (story 7): ticking it folds the file,
    /// unticking it unfolds it, and the tab marks it.
    fn check_reviewed(&mut self, path: String, reviewed: bool, cx: &mut Context<Self>) {
        self.set_collapsed(&path, reviewed, cx);
        cx.emit(DiffViewEvent::ReviewChecked(path, reviewed));
    }

    fn set_prefs(&mut self, prefs: DiffPrefs, cx: &mut Context<Self>) {
        self.prefs = prefs;
        self.state.update(cx, |s, cx| {
            s.set_mode(prefs.mode, cx);
            s.set_inline_unit(prefs.inline, cx);
        });
        cx.emit(DiffViewEvent::Prefs(prefs));
        cx.notify();
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let review = self.render_review_bar(cx);
        let prefs = self.prefs;
        let mode = |id: &'static str, label: SharedString, m: DiffMode| {
            Button::new(id)
                .xsmall()
                .ghost()
                .label(label)
                .selected(prefs.mode == m)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_prefs(DiffPrefs { mode: m, ..prefs }, cx)
                }))
        };
        let inline = |id: &'static str, label: SharedString, u: Option<DiffInlineUnit>| {
            Button::new(id)
                .xsmall()
                .ghost()
                .label(label)
                .selected(prefs.inline == u)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_prefs(DiffPrefs { inline: u, ..prefs }, cx)
                }))
        };
        h_flex()
            .flex_none()
            .gap_1()
            .px_2()
            .py_1()
            .border_b_1()
            .border_color(theme.border)
            .child(
                Button::new("diff-back")
                    .xsmall()
                    .ghost()
                    .label(tr!("diff.back"))
                    .tooltip(tr!("diff.back_hint"))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DiffViewEvent::Close))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.source.title()),
            )
            .children(review)
            .child(mode("diff-mode-split", tr!("diff.split"), DiffMode::Split))
            .child(mode(
                "diff-mode-unified",
                tr!("diff.unified"),
                DiffMode::Unified,
            ))
            .child(div().w(px(12.)))
            .child(inline(
                "diff-inline-words",
                tr!("diff.words"),
                Some(DiffInlineUnit::Word),
            ))
            .child(inline(
                "diff-inline-chars",
                tr!("diff.characters"),
                Some(DiffInlineUnit::Character),
            ))
            .child(inline("diff-inline-lines", tr!("diff.lines"), None))
            .into_any_element()
    }

    /// "Start Review", or "Review: n of m · End", in the toolbar (PRD 03,
    /// stories 1-3), as over the files of the detail.
    fn render_review_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = cx.theme().clone();
        let bar = h_flex()
            .id("diff-review")
            .test_support()
            .flex_none()
            .gap_2()
            .pr_3();
        match &self.review {
            DiffReview::None => None,
            DiffReview::Startable => Some(
                bar.child(
                    Button::new("diff-review-start")
                        .xsmall()
                        .outline()
                        .label(tr!("review.start"))
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(DiffViewEvent::StartReview))),
                )
                .into_any_element(),
            ),
            DiffReview::Active(r) => Some(
                bar.child(
                    div()
                        .id("diff-review-progress")
                        .test_support()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr!(
                            "review.progress",
                            done = format_number(r.done),
                            total = format_number(r.total)
                        )),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("·"),
                )
                .child(
                    Button::new("diff-review-end")
                        .xsmall()
                        .ghost()
                        .label(tr!("review.end"))
                        .tooltip(tr!("review.end_hint"))
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(DiffViewEvent::EndReview))),
                )
                .into_any_element(),
            ),
        }
    }

    fn render_file_list(&self, p: &Patch, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let files = &p.files;
        v_flex()
            .id("diff-files")
            .flex_none()
            .w(px(260.))
            .h_full()
            .overflow_y_scroll()
            .py_1()
            .text_sm()
            .border_r_1()
            .border_color(theme.border)
            .children(files.iter().map(|f| {
                let path = f.path().clone();
                let (letter, colour) = match f.status() {
                    DiffFileStatus::Added => ("A", theme.success),
                    DiffFileStatus::Deleted => ("D", theme.danger),
                    DiffFileStatus::Renamed | DiffFileStatus::Copied => ("R", theme.info),
                    _ => ("M", theme.warning),
                };
                let name = path.rsplit('/').next().unwrap_or(&path).to_string();
                let target = self.source.file_target(
                    &path,
                    f.status() == DiffFileStatus::Deleted,
                    p.untracked.contains(path.as_ref()),
                );
                let menu = self.file_menu.clone();
                // The pending ones in bold, and the eye on the last viewed,
                // which is the one selected (PRD 03, stories 2, 9 and 10).
                let (pending, viewed, in_review) = match &self.review {
                    DiffReview::Active(r) => (
                        r.pending(&path),
                        r.last_viewed.as_deref() == Some(path.as_ref()),
                        r.files.contains_key(path.as_ref()),
                    ),
                    _ => (false, false, false),
                };
                let eye = viewed.then(|| {
                    div()
                        .id(SharedString::from(format!("diff-viewed:{path}")))
                        .test_support()
                        .flex_none()
                        .pl_1()
                        .text_color(theme.muted_foreground)
                        .child(Icon::new(IconName::Eye).xsmall())
                        .tooltip(|window, cx| {
                            Tooltip::new(tr!("review.last_viewed")).build(window, cx)
                        })
                });
                let row = h_flex()
                    .id(SharedString::from(format!("diff-list:{path}")))
                    .test_support()
                    .gap_1()
                    .px_2()
                    .cursor_pointer()
                    .when(viewed, |d| d.bg(theme.list_active))
                    .hover(|d| d.bg(theme.list_hover))
                    .child(div().w(px(12.)).text_color(colour).child(letter))
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .when(pending, |d| d.font_weight(FontWeight::BOLD))
                                    .child(name),
                            )
                            .children(eye),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let path = path.clone();
                        this.state.update(cx, |s, cx| s.scroll_to_file(&path, cx));
                        // A click reviews it (PRD 03, story 6).
                        if in_review {
                            cx.emit(DiffViewEvent::ReviewClicked(path.to_string()));
                        }
                    }));
                match menu {
                    Some(menu) => row
                        .context_menu(move |m, _, cx| menu(target.clone(), m, cx))
                        .into_any_element(),
                    None => row.into_any_element(),
                }
            }))
            .into_any_element()
    }

    fn render_diff(&self, p: &Patch, cx: &mut Context<Self>) -> impl IntoElement {
        let (reader, target) = (self.reader.clone(), self.source.difftool_target());
        let (tool, untracked) = (p.tool.clone(), p.untracked.clone());
        let (large, reads) = (p.large.clone(), Arc::new(self.large_reads.clone()));
        let (this, theme) = (cx.entity().downgrade(), cx.theme().clone());
        let review_view = this.clone();
        let reviewed = match &self.review {
            DiffReview::Active(r) => Some(r.files.clone()),
            _ => None,
        };
        Diff::new(&self.state)
            .syntax_highlight(true)
            .hover_highlight(DiffHoverHighlight::Line)
            .notice(move |file, _, _| {
                let path = file.path().to_string();
                let size = *large.get(&path)?;
                let this = this.clone();
                let (status, reading) = match reads.get(&path) {
                    None => (tr!("diff.large", size = format_size(size)), false),
                    Some(None) => (tr!("common.loading"), true),
                    Some(Some(e)) => (tr!("diff.file_failed", error = e), false),
                };
                Some(
                    h_flex()
                        .gap_2()
                        .p_2()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(status)
                        .child(
                            Button::new(SharedString::from(format!("diff-large:{path}")))
                                .xsmall()
                                .label(tr!("diff.open_large"))
                                .disabled(reading)
                                .on_click(move |_, _, cx| {
                                    let path = path.clone();
                                    let _ = this.update(cx, |v, cx| v.open_large(path, cx));
                                }),
                        ),
                )
            })
            .render_header_suffix(move |file, _, _| {
                let path = file.path().to_string();
                let b = DifftoolButton::new(tool.as_deref(), untracked.contains(&path));
                let reader = reader.clone();
                // The box "Reviewed" (PRD 03, story 7). The header is drawn
                // twice, in its row and pinned on top, and cannot read the
                // state of the diff: the review comes captured.
                let check = reviewed.as_ref().and_then(|r| {
                    let checked = *r.get(&path)?;
                    let (this, path) = (review_view.clone(), path.clone());
                    Some(
                        div()
                            .id(SharedString::from(format!("reviewed:{path}")))
                            .test_support()
                            .child(
                                Checkbox::new(SharedString::from(format!("reviewed-box:{path}")))
                                    .checked(checked)
                                    .label(tr!("review.reviewed"))
                                    .on_click(move |checked, _, cx| {
                                        let (path, checked) = (path.clone(), *checked);
                                        let _ = this.update(cx, |v, cx| {
                                            v.check_reviewed(path, checked, cx)
                                        });
                                    }),
                            ),
                    )
                });
                h_flex().gap_2().children(check).child(
                    Button::new(SharedString::from(format!("difftool:{path}")))
                        .xsmall()
                        .ghost()
                        .label(b.label)
                        .disabled(!b.enabled)
                        .tooltip(b.hint)
                        .on_click(move |_, _, _| {
                            // A tool that fails to start shows nothing; git
                            // reports nothing either for a tool that exits.
                            let _ = reader.open_difftool(target, &path);
                        }),
                )
            })
            .size_full()
    }
}

/// Reads and parses the patch, off the main thread.
fn read_patch(reader: &DiffReader, source: &DiffSource) -> Result<Patch, String> {
    let (text, untracked, large) = match source {
        DiffSource::Commit { id, .. } => (
            reader.commit(*id).map_err(|e| error_text(&e))?,
            vec![],
            vec![],
        ),
        DiffSource::Uncommitted => {
            let p = reader.uncommitted().map_err(|e| error_text(&e))?;
            (p.text, p.untracked, p.large)
        }
        DiffSource::Stash { id, untracked, .. } => {
            let p = reader.stash(*id, *untracked).map_err(|e| error_text(&e))?;
            (p.text, p.untracked, p.large)
        }
        DiffSource::Compare { from, to, .. } => {
            let ends = Ends {
                from: *from,
                to: *to,
            };
            let p = reader.compare(ends).map_err(|e| error_text(&e))?;
            (p.text, p.untracked, p.large)
        }
        DiffSource::Working { rev, path, .. } => (
            reader
                .working_file(*rev, path)
                .map_err(|e| error_text(&e))?,
            vec![],
            vec![],
        ),
    };
    let files =
        DiffFile::parse(&text).map_err(|e| tr!("diff.patch_failed", error = e).to_string())?;
    Ok(Patch {
        files,
        untracked: Arc::new(untracked.into_iter().collect()),
        large: Arc::new(large.into_iter().collect()),
        tool: reader.difftool().ok().flatten().map(Arc::from),
    })
}

impl Render for DiffView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let toolbar = self.render_toolbar(cx);
        let body: AnyElement = match &self.patch {
            None => div()
                .p_4()
                .text_color(theme.muted_foreground)
                .child(tr!("common.loading"))
                .into_any_element(),
            Some(Err(e)) => div()
                .id("diff-error")
                .test_support()
                .p_4()
                .text_color(theme.danger)
                .child(e.clone())
                .into_any_element(),
            Some(Ok(p)) => h_flex()
                .flex_1()
                .min_h_0()
                .size_full()
                .child(self.render_file_list(p, cx))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .child(self.render_diff(p, cx)),
                )
                .into_any_element(),
        };
        v_flex()
            .id("diff-view")
            .test_support()
            .key_context(crate::menus::DIFF)
            .track_focus(&self.focus)
            .size_full()
            .on_key_down(cx.listener(|_, e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" {
                    cx.emit(DiffViewEvent::Close);
                    cx.stop_propagation();
                }
            }))
            .child(toolbar)
            .child(div().flex_1().min_h_0().child(body))
    }
}
