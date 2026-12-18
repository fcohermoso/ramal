//! Credentials in the tab (PRD 01, stories 25-29): the questions git and
//! ssh ask through Ramal's askpass, in a dialog over the tab that started
//! the action. Passwords and passphrases are hidden; an unknown host shows
//! its fingerprint with Accept or Cancel; anything else is asked as is.
//! Ramal saves nothing. A tab in the background is marked as needing
//! attention and the window flashes in the taskbar, without switching
//! tabs. Cancelling ends the action as "Cancelled", without a red strip.

use std::collections::VecDeque;

use gpui_kit::component::input::{Input, InputState};
use ramal_core::askpass::{Prompt, Question};

use super::*;
use crate::i18n::tr;

/// The askpass of the running Ramal, when it listens on its socket.
pub(crate) struct AskpassGlobal(pub(crate) ramal_core::askpass::Askpass);

impl Global for AskpassGlobal {}

pub(super) struct Credentials {
    /// The questions waiting, the first one on screen.
    questions: VecDeque<Question>,
    /// What is typed, for every question but a host key.
    input: Option<Entity<InputState>>,
    /// The dialog of the question gets the focus once its tab is on screen.
    focus_pending: bool,
    focus: FocusHandle,
    /// The user cancelled a question: the action ends as cancelled.
    cancelled_by_user: bool,
    /// "Cancelled" is shown (story 27), until closed or another action.
    pub(super) notice: bool,
    /// `GCM_MODAL_PARENTHWND`: GCM's window goes over Ramal's (story 29).
    parent_window: Option<String>,
    window: AnyWindowHandle,
}

impl Credentials {
    pub(super) fn new(window: &Window, cx: &mut App) -> Self {
        Self {
            questions: VecDeque::new(),
            input: None,
            focus_pending: false,
            focus: cx.focus_handle(),
            cancelled_by_user: false,
            notice: false,
            parent_window: parent_window(window),
            window: window.window_handle(),
        }
    }
}

/// The HWND of the window, in decimal, as GCM reads it.
#[cfg(windows)]
fn parent_window(window: &Window) -> Option<String> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get().to_string()),
        _ => None,
    }
}

#[cfg(not(windows))]
fn parent_window(_: &Window) -> Option<String> {
    None
}

impl RepoView {
    /// Sends the questions of this tab's network actions to its dialogs:
    /// through Ramal's askpass when it listens, and GCM over the window.
    pub(super) fn init_credentials(&mut self, cx: &mut Context<Self>) {
        let askpass = cx.try_global::<AskpassGlobal>().map(|g| g.0.clone());
        let Some(q) = &mut self.actions else { return };
        let (tx, rx) = async_channel::unbounded::<Question>();
        q.ask_with(
            askpass,
            self.credentials.parent_window.clone(),
            move |question| {
                let _ = tx.send_blocking(question);
            },
        );
        let handle = self.credentials.window;
        self._tasks.push(cx.spawn(async move |this, cx| {
            while let Ok(question) = rx.recv().await {
                // A question dropped on the way is cancelled.
                let alive = cx.update_window(handle, |_, window, cx| {
                    this.update(cx, |v, cx| v.ask(question, window, cx))
                });
                if !matches!(alive, Ok(Ok(()))) {
                    break;
                }
            }
        }));
    }

    /// A question of git for the action that runs in this tab (story 25).
    pub fn ask(&mut self, question: Question, window: &mut Window, cx: &mut Context<Self>) {
        if self.running.is_none() {
            question.cancel();
            return;
        }
        self.credentials.questions.push_back(question);
        if self.credentials.questions.len() == 1 {
            self.show_question(window, cx);
            cx.emit(RepoViewEvent::Attention(true));
        }
        // Without switching tabs (story 26).
        if !self.active || !window.is_window_active() {
            window.request_attention();
        }
        cx.notify();
    }

    /// Whether a question waits for the user: a tab in the background is
    /// marked (story 26).
    pub fn needs_attention(&self) -> bool {
        !self.credentials.questions.is_empty()
    }

    /// What the question on screen asks, if any.
    pub fn question(&self) -> Option<Prompt> {
        self.credentials.questions.front().map(Question::kind)
    }

    /// Whether the last action ended because a question was cancelled.
    pub fn cancelled_notice(&self) -> bool {
        self.credentials.notice
    }

    fn show_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(kind) = self.question() else { return };
        self.credentials.input = match kind {
            Prompt::HostKey { .. } => None,
            _ => {
                let secret = kind.is_secret();
                Some(cx.new(|cx| InputState::new(window, cx).masked(secret)))
            }
        };
        self.credentials.focus_pending = true;
        self.focus_question(window, cx);
    }

    /// The dialog takes the focus, once its tab is on screen.
    fn focus_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.credentials.focus_pending || !self.active {
            return;
        }
        self.credentials.focus_pending = false;
        match &self.credentials.input {
            Some(i) => window.focus(&i.read(cx).focus_handle(cx), cx),
            None => window.focus(&self.credentials.focus, cx),
        }
    }

    /// OK, Accept or Enter: the answer goes to git.
    fn answer_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(question) = self.credentials.questions.pop_front() else {
            return;
        };
        let answer = match (question.kind(), self.credentials.input.take()) {
            (Prompt::HostKey { .. }, _) => "yes".to_string(),
            (_, Some(input)) => input.read(cx).value().to_string(),
            (_, None) => String::new(),
        };
        question.answer(answer);
        self.after_question(window, cx);
    }

    /// Cancel or Esc: git gets no answer and the action stops (story 27).
    fn cancel_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Stopped first, so that git cannot end with an error meanwhile.
        if let Some(r) = &self.running {
            self.credentials.cancelled_by_user = true;
            r.cancel.cancel();
        }
        for q in self.credentials.questions.drain(..) {
            q.cancel();
        }
        self.credentials.input = None;
        self.after_question(window, cx);
    }

    fn after_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.credentials.questions.is_empty() {
            self.credentials.input = None;
            cx.emit(RepoViewEvent::Attention(false));
            window.focus(&self.focus, cx);
        } else {
            self.show_question(window, cx);
        }
        cx.notify();
    }

    /// The action ended: what still waits is cancelled. True if the user
    /// cancelled a question, so that it ends as "Cancelled".
    pub(super) fn credentials_done(&mut self, cx: &mut Context<Self>) -> bool {
        let waiting = !self.credentials.questions.is_empty();
        for q in self.credentials.questions.drain(..) {
            q.cancel();
        }
        self.credentials.input = None;
        if waiting {
            cx.emit(RepoViewEvent::Attention(false));
        }
        std::mem::take(&mut self.credentials.cancelled_by_user)
    }

    /// The neutral notice of an action cancelled from a question.
    pub(super) fn render_cancelled(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.credentials.notice {
            return None;
        }
        let theme = cx.theme().clone();
        Some(
            h_flex()
                .id("credentials-cancelled")
                .test_support()
                .w_full()
                .px_4()
                .py_1()
                .gap_2()
                .text_sm()
                .bg(theme.secondary)
                .border_b_1()
                .border_color(theme.border)
                .child(div().flex_1().child(tr!("credentials.cancelled")))
                .child(
                    Button::new("credentials-cancelled-close")
                        .xsmall()
                        .ghost()
                        .label("×")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.credentials.notice = false;
                            cx.notify();
                        })),
                )
                .into_any_element(),
        )
    }

    /// The dialog of the question on screen.
    pub(super) fn render_question(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let kind = self.question()?;
        self.focus_question(window, cx);
        let theme = cx.theme().clone();
        let host_key = matches!(kind, Prompt::HostKey { .. });
        let (message, detail): (SharedString, Option<SharedString>) = match &kind {
            Prompt::Username { url } => (tr!("credentials.username", url = url), None),
            Prompt::Password { url } => (tr!("credentials.password", url = url), None),
            Prompt::Passphrase { key } => (tr!("credentials.passphrase", key = key), None),
            Prompt::HostKey {
                host: Some(host),
                fingerprint: Some(print),
                ..
            } => (
                tr!("credentials.host_key", host = host),
                Some(print.clone().into()),
            ),
            Prompt::HostKey { text, .. } | Prompt::Other { text, .. } => {
                (text.clone().into(), None)
            }
        };
        let ok = if host_key {
            tr!("credentials.accept")
        } else {
            tr!("common.ok")
        };
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(theme.overlay)
                .child(
                    v_flex()
                        .id("credentials-dialog")
                        .test_support()
                        .track_focus(&self.credentials.focus)
                        .w(px(480.))
                        .p_4()
                        .gap_3()
                        .rounded_lg()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.background)
                        .capture_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                            match e.keystroke.key.as_str() {
                                "enter" => {
                                    cx.stop_propagation();
                                    this.answer_question(window, cx);
                                }
                                "escape" => {
                                    cx.stop_propagation();
                                    this.cancel_question(window, cx);
                                }
                                _ => {}
                            }
                        }))
                        .child(
                            div()
                                .id("credentials-message")
                                .test_support()
                                .whitespace_normal()
                                .child(message),
                        )
                        .children(detail.map(|d| {
                            div()
                                .id("credentials-fingerprint")
                                .test_support()
                                .font_family("monospace")
                                .text_sm()
                                .child(d)
                        }))
                        .children(
                            self.credentials
                                .input
                                .as_ref()
                                .map(|i| Input::new(i).id("credentials-input").into_any_element()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(tr!("credentials.not_saved")),
                        )
                        .child(
                            h_flex()
                                .justify_end()
                                .gap_2()
                                .child(
                                    Button::new("credentials-cancel")
                                        .ghost()
                                        .label(tr!("common.cancel"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.cancel_question(window, cx)
                                        })),
                                )
                                .child(Button::new("credentials-ok").primary().label(ok).on_click(
                                    cx.listener(|this, _, window, cx| {
                                        this.answer_question(window, cx)
                                    }),
                                )),
                        ),
                )
                .into_any_element(),
        )
    }
}
