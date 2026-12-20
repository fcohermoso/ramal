//! A file as it is in a revision (PRD 02, story 42): a read-only view that
//! takes the tab, with GPUI Kit's code editor (highlighting and line
//! numbers). A binary file and one over 5 MB only say so. Esc goes back.
//! Also what the menu of a file acts on (story 39).

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use ramal_core::DiffReader;
use ramal_core::compare::{FILE_LIMIT, FileAt};
use ramal_git::ObjectId;

use crate::diff_options::format_size;
use crate::i18n::{error_text, tr};

/// The file whose menu opened (PRD 02, stories 39-41), in the revision of
/// where it opened (story 40): a commit, the tree of a stash (or its
/// untracked files), or the new side of a comparison. `None` for the
/// uncommitted changes, which have no revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileTarget {
    /// Relative to the repo, with `/`; the new one of a rename.
    pub path: String,
    pub rev: Option<ObjectId>,
    /// The revision has the file: it was not deleted there.
    pub in_revision: bool,
}

/// What the file view tells the view that opened it.
#[derive(Clone, Copy, Debug)]
pub enum FileViewEvent {
    /// Esc or the back button.
    Close,
}

enum Content {
    Loading,
    Text(Entity<EditorState>),
    Binary(u64),
    TooLarge(u64),
    Failed(String),
}

pub struct FileView {
    path: String,
    rev: ObjectId,
    content: Content,
    focus: FocusHandle,
    _load: Task<()>,
}

impl EventEmitter<FileViewEvent> for FileView {}

impl FileView {
    /// Starts reading `path` as it is in `rev`.
    pub(crate) fn new(
        reader: DiffReader,
        rev: ObjectId,
        path: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let read = {
            let path = path.clone();
            cx.background_spawn(async move { reader.file_at(rev, &path, FILE_LIMIT) })
        };
        let language = language_token(&path);
        let load = cx.spawn_in(window, async move |this, cx| {
            let file = read.await;
            let _ = this.update_in(cx, |v, window, cx| {
                v.content = match file {
                    Ok(FileAt::Text(text)) => Content::Text(cx.new(|cx| {
                        EditorState::new(window, cx)
                            .language(language)
                            .default_value(text)
                    })),
                    Ok(FileAt::Binary(size)) => Content::Binary(size),
                    Ok(FileAt::TooLarge(size)) => Content::TooLarge(size),
                    Err(e) => Content::Failed(error_text(&e)),
                };
                cx.notify();
            });
        });
        Self {
            path,
            rev,
            content: Content::Loading,
            focus,
            _load: load,
        }
    }

    /// The text shown, once read; `None` for a binary or large file.
    pub fn text(&self, cx: &App) -> Option<String> {
        match &self.content {
            Content::Text(state) => Some(state.read(cx).value().to_string()),
            _ => None,
        }
    }

    /// The file has been read, or found binary or too large.
    pub fn loaded(&self) -> bool {
        !matches!(self.content, Content::Loading)
    }

    fn title(&self) -> SharedString {
        let rev = self.rev.to_string();
        tr!("file_view.title", path = self.path, commit = &rev[..8])
    }
}

/// What the editor highlights a file by: its extension, or its whole name
/// (`Makefile`); syntect knows languages by both.
pub fn language_token(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => ext.to_lowercase(),
        _ => name.to_string(),
    }
}

impl Render for FileView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let note = |id: &'static str, text: SharedString| {
            div()
                .id(id)
                .test_support()
                .p_4()
                .text_color(theme.muted_foreground)
                .child(text)
                .into_any_element()
        };
        let body = match &self.content {
            Content::Loading => note("file-loading", tr!("common.loading")),
            Content::Text(state) => div()
                .id("file-text")
                .test_support()
                .size_full()
                .child(Editor::new(state).readonly(true).bordered(false).h_full())
                .into_any_element(),
            Content::Binary(size) => note(
                "file-binary",
                tr!("file_view.binary", size = format_size(*size)),
            ),
            Content::TooLarge(size) => note(
                "file-too-large",
                tr!("file_view.too_large", size = format_size(*size)),
            ),
            Content::Failed(e) => div()
                .id("file-error")
                .test_support()
                .p_4()
                .text_color(theme.danger)
                .child(e.clone())
                .into_any_element(),
        };
        v_flex()
            .id("file-view")
            .test_support()
            .track_focus(&self.focus)
            .size_full()
            .on_key_down(cx.listener(|_, e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" {
                    cx.emit(FileViewEvent::Close);
                    cx.stop_propagation();
                }
            }))
            .child(
                h_flex()
                    .flex_none()
                    .gap_1()
                    .px_2()
                    .py_1()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        Button::new("file-back")
                            .xsmall()
                            .ghost()
                            .label(tr!("diff.back"))
                            .tooltip(tr!("diff.back_hint"))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(FileViewEvent::Close))),
                    )
                    .child(
                        div()
                            .id("file-title")
                            .test_support()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.title()),
                    ),
            )
            .child(div().flex_1().min_h_0().child(body))
    }
}
