//! Looking for a newer Ramal and telling about it (PRD 05, stories 1-6, 11
//! and 15): once, a while after the window opens, and from "Check for
//! Updates". "Install and Restart" downloads it, closes Ramal as quitting
//! does and runs its installer (stories 7-10). Only in the copy of the NSIS
//! installer: without a checker there is no command, no preference and no
//! check.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::{Notification, NotificationType};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;
use ramal_core::update::install::{self, DownloadError, Installer, Launcher, NsisLauncher};
use ramal_core::update::{self, CheckError, Endpoint, Update};

use super::{Closing, Workspace};
use crate::commands::Command;
use crate::i18n::tr;
use crate::issue_linking::open_url;

/// How long after opening the window it looks: the tabs go first.
const STARTUP_DELAY: std::time::Duration = std::time::Duration::from_secs(5);

type Answer = Result<Option<Update>, CheckError>;

/// What looks for a newer version. It blocks, so it runs in the background;
/// the tests give one of their own.
#[derive(Clone)]
pub struct UpdateChecker(Arc<dyn Fn() -> Answer + Send + Sync>);

impl UpdateChecker {
    pub fn new(check: impl Fn() -> Answer + Send + Sync + 'static) -> Self {
        Self(Arc::new(check))
    }

    /// The releases of Ramal on GitHub.
    pub fn github() -> Self {
        Self::new(|| update::check(&Endpoint::github(), &update::current_version()))
    }
}

impl fmt::Debug for UpdateChecker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("UpdateChecker")
    }
}

/// Where a newer version is downloaded from and to, and what runs its
/// installer; the tests give their own.
#[derive(Clone, Debug)]
pub struct UpdateInstaller {
    endpoint: Endpoint,
    folder: PathBuf,
    launcher: Arc<dyn Launcher>,
}

impl UpdateInstaller {
    pub fn new(endpoint: Endpoint, folder: PathBuf, launcher: Arc<dyn Launcher>) -> Self {
        Self {
            endpoint,
            folder,
            launcher,
        }
    }

    /// The releases of Ramal on GitHub, to the folder of this copy. `None`
    /// when the system gives none.
    pub fn github() -> Option<Self> {
        let folder = ramal_core::paths::updates_dir()?;
        Some(Self::new(
            Endpoint::github(),
            folder,
            Arc::new(NsisLauncher),
        ))
    }
}

/// The updates of a window.
#[derive(Default)]
pub(super) struct Updates {
    /// `None` in the copy of the Store.
    checker: Option<UpdateChecker>,
    /// Without it, "Install and Restart" opens the page of the release.
    installer: Option<UpdateInstaller>,
    /// The newer version found, for "Install and Restart".
    found: Option<Update>,
    /// The check at startup, until someone asks for one.
    startup: Option<Task<()>>,
    /// The one asked for, while it runs.
    asked: Option<Task<()>>,
    /// The download, while it runs.
    download: Option<Download>,
    /// The installer, from the end of its download until it runs or the user
    /// says no: the question of closing may be open.
    ready: Option<Installer>,
}

struct Download {
    shown: Entity<DownloadProgress>,
    _task: Task<()>,
}

/// What the thread of a download tells.
enum DownloadEvent {
    Progress(u8),
    Done(Result<Installer, DownloadError>),
}

impl Updates {
    pub(super) fn new(checker: Option<UpdateChecker>, installer: Option<UpdateInstaller>) -> Self {
        Self {
            checker,
            installer,
            ..Self::default()
        }
    }

    /// Whether this copy updates itself.
    pub(super) fn enabled(&self) -> bool {
        self.checker.is_some()
    }
}

/// The note of a newer version: one, however many times it is found.
struct AvailableNote;

/// The note of the download.
struct DownloadNote;

/// What "Check for Updates" and "Install and Restart" answer.
struct AnswerNote;

impl Workspace {
    /// Whether this copy of Ramal looks for updates (story 15).
    pub(crate) fn updates_itself(&self) -> bool {
        self.updates.enabled()
    }

    /// Deletes what the last update left, once: after a while too, so that
    /// the installer that has just started this Ramal has ended.
    pub(super) fn clean_updates(&self, cx: &mut Context<Self>) {
        let Some(installer) = &self.updates.installer else {
            return;
        };
        let folder = installer.folder.clone();
        let executor = cx.background_executor().clone();
        cx.background_spawn(async move {
            executor.timer(STARTUP_DELAY).await;
            install::clean(&folder);
        })
        .detach();
    }

    /// Looks once, a while after the window opens; nothing is said unless
    /// there is a newer version (stories 1 and 5).
    pub(super) fn check_at_startup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(UpdateChecker(check)) = self.updates.checker.clone() else {
            return;
        };
        self.updates.startup = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(STARTUP_DELAY).await;
            // As the preference is now (story 11).
            let wanted = this.read_with(cx, |ws, _| ws.settings.check_for_updates);
            if !matches!(wanted, Ok(true)) {
                return;
            }
            let answer = cx.background_executor().spawn(async move { check() }).await;
            if let Ok(Some(update)) = answer {
                let _ = this.update_in(cx, |ws, window, cx| ws.show_update(update, window, cx));
            }
        }));
    }

    /// "Check for Updates": always answers (story 4).
    pub(super) fn check_for_updates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(UpdateChecker(check)) = self.updates.checker.clone() else {
            return;
        };
        if self.updates.asked.is_some() {
            return;
        }
        // The answer of this one is enough: the note does not come back
        // after "Later" (story 3).
        self.updates.startup = None;
        self.updates.asked = Some(cx.spawn_in(window, async move |this, cx| {
            let answer = cx.background_executor().spawn(async move { check() }).await;
            let _ = this.update_in(cx, |ws, window, cx| {
                ws.updates.asked = None;
                match answer {
                    Ok(Some(update)) => ws.show_update(update, window, cx),
                    Ok(None) => {
                        let latest = tr!("updates.latest", version = env!("CARGO_PKG_VERSION"));
                        say(NotificationType::Success, true, None, latest, window, cx);
                    }
                    Err(e) => {
                        let title = Some(tr!("updates.failed"));
                        say(
                            NotificationType::Error,
                            true,
                            title,
                            error_text(e),
                            window,
                            cx,
                        );
                    }
                }
            });
        }));
    }

    /// The note of a newer version, which stays until it is closed (stories
    /// 1-3).
    fn show_update(&mut self, update: Update, window: &mut Window, cx: &mut Context<Self>) {
        let title = tr!("updates.available", version = update.version);
        let message = tr!("updates.current", version = env!("CARGO_PKG_VERSION"));
        let notes = update.notes.clone();
        self.updates.found = Some(update);
        let ws = cx.weak_entity();
        let note = Notification::new()
            .id::<AvailableNote>()
            .autohide(false)
            .content(move |_, _, cx| {
                let (ws, notes) = (ws.clone(), notes.clone());
                let buttons = h_flex()
                    .flex_wrap()
                    .gap_2()
                    .pt_2()
                    .child(
                        Button::new("update-install")
                            .small()
                            .primary()
                            .label(tr!("updates.install"))
                            .on_click(move |_, window, cx| {
                                let _ = ws.update(cx, |ws, cx| {
                                    ws.command(Command::InstallUpdate, window, cx)
                                });
                            }),
                    )
                    .child(
                        Button::new("update-notes")
                            .small()
                            .label(tr!("updates.notes"))
                            .on_click(move |_, window, cx| open_url(&notes, window, cx)),
                    )
                    .child(
                        Button::new("update-later")
                            .small()
                            .ghost()
                            .label(tr!("updates.later"))
                            .on_click(cx.listener(|note, _, window, cx| note.dismiss(window, cx))),
                    );
                v_flex()
                    .text_sm()
                    .child(line("update-title", &title).font_semibold())
                    .child(line("update-message", &message))
                    .child(buttons)
                    .into_any_element()
            });
        window.push_notification(note, cx);
    }

    /// "Install and Restart" (story 7): downloads the installer, and goes on
    /// when it is there. Asked again meanwhile, it only shows the progress.
    /// The note of the version stays all along, for whoever says no.
    pub(super) fn install_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(update) = self.updates.found.clone() else {
            return;
        };
        let Some(UpdateInstaller {
            endpoint, folder, ..
        }) = self.updates.installer.clone()
        else {
            open_url(&update.notes, window, cx);
            return;
        };
        // The question of closing is open.
        if self.updates.ready.is_some() {
            return;
        }
        if let Some(download) = &self.updates.download {
            show_progress(download.shown.clone(), window, cx);
            return;
        }
        let shown = cx.new(|_| DownloadProgress {
            title: tr!("updates.downloading", version = update.version),
            percent: None,
        });
        // Why the last try failed no longer matters.
        window.remove_notification::<AnswerNote>(cx);
        show_progress(shown.clone(), window, cx);
        // A thread of its own: it may take minutes, and blocks.
        let (tx, rx) = async_channel::unbounded();
        std::thread::spawn(move || {
            let progress = tx.clone();
            let done = install::download(&endpoint, &update, &folder, &mut |percent| {
                let _ = progress.send_blocking(DownloadEvent::Progress(percent));
            });
            let _ = tx.send_blocking(DownloadEvent::Done(done));
        });
        let progress = shown.clone();
        let task = cx.spawn_in(window, async move |this, cx| {
            let done = loop {
                match rx.recv().await {
                    Ok(DownloadEvent::Progress(percent)) => progress.update(cx, |p, cx| {
                        p.percent = Some(percent);
                        cx.notify();
                    }),
                    Ok(DownloadEvent::Done(done)) => break done,
                    Err(e) => break Err(DownloadError::File(e.to_string())),
                }
            };
            let _ = this.update_in(cx, |ws, window, cx| ws.downloaded(done, window, cx));
        });
        self.updates.download = Some(Download { shown, _task: task });
    }

    /// The end of a download: closes Ramal, asking first if it must, and
    /// installs (story 8).
    fn downloaded(
        &mut self,
        done: Result<Installer, DownloadError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.updates.download = None;
        window.remove_notification::<DownloadNote>(cx);
        match done {
            Ok(installer) => {
                self.updates.ready = Some(installer);
                if self.close_window(Closing::Install, window, cx) {
                    self.run_installer(window, cx);
                }
            }
            Err(e) => install_failed(download_error_text(e), window, cx),
        }
    }

    /// The user does not want to close: nothing runs.
    pub(super) fn keep_open(&mut self) {
        self.updates.ready = None;
    }

    /// The last step before quitting: the state is saved, for the Ramal that
    /// the installer opens, and the installer runs. If it cannot, Ramal goes
    /// on and says so.
    pub(super) fn run_installer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(ready), Some(installer)) = (self.updates.ready.take(), &self.updates.installer)
        else {
            return;
        };
        let launcher = installer.launcher.clone();
        self.save();
        match launcher.launch(&ready) {
            Ok(()) => {
                // Until the process ends: nobody cleans it nor runs it again.
                self.updates.ready = Some(ready);
                cx.quit();
            }
            Err(e) => {
                // The next close asks again.
                self.closing = false;
                let why = tr!("updates.error.launch", error = e);
                install_failed(why, window, cx);
            }
        }
    }
}

/// The content of the note of a download, which draws itself again as it
/// goes on.
struct DownloadProgress {
    title: SharedString,
    /// `None` until the server says the size.
    percent: Option<u8>,
}

impl Render for DownloadProgress {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let percent = self.percent.map(|n| SharedString::from(format!("{n} %")));
        v_flex()
            .text_sm()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .child(line("update-download", &self.title).font_semibold())
                    .children(percent.map(|p| line("update-percent", &p))),
            )
            .child(
                Progress::new("update-progress")
                    .loading(self.percent.is_none())
                    .value(f32::from(self.percent.unwrap_or(0))),
            )
    }
}

/// Shows the note of a download, also after closing it, which does not stop
/// the download.
fn show_progress(shown: Entity<DownloadProgress>, window: &mut Window, cx: &mut App) {
    let note = Notification::new()
        .id::<DownloadNote>()
        .autohide(false)
        .content(move |_, _, _| shown.clone().into_any_element());
    window.push_notification(note, cx);
}

/// It stays until closed: the user may have gone while it downloaded.
fn install_failed(why: SharedString, window: &mut Window, cx: &mut App) {
    let title = Some(tr!("updates.install_failed"));
    say(NotificationType::Error, false, title, why, window, cx);
}

/// A text of a note that the tests, and who listens to the screen, can read.
fn line(id: &'static str, text: &SharedString) -> impl IntoElement + Styled + use<> {
    div()
        .id(id)
        .test_support()
        .aria_label(text.clone())
        .child(text.clone())
}

/// A note with an answer, one at a time.
fn say(
    kind: NotificationType,
    autohide: bool,
    title: Option<SharedString>,
    message: SharedString,
    window: &mut Window,
    cx: &mut App,
) {
    let note = Notification::new()
        .with_type(kind)
        .id::<AnswerNote>()
        .autohide(autohide)
        .content(move |_, _, _| {
            let title = title.as_ref();
            v_flex()
                .text_sm()
                .children(title.map(|t| line("update-answer-title", t).font_semibold()))
                .child(line("update-answer", &message))
                .into_any_element()
        });
    window.push_notification(note, cx);
}

/// Why there is no answer, in one line.
fn error_text(e: CheckError) -> SharedString {
    match e {
        CheckError::Connection => tr!("updates.error.connection"),
        CheckError::Timeout => tr!("updates.error.timeout"),
        CheckError::Http(code) => tr!("updates.error.http", code = code),
        CheckError::Manifest => tr!("updates.error.manifest"),
        CheckError::Signature => tr!("updates.error.signature"),
    }
}

/// Why there is no installer, in one line.
fn download_error_text(e: DownloadError) -> SharedString {
    match e {
        DownloadError::Network(e) => error_text(e),
        DownloadError::TooLarge => tr!("updates.error.too_large"),
        DownloadError::Signature => tr!("updates.error.not_signed"),
        DownloadError::Busy => tr!("updates.error.busy"),
        DownloadError::File(e) => tr!("updates.error.file", error = e),
    }
}
