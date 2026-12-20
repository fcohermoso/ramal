//! The editor of the *lista del rebase* (PRD 02, stories 61-68; variant A
//! of the prototype, #94): it takes the whole tab, like the diff view. The
//! list, oldest first, on the left; the message of the row on the right;
//! what blocks the launch in the foot. The list itself, its groups and the
//! plan git gets live in [`ramal_core::rebase_list`].

use gpui_kit::base::Disableable as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use jiff::tz::TimeZone;
use ramal_core::rebase_list::{Group, Problem, RebaseList, Role, TodoAction};
use ramal_core::settings::DateFormat;

use crate::i18n::tr;
use crate::labels::format_date;

/// The key context of the editor: its arrows go before those of the graph.
const CONTEXT: &str = "RebaseList";

actions!(
    rebase_list,
    [PreviousTodo, NextTodo, MoveTodoUp, MoveTodoDown]
);

/// The arrows of the list (story 64) and Alt+arrows to move a row (story
/// 63). In the message they stay the text's.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", PreviousTodo, Some(CONTEXT)),
        KeyBinding::new("down", NextTodo, Some(CONTEXT)),
        KeyBinding::new("alt-up", MoveTodoUp, Some(CONTEXT)),
        KeyBinding::new("alt-down", MoveTodoDown, Some(CONTEXT)),
    ]);
}

/// What the editor tells the view that opened it.
#[derive(Clone, Debug)]
pub enum RebaseEditorEvent {
    /// Cancel or Esc: back to the graph, nothing touched.
    Cancel,
    /// "Lanzar rebase", with the list as it is.
    Launch(RebaseList),
}

/// What is being dragged: the row at `ix`.
#[derive(Clone)]
struct DraggedTodo {
    ix: usize,
    subject: SharedString,
}

impl Render for DraggedTodo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .text_sm()
            .child(self.subject.clone())
    }
}

/// How the editor shows dates.
#[derive(Clone)]
pub(crate) struct Dates {
    pub(crate) tz: TimeZone,
    pub(crate) format: DateFormat,
    pub(crate) now: i64,
}

pub struct RebaseEditor {
    list: RebaseList,
    /// The branch rewritten and what it goes onto, as the texts say them.
    branch: String,
    onto: String,
    selected: usize,
    /// The message of the group of the selected row, when it gets a new
    /// one.
    message: Entity<TextareaState>,
    /// The head of the group whose message is in `message`.
    message_of: Option<usize>,
    focus: FocusHandle,
    dates: Dates,
    _sub: Subscription,
}

impl EventEmitter<RebaseEditorEvent> for RebaseEditor {}

/// The colour of each action (story 62), as in the prototype.
fn colour(a: TodoAction) -> Hsla {
    let rgb = match a {
        TodoAction::Pick => 0x7d8590,
        TodoAction::Reword => 0xe0a33a,
        TodoAction::Edit => 0x2fb5c9,
        TodoAction::Squash => 0xa371f7,
        TodoAction::Fixup => 0xc4a5fb,
        TodoAction::Drop => 0xe5534b,
    };
    gpui_kit::rgb(rgb).into()
}

impl RebaseEditor {
    pub(crate) fn new(
        list: RebaseList,
        branch: String,
        onto: String,
        dates: Dates,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let message = cx.new(|cx| TextareaState::new(window, cx).rows(12));
        let sub = cx.subscribe_in(
            &message,
            window,
            |this, _, e: &InputEvent, window, cx| match e {
                InputEvent::Change => this.message_typed(cx),
                InputEvent::PressEnter {
                    secondary: true, ..
                } => this.launch(cx),
                _ => {
                    let _ = window;
                }
            },
        );
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut editor = Self {
            list,
            branch,
            onto,
            selected: 0,
            message,
            message_of: None,
            focus,
            dates,
            _sub: sub,
        };
        editor.sync_message(window, cx);
        editor
    }

    /// The list as it stands.
    pub fn list(&self) -> &RebaseList {
        &self.list
    }

    /// The row selected.
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The text of the message panel.
    pub fn message_text(&self, cx: &App) -> String {
        self.message.read(cx).value().to_string()
    }

    /// The group whose message the panel edits, if the selected row has
    /// one: its head, or a squash of it.
    fn message_group(&self) -> Option<Group> {
        let g = match self.list.role(self.selected) {
            Role::Head(g) => g,
            Role::Member { head } if self.action(self.selected) == TodoAction::Squash => {
                match self.list.role(head) {
                    Role::Head(g) => g,
                    _ => return None,
                }
            }
            _ => return None,
        };
        self.list.needs_message(&g).then_some(g)
    }

    fn action(&self, i: usize) -> TodoAction {
        self.list.items()[i].action
    }

    /// Puts the message of the group shown in the text area.
    fn sync_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let group = self.message_group();
        self.message_of = group.as_ref().map(|g| g.head);
        let text = group.map(|g| self.list.message(&g)).unwrap_or_default();
        if self.message.read(cx).value().as_ref() != text {
            self.message
                .update(cx, |m, cx| m.set_value(text, window, cx));
        }
    }

    fn message_typed(&mut self, cx: &mut Context<Self>) {
        let Some(g) = self.message_group() else {
            return;
        };
        let text = self.message.read(cx).value().to_string();
        if self.list.message(&g) != text {
            self.list.set_message(&g, &text);
            cx.notify();
        }
    }

    fn select(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        if i < self.list.len() {
            self.selected = i;
            self.sync_message(window, cx);
            cx.notify();
        }
    }

    fn set_action(&mut self, i: usize, a: TodoAction, window: &mut Window, cx: &mut Context<Self>) {
        self.list.set_action(i, a);
        self.sync_message(window, cx);
        // R takes the focus to the message (story 64).
        if a == TodoAction::Reword && i == self.selected {
            self.focus_message(window, cx);
        } else {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// Moves the row at `from` to `to` and keeps it selected (story 63).
    fn move_row(&mut self, from: usize, to: usize, window: &mut Window, cx: &mut Context<Self>) {
        if to >= self.list.len() {
            return;
        }
        self.list.move_item(from, to);
        self.selected = to;
        self.sync_message(window, cx);
        cx.notify();
    }

    fn focus_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.message_of.is_some() {
            let f = self.message.read(cx).focus_handle(cx);
            window.focus(&f, cx);
        }
    }

    fn reset_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(g) = self.message_group() {
            self.list.reset_message(&g);
            self.sync_message(window, cx);
            cx.notify();
        }
    }

    fn launch(&mut self, cx: &mut Context<Self>) {
        if self.list.can_launch() {
            cx.emit(RebaseEditorEvent::Launch(self.list.clone()));
        }
    }

    fn key_down(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let m = &e.keystroke.modifiers;
        let key = e.keystroke.key.as_str();
        let typing = self.message.read(cx).focus_handle(cx).is_focused(window);
        match key {
            "enter" if m.control || m.platform => {
                cx.stop_propagation();
                self.launch(cx);
            }
            // Esc leaves the message, or cancels (story 64).
            "escape" if typing => {
                cx.stop_propagation();
                window.focus(&self.focus, cx);
                cx.notify();
            }
            "escape" => {
                cx.stop_propagation();
                cx.emit(RebaseEditorEvent::Cancel);
            }
            _ if typing => {}
            "enter" => {
                cx.stop_propagation();
                self.focus_message(window, cx);
            }
            _ if m.control || m.alt || m.platform => {}
            k => {
                if let Some(a) = TodoAction::from_key(k) {
                    cx.stop_propagation();
                    self.set_action(self.selected, a, window, cx);
                }
            }
        }
    }

    /// ↑/↓, or with Alt the row moves (stories 63 and 64).
    fn arrow(&mut self, up: bool, move_row: bool, window: &mut Window, cx: &mut Context<Self>) {
        let i = self.selected;
        let to = if up { i.checked_sub(1) } else { Some(i + 1) };
        let Some(to) = to.filter(|&t| t < self.list.len()) else {
            return;
        };
        if move_row {
            self.move_row(i, to, window, cx);
        } else {
            self.select(to, window, cx);
        }
    }

    fn render_row(&self, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let accent = theme.primary;
        let it = &self.list.items()[i];
        let action = it.action;
        let role = self.list.role(i);
        let member = matches!(role, Role::Member { .. });
        let orphan = role == Role::Orphan;
        let subject: SharedString = it.commit.subject().to_string().into();
        let hash = it.commit.hash[..it.commit.hash.len().min(7)].to_string();
        let date = format_date(
            it.commit.author_time,
            &self.dates.tz,
            self.dates.format,
            self.dates.now,
        );
        let view = cx.entity().downgrade();
        let chip = Button::new(SharedString::from(format!("todo-action:{i}")))
            .xsmall()
            .label(action.name())
            .bg(colour(action))
            .text_color(gpui_kit::white())
            .dropdown_menu(move |menu, _, _| {
                TodoAction::ALL.into_iter().fold(menu, |menu, a| {
                    let view = view.clone();
                    menu.item(PopupMenuItem::new(a.name()).checked(a == action).on_click(
                        move |_, window, cx| {
                            let _ = view.update(cx, |v, cx| v.set_action(i, a, window, cx));
                        },
                    ))
                })
            });
        let dragged = DraggedTodo {
            ix: i,
            subject: subject.clone(),
        };
        h_flex()
            .id(("todo", i))
            .test_support()
            .gap_2()
            .px_2()
            .py_1()
            .border_t_2()
            .border_color(transparent_black())
            .when(i == self.selected, |d| d.bg(theme.list_active))
            .when(member, |d| d.pl(px(30.)))
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.focus, cx);
                this.select(i, window, cx);
            }))
            // The line above the row where the drag would put it.
            .drag_over::<DraggedTodo>(move |s, _, _, _| s.border_color(accent))
            .on_drop(cx.listener(move |this, d: &DraggedTodo, window, cx| {
                let to = if d.ix < i { i - 1 } else { i };
                this.move_row(d.ix, to, window, cx);
            }))
            .when(member, |d| {
                d.child(div().text_color(colour(TodoAction::Squash)).child("└"))
            })
            .child(
                div()
                    .id(("todo-handle", i))
                    .test_support()
                    .cursor_grab()
                    .text_color(theme.muted_foreground)
                    .child("⠿")
                    .on_drag(dragged, |d, _, _, cx| cx.new(|_| d.clone())),
            )
            .child(chip)
            .child(
                div()
                    .font_family("monospace")
                    .text_color(theme.muted_foreground)
                    .child(hash),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(action == TodoAction::Drop, |d| {
                        d.line_through().text_color(theme.muted_foreground)
                    })
                    .child(subject),
            )
            .when(orphan, |d| {
                d.child(
                    div()
                        .id(("todo-orphan", i))
                        .test_support()
                        .text_color(theme.danger)
                        .child("⛔"),
                )
            })
            .child(
                div()
                    .flex_none()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(format!("{} · {date}", it.commit.author_name)),
            )
            .into_any_element()
    }

    fn render_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let accent = theme.primary;
        let rows: Vec<AnyElement> = (0..self.list.len())
            .map(|i| self.render_row(i, cx))
            .collect();
        let last = self.list.len().saturating_sub(1);
        v_flex()
            .id("todo-list")
            .test_support()
            .flex_none()
            .w(relative(0.55))
            .h_full()
            .overflow_y_scroll()
            .border_r_1()
            .border_color(theme.border)
            .child(
                div()
                    .px_2()
                    .py_1()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(tr!("rebase_list.order", onto = self.onto)),
            )
            .children(rows)
            // Below the last row: the drag puts it at the end.
            .child(
                div()
                    .id("todo-end")
                    .test_support()
                    .h(px(24.))
                    .border_t_2()
                    .border_color(transparent_black())
                    .drag_over::<DraggedTodo>(move |s, _, _, _| s.border_color(accent))
                    .on_drop(cx.listener(move |this, d: &DraggedTodo, window, cx| {
                        this.move_row(d.ix, last, window, cx);
                    })),
            )
            .into_any_element()
    }

    /// The panel on the right, by what the selected row is (story 65).
    fn render_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let i = self.selected;
        let it = &self.list.items()[i];
        let title = |id: &'static str, text: SharedString, danger: bool| {
            div()
                .id(id)
                .test_support()
                .font_weight(FontWeight::SEMIBOLD)
                .when(danger, |d| d.text_color(theme.danger))
                .child(text)
        };
        let hint = |text: SharedString| {
            div()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child(text)
        };
        let message = div()
            .text_sm()
            .text_color(theme.muted_foreground)
            .whitespace_normal()
            .child(it.commit.message.trim_end().to_string());
        let panel = v_flex().gap_2().p_3().flex_1().min_w_0().h_full();
        let role = self.list.role(i);
        if role == Role::Dropped {
            return panel
                .child(title("panel-drop", tr!("rebase_list.drop"), false))
                .child(hint(tr!("rebase_list.drop_hint")))
                .child(message)
                .into_any_element();
        }
        if role == Role::Orphan {
            return panel
                .child(title("panel-orphan", tr!("rebase_list.orphan"), true))
                .child(hint(tr!("rebase_list.orphan_hint")))
                .into_any_element();
        }
        if let Role::Member { head } = role
            && it.action == TodoAction::Fixup
        {
            let subject = self.list.items()[head].commit.subject().to_string();
            return panel
                .child(title(
                    "panel-fixup",
                    tr!("rebase_list.fixup", subject = subject),
                    false,
                ))
                .child(message)
                .child(
                    Button::new("panel-go-to-result")
                        .small()
                        .label(tr!("rebase_list.go_to_result"))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.select(head, window, cx);
                        })),
                )
                .into_any_element();
        }
        if let Some(g) = self.message_group() {
            let (squash, fixup) = self.list.counts(&g);
            let head = self.list.items()[g.head].commit.subject().to_string();
            let mut what = if squash > 0 {
                tr!("rebase_list.combined", subject = head, squash = squash).to_string()
            } else {
                "reword".to_string()
            };
            if fixup > 0 {
                what.push_str(&tr!("rebase_list.plus_fixup", fixup = fixup));
            }
            let edited = self.list.edited(&g);
            if edited {
                what.push_str(&tr!("rebase_list.edited"));
            }
            return panel
                .child(title("panel-message", tr!("rebase_list.message"), false))
                .child(hint(what.into()))
                .child(
                    div()
                        .id("panel-text")
                        .test_support()
                        .child(Textarea::new(&self.message).w_full()),
                )
                .when(edited, |d| {
                    d.child(
                        Button::new("panel-reset")
                            .small()
                            .label(tr!("rebase_list.reset"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.reset_message(window, cx);
                            })),
                    )
                })
                .into_any_element();
        }
        let date = format_date(
            it.commit.author_time,
            &self.dates.tz,
            self.dates.format,
            self.dates.now,
        );
        panel
            .child(title(
                "panel-pick",
                it.commit.subject().to_string().into(),
                false,
            ))
            .child(
                div()
                    .text_sm()
                    .font_family("monospace")
                    .text_color(theme.muted_foreground)
                    .child(format!(
                        "{} · {} · {date}",
                        &it.commit.hash[..it.commit.hash.len().min(7)],
                        it.commit.author_name
                    )),
            )
            .child(message)
            .child(hint(if it.action == TodoAction::Edit {
                tr!("rebase_list.press_r_edit")
            } else {
                tr!("rebase_list.press_r")
            }))
            .into_any_element()
    }

    fn render_foot(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let problems = self.list.problems();
        let texts = problems.iter().map(|p| {
            let (id, text, colour) = match p {
                Problem::Orphan(i) => (
                    "foot-orphan",
                    tr!(
                        "rebase_list.foot_orphan",
                        commit = short(&self.list.items()[*i].commit.hash)
                    ),
                    theme.danger,
                ),
                Problem::EmptyMessage(i) => (
                    "foot-empty",
                    tr!(
                        "rebase_list.foot_empty",
                        commit = short(&self.list.items()[*i].commit.hash)
                    ),
                    theme.danger,
                ),
                Problem::AllDropped => (
                    "foot-all-dropped",
                    tr!(
                        "rebase_list.foot_all_dropped",
                        branch = self.branch,
                        onto = self.onto
                    ),
                    theme.warning,
                ),
                Problem::Unchanged => (
                    "foot-unchanged",
                    tr!("rebase_list.foot_unchanged"),
                    theme.muted_foreground,
                ),
            };
            div()
                .id(id)
                .test_support()
                .text_sm()
                .text_color(colour)
                .child(text)
        });
        h_flex()
            .flex_none()
            .gap_3()
            .px_2()
            .py_2()
            .border_t_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(tr!("rebase_list.keys")),
            )
            .children(texts)
            .child(
                Button::new("rebase-list-cancel")
                    .small()
                    .label(tr!("common.cancel"))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(RebaseEditorEvent::Cancel))),
            )
            .child(
                Button::new("rebase-list-launch")
                    .small()
                    .primary()
                    .label(tr!("rebase_list.launch"))
                    .disabled(!self.list.can_launch())
                    .on_click(cx.listener(|this, _, _, cx| this.launch(cx))),
            )
            .into_any_element()
    }
}

fn short(hash: &str) -> &str {
    &hash[..hash.len().min(7)]
}

impl Render for RebaseEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let list = self.render_list(cx);
        let panel = self.render_panel(cx);
        let foot = self.render_foot(cx);
        v_flex()
            .id("rebase-list")
            .test_support()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(|this, _: &PreviousTodo, w, cx| this.arrow(true, false, w, cx)))
            .on_action(cx.listener(|this, _: &NextTodo, w, cx| this.arrow(false, false, w, cx)))
            .on_action(cx.listener(|this, _: &MoveTodoUp, w, cx| this.arrow(true, true, w, cx)))
            .on_action(cx.listener(|this, _: &MoveTodoDown, w, cx| this.arrow(false, true, w, cx)))
            .capture_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                // The keys of the list; from the message, only Ctrl+Enter
                // and Esc. A menu open on an action keeps its own.
                let m = &e.keystroke.modifiers;
                let key = e.keystroke.key.as_str();
                let typing = this.message.read(cx).focus_handle(cx).is_focused(window);
                let leaves = key == "escape" || key == "enter" && (m.control || m.platform);
                if this.focus.is_focused(window) || typing && leaves {
                    this.key_down(e, window, cx);
                }
            }))
            .child(
                div()
                    .flex_none()
                    .px_2()
                    .py_1()
                    .border_b_1()
                    .border_color(theme.border)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr!(
                        "rebase_list.title",
                        branch = self.branch,
                        onto = self.onto
                    )),
            )
            .child(h_flex().flex_1().min_h_0().child(list).child(panel))
            .child(foot)
    }
}
