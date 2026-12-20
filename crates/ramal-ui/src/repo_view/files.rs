//! The menu of a file (PRD 02, stories 39-42), in the detail of a commit, a
//! stash or the uncommitted changes, in a comparison and in the list of the
//! diff view. Its commands are in the table (ADR 0005): the right click
//! keeps the file and its revision, then the entries dispatch their action.

use gpui_kit::component::menu::PopupMenu;
use ramal_core::compare::absolute_path;

use super::actions::{Ask, short};
use super::*;
use crate::commands::{self, Command, FileFacts, RowMenu};
use crate::diff_view::FileMenu;
use crate::file_view::{FileTarget, FileView, FileViewEvent};

impl RepoView {
    /// A right click on a file: it becomes what the commands of files act
    /// on, and its menu comes from the table.
    pub(super) fn select_file_for_menu(
        view: &WeakEntity<RepoView>,
        target: FileTarget,
        menu: PopupMenu,
        cx: &mut App,
    ) -> PopupMenu {
        let Some(view) = view.upgrade() else {
            return menu;
        };
        view.update(cx, |v, _| v.file_target = Some(target));
        let v = view.read(cx);
        commands::row_menu(menu, RowMenu::File, &v.command_facts(), v.focus.clone())
    }

    /// The menu of the files of a diff view opened by this tab.
    pub(super) fn file_menu(cx: &mut Context<Self>) -> FileMenu {
        let view = cx.entity().downgrade();
        std::rc::Rc::new(move |target, menu, cx| {
            Self::select_file_for_menu(&view, target, menu, cx)
        })
    }

    /// What the table needs to know of the file whose menu opened last.
    pub(super) fn file_facts(&self) -> Option<FileFacts> {
        let t = self.file_target.as_ref()?;
        let root = self.session.as_ref()?.repo().root();
        Some(FileFacts {
            revision: t.rev.is_some(),
            in_revision: t.in_revision,
            in_worktree: absolute_path(root, &t.path).exists(),
        })
    }

    /// The file whose menu opened last, for tests.
    pub fn file_target(&self) -> Option<&FileTarget> {
        self.file_target.as_ref()
    }

    /// The view of a file in a revision, while it is open (story 42).
    pub fn file_view(&self) -> Option<&Entity<FileView>> {
        self.file_view.as_ref()
    }

    /// Runs a command of the file menu; Reset asks first (story 41).
    pub(super) fn file_command(
        &mut self,
        command: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Ask> {
        let t = self.file_target.clone()?;
        let root = self.session.as_ref()?.repo().root().to_path_buf();
        let path = absolute_path(&root, &t.path);
        match command {
            Command::ViewFileAtRevision => {
                // Viewing or opening a file reviews it (PRD 03, story 6).
                self.review_mark(&t.path, window, cx);
                self.view_file(&t, window, cx);
            }
            Command::DiffFileWithWorking => {
                let rev = t.rev?;
                let hash = rev.to_string();
                let title = tr!("file_menu.diff_title", path = t.path, commit = short(&hash));
                // Only the last viewed (PRD 03, story 6).
                self.review_viewed(&t.path, cx);
                let source = DiffSource::Working {
                    rev,
                    path: t.path.clone(),
                    title: title.to_string(),
                };
                self.show_diff(source, t.path, window, cx);
            }
            Command::OpenFile => {
                self.review_mark(&t.path, window, cx);
                cx.open_with_system(&path);
            }
            Command::MarkFileReviewed => self.review_mark(&t.path, window, cx),
            Command::MarkFileNotReviewed => self.review_unmark(&t.path, cx),
            Command::ShowFileInFolder => cx.reveal_path(&path),
            Command::ResetFile => {
                return Some(Ask::ResetFile {
                    source: t.rev?.to_string(),
                    path: t.path,
                });
            }
            Command::CopyFileRelativePath => {
                cx.write_to_clipboard(ClipboardItem::new_string(t.path));
            }
            Command::CopyFileAbsolutePath => {
                let text = path.to_string_lossy().into_owned();
                cx.write_to_clipboard(ClipboardItem::new_string(text));
            }
            _ => {}
        }
        None
    }

    /// Opens the file in its revision over the tab, or over the diff view
    /// it was asked from; Esc goes back there.
    fn view_file(&mut self, t: &FileTarget, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(rev), Some(session)) = (t.rev, &self.session) else {
            return;
        };
        let reader = session.diffs();
        let path = t.path.clone();
        let view = cx.new(|cx| FileView::new(reader, rev, path, window, cx));
        self._file_sub = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, e: &FileViewEvent, window, cx| match e {
                FileViewEvent::Close => {
                    this.file_view = None;
                    match &this.diff {
                        Some(d) => d.update(cx, |d, cx| d.focus(window, cx)),
                        None => window.focus(&this.focus, cx),
                    }
                    cx.notify();
                }
            },
        ));
        self.file_view = Some(view);
        cx.notify();
    }
}
