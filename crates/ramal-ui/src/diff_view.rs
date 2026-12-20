//! The diff view (PRD stories 32-36, ADR 0003): it takes the whole tab, with
//! the list of files on the left and every diff in one scroll on the right,
//! using GPUI Kit's `Diff`. Esc goes back to the graph.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui_kit::base::{Disableable as _, Selectable as _};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::diff::{
    Diff, DiffFile, DiffFileStatus, DiffHoverHighlight, DiffInlineUnit, DiffMode, DiffSide,
    DiffState,
};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use ramal_core::DiffReader;
use ramal_core::compare::Ends;
use ramal_git::{DifftoolTarget, ObjectId};

use crate::diff_options::{DiffPrefs, DifftoolButton, format_size, starts_collapsed};
use crate::file_view::FileTarget;
use crate::i18n::{error_text, tr};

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

/// What the diff view tells the view that opened it.
#[derive(Clone, Copy, Debug)]
pub enum DiffViewEvent {
    /// Esc or the back button.
    Close,
    /// The mode or the marking inside lines changed: the next diff opens
    /// the same way.
    Prefs(DiffPrefs),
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
            let files = p.files.clone();
            self.state.update(cx, |s, cx| {
                s.set_files(files, cx);
                s.set_files_collapsed(large, true, cx);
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
                let row = h_flex()
                    .id(SharedString::from(format!("diff-list:{path}")))
                    .test_support()
                    .gap_1()
                    .px_2()
                    .cursor_pointer()
                    .hover(|d| d.bg(theme.list_hover))
                    .child(div().w(px(12.)).text_color(colour).child(letter))
                    .child(div().flex_1().min_w_0().truncate().child(name))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let path = path.clone();
                        this.state.update(cx, |s, cx| s.scroll_to_file(&path, cx));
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
                    })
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
