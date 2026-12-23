//! Looking for a newer Ramal and telling about it (PRD 05, stories 1-6, 11
//! and 15): once, a while after the window opens, and from "Check for
//! Updates". Only in the copy of the NSIS installer: without a checker there
//! is no command, no preference and no check.

use std::fmt;
use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::{Notification, NotificationType};
use gpui_kit::component::{Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;
use ramal_core::update::{self, CheckError, Endpoint, Update};

use super::Workspace;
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

/// The updates of a window.
#[derive(Default)]
pub(super) struct Updates {
    /// `None` in the copy of the Store.
    checker: Option<UpdateChecker>,
    /// The newer version found, for "Install and Restart".
    found: Option<Update>,
    /// The check at startup, until someone asks for one.
    startup: Option<Task<()>>,
    /// The one asked for, while it runs.
    asked: Option<Task<()>>,
}

impl Updates {
    pub(super) fn new(checker: Option<UpdateChecker>) -> Self {
        Self {
            checker,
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

/// What "Check for Updates" and "Install and Restart" answer.
struct AnswerNote;

impl Workspace {
    /// Whether this copy of Ramal looks for updates (story 15).
    pub(crate) fn updates_itself(&self) -> bool {
        self.updates.enabled()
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
                        say(NotificationType::Success, None, latest, window, cx);
                    }
                    Err(e) => {
                        let title = Some(tr!("updates.failed"));
                        say(NotificationType::Error, title, error_text(e), window, cx);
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

    /// "Install and Restart": it comes with the corte 4 of the PRD 05.
    /// Until then it says so, and the note of the version stays.
    pub(super) fn install_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.updates.found.is_some() {
            let soon = tr!("updates.soon");
            say(NotificationType::Info, None, soon, window, cx);
        }
    }
}

/// A text of a note that the tests, and who listens to the screen, can read.
fn line(id: &'static str, text: &SharedString) -> impl IntoElement + Styled + use<> {
    div()
        .id(id)
        .test_support()
        .aria_label(text.clone())
        .child(text.clone())
}

/// A note that goes away by itself, one at a time.
fn say(
    kind: NotificationType,
    title: Option<SharedString>,
    message: SharedString,
    window: &mut Window,
    cx: &mut App,
) {
    let note = Notification::new()
        .with_type(kind)
        .id::<AnswerNote>()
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
