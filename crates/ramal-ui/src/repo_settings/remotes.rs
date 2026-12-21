//! The section Remotes (PRD 04, stories 7-14): the remotes of the repo
//! with their URLs, and for each one its eye, Fetch…, Prune, Edit and
//! Delete. What writes in git goes through the queue of the tab and waits
//! for the action that runs; the eye only changes what the graph loads.
//!
//! The form to add or edit a remote is a dialog over the panel, and Fetch…,
//! Prune and Delete ask in an alert dialog.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{
    Disableable as _, Icon, IconName, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ramal_core::remotes::Remote;
use ramal_git::{Action, Repo};

use super::RepoSettings;
use crate::RepoView;
use crate::commands::Blocked;
use crate::i18n::{error_text, tr};
use crate::repo_view::RemoteChange;

/// What was read last.
enum Load {
    Loading,
    Loaded(Vec<Remote>),
    Failed(String),
}

pub(super) struct Remotes {
    load: Load,
    /// A write of the panel runs: the remotes are read again when it ends.
    waiting: bool,
    _task: Option<Task<()>>,
}

impl Remotes {
    pub(super) fn new() -> Self {
        Self {
            load: Load::Loading,
            waiting: false,
            _task: None,
        }
    }

    /// The remotes, once read.
    pub(super) fn loaded(&self) -> Option<&[Remote]> {
        match &self.load {
            Load::Loaded(remotes) => Some(remotes),
            _ => None,
        }
    }

    fn names(&self) -> Vec<String> {
        match &self.load {
            Load::Loaded(remotes) => remotes.iter().map(|r| r.name.clone()).collect(),
            _ => Vec::new(),
        }
    }
}

/// Reads the remotes again, in the background.
pub(super) fn read(this: &mut RepoSettings, window: &mut Window, cx: &mut Context<RepoSettings>) {
    let repo = this.repo.clone();
    let read = cx
        .background_executor()
        .spawn(async move { Remote::read(&repo) });
    this.remotes._task = Some(cx.spawn_in(window, async move |this, cx| {
        let result = read.await;
        let _ = this.update(cx, |this, cx| {
            this.remotes.load = match result {
                Ok(remotes) => Load::Loaded(remotes),
                Err(e) => Load::Failed(error_text(&e)),
            };
            cx.notify();
        });
    }));
}

/// The tab changed: when the write of the panel has ended, the remotes are
/// read again.
pub(super) fn view_changed(
    this: &mut RepoSettings,
    window: &mut Window,
    cx: &mut Context<RepoSettings>,
) {
    if this.remotes.waiting && !this.busy(cx) {
        this.remotes.waiting = false;
        read(this, window, cx);
    }
}

/// Runs `actions` on the queue of the tab; the list is read again after.
fn run(
    this: &mut RepoSettings,
    actions: Vec<Action>,
    change: Option<RemoteChange>,
    cx: &mut Context<RepoSettings>,
) {
    if this.busy(cx) {
        return;
    }
    this.remotes.waiting = true;
    this.view
        .update(cx, |v, cx| v.run_remote(actions, change, cx));
    cx.notify();
}

/// "a, b y c" in the language of the window.
fn list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!(
            "{} {} {last}",
            rest.join(", "),
            tr!("repo_settings.remotes.and")
        ),
    }
}

/// What Delete asks: which local branches stop following the remote
/// (story 10).
fn delete_question(remote: &Remote) -> SharedString {
    let name = remote.name.as_str();
    match remote.followers.as_slice() {
        [] => tr!("repo_settings.remotes.delete_ask", remote = name),
        [one] => tr!(
            "repo_settings.remotes.delete_follower",
            remote = name,
            branch = one
        ),
        many => tr!(
            "repo_settings.remotes.delete_followers",
            remote = name,
            branches = list(many)
        ),
    }
}

impl RepoSettings {
    /// What Delete asks for `remote` (story 10).
    pub fn remote_delete_question(remote: &Remote) -> SharedString {
        delete_question(remote)
    }
}

/// An alert over the panel: `body` and two buttons, `ok` runs `on_ok`.
fn ask(
    window: &mut Window,
    cx: &mut Context<RepoSettings>,
    id: &'static str,
    title: SharedString,
    body: impl Fn(&mut App) -> AnyElement + 'static,
    ok_label: SharedString,
    on_ok: impl Fn(&mut RepoSettings, &mut Window, &mut Context<RepoSettings>) + 'static,
) {
    let panel = cx.entity().downgrade();
    let on_ok = std::rc::Rc::new(on_ok);
    window.open_alert_dialog(cx, move |alert, _, cx| {
        let (panel, on_ok) = (panel.clone(), on_ok.clone());
        alert.title(title.clone()).description(body(cx)).footer(
            DialogFooter::new()
                .child(
                    Button::new(SharedString::from(format!("{id}-cancel")))
                        .label(tr!("common.cancel"))
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                )
                .child(
                    Button::new(SharedString::from(format!("{id}-ok")))
                        .primary()
                        .label(ok_label.clone())
                        .on_click(move |_, window, cx| {
                            window.close_dialog(cx);
                            let on_ok = on_ok.clone();
                            let _ = panel.update(cx, |this, cx| on_ok(this, window, cx));
                        }),
                ),
        )
    });
}

fn text(id: &'static str, text: SharedString) -> AnyElement {
    div().id(id).test_support().child(text).into_any_element()
}

fn ask_delete(
    this: &RepoSettings,
    remote: &Remote,
    window: &mut Window,
    cx: &mut Context<RepoSettings>,
) {
    let question = delete_question(remote);
    // The configuration of pull requests that uses it goes with it (story 11).
    let pull_requests = this
        .view
        .read(cx)
        .local_pull_requests()
        .is_some_and(|c| c.uses_remote(&remote.name));
    let name = remote.name.clone();
    ask(
        window,
        cx,
        "remote-delete",
        tr!("repo_settings.remotes.delete_title"),
        move |_| {
            v_flex()
                .gap_2()
                .child(text("remote-delete-ask", question.clone()))
                .children(pull_requests.then(|| {
                    text(
                        "remote-delete-pull-requests",
                        tr!("repo_settings.remotes.delete_pull_requests"),
                    )
                }))
                .into_any_element()
        },
        tr!("repo_settings.remotes.delete"),
        move |this, _, cx| {
            let action = Action::RemoveRemote { name: name.clone() };
            let change = RemoteChange::Removed { name: name.clone() };
            run(this, vec![action], Some(change), cx);
        },
    );
}

fn ask_prune(remote: &str, window: &mut Window, cx: &mut Context<RepoSettings>) {
    let question = tr!("repo_settings.remotes.prune_ask", remote = remote);
    let name = remote.to_string();
    ask(
        window,
        cx,
        "remote-prune",
        tr!("repo_settings.remotes.prune_title", remote = remote),
        move |_| text("remote-prune-ask", question.clone()),
        tr!("repo_settings.remotes.prune"),
        move |this, _, cx| {
            let action = Action::PruneRemote { name: name.clone() };
            run(this, vec![action], None, cx);
        },
    );
}

/// Prune and Prune tags of Fetch…: they start as the Fetch button of the
/// tab has them, and are not written back (story 12).
struct FetchOptions {
    prune: bool,
    prune_tags: bool,
}

impl Render for FetchOptions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_2()
            .child(
                Checkbox::new("remote-fetch-prune")
                    .label(tr!("fetch.prune"))
                    .checked(self.prune)
                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                        this.prune = *on;
                        cx.notify();
                    })),
            )
            .child(
                Checkbox::new("remote-fetch-prune-tags")
                    .label(tr!("fetch.prune_tags"))
                    .checked(self.prune && self.prune_tags)
                    .disabled(!self.prune)
                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                        this.prune_tags = *on;
                        cx.notify();
                    })),
            )
    }
}

fn ask_fetch(
    this: &RepoSettings,
    remote: &str,
    window: &mut Window,
    cx: &mut Context<RepoSettings>,
) {
    let choices = this.view.read(cx).fetch_choices();
    let options = cx.new(|_| FetchOptions {
        prune: choices.prune,
        prune_tags: choices.prune_tags,
    });
    let name = remote.to_string();
    let shown = options.clone();
    ask(
        window,
        cx,
        "remote-fetch",
        tr!("repo_settings.remotes.fetch_title", remote = remote),
        move |_| shown.clone().into_any_element(),
        tr!("fetch.button"),
        move |this, _, cx| {
            let o = options.read(cx);
            let action = Action::Fetch {
                remote: name.clone(),
                prune: o.prune,
                prune_tags: o.prune && o.prune_tags,
            };
            run(this, vec![action], None, cx);
        },
    );
}

/// The form to add a remote or edit one (stories 8 and 9).
pub(super) struct RemoteForm {
    panel: WeakEntity<RepoSettings>,
    view: Entity<RepoView>,
    repo: Repo,
    /// The remote edited; `None` adds one.
    editing: Option<Remote>,
    /// The names of the other remotes.
    others: Vec<String>,
    name: Entity<InputState>,
    fetch: Entity<InputState>,
    push: Entity<InputState>,
    fetch_now: bool,
    /// Whether git accepts the name typed; `None` while it checks.
    name_valid: Option<bool>,
    /// Save was pressed: what is missing shows.
    tried: bool,
    focus_once: bool,
    _subs: Vec<Subscription>,
    _check: Option<Task<()>>,
}

impl RemoteForm {
    fn new(
        panel: &RepoSettings,
        panel_entity: WeakEntity<RepoSettings>,
        editing: Option<Remote>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let others = panel
            .remotes
            .names()
            .into_iter()
            .filter(|n| editing.as_ref().is_none_or(|e| &e.name != n))
            .collect();
        let (name, fetch, push) = match &editing {
            Some(r) => (
                r.name.clone(),
                r.fetch.clone(),
                r.push.clone().unwrap_or_default(),
            ),
            None => Default::default(),
        };
        let input = |value: String,
                     placeholder: Option<SharedString>,
                     window: &mut Window,
                     cx: &mut Context<Self>| {
            cx.new(|cx| {
                let s = InputState::new(window, cx).default_value(value);
                match placeholder {
                    Some(p) => s.placeholder(p),
                    None => s,
                }
            })
        };
        let name = input(name, None, window, cx);
        let fetch = input(fetch, None, window, cx);
        let push = input(
            push,
            Some(tr!("repo_settings.remotes.push_hint")),
            window,
            cx,
        );
        let mut subs = Vec::new();
        subs.push(cx.subscribe_in(
            &name,
            window,
            |this: &mut Self, _, e: &InputEvent, window, cx| match e {
                InputEvent::Change => this.check_name(cx),
                InputEvent::PressEnter { .. } => this.save(window, cx),
                _ => {}
            },
        ));
        for i in [&fetch, &push] {
            subs.push(cx.subscribe_in(
                i,
                window,
                |this: &mut Self, _, e: &InputEvent, window, cx| match e {
                    InputEvent::Change => cx.notify(),
                    InputEvent::PressEnter { .. } => this.save(window, cx),
                    _ => {}
                },
            ));
        }
        // The view behind: Save waits for the action that runs.
        subs.push(cx.observe(&panel.view, |_, _, cx| cx.notify()));
        Self {
            panel: panel_entity,
            view: panel.view.clone(),
            repo: panel.repo.clone(),
            name_valid: editing.as_ref().map(|_| true),
            editing,
            others,
            name,
            fetch,
            push,
            fetch_now: true,
            tried: false,
            focus_once: true,
            _subs: subs,
            _check: None,
        }
    }

    fn typed(input: &Entity<InputState>, cx: &App) -> String {
        input.read(cx).value().trim().to_string()
    }

    /// Asks git, in the background, whether it accepts the name typed.
    fn check_name(&mut self, cx: &mut Context<Self>) {
        let name = Self::typed(&self.name, cx);
        if self.editing.as_ref().is_some_and(|e| e.name == name) {
            self.name_valid = Some(true);
            cx.notify();
            return;
        }
        self.name_valid = None;
        let repo = self.repo.clone();
        let check = cx
            .background_executor()
            .spawn(async move { repo.is_valid_remote_name(&name).unwrap_or(false) });
        self._check = Some(cx.spawn(async move |this, cx| {
            let valid = check.await;
            let _ = this.update(cx, |this, cx| {
                this.name_valid = Some(valid);
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// What is wrong with the name, if anything: shown in line.
    fn name_error(&self, cx: &App) -> Option<SharedString> {
        let name = Self::typed(&self.name, cx);
        if name.is_empty() {
            return self.tried.then(|| tr!("repo_settings.remotes.name_empty"));
        }
        if self.others.contains(&name) {
            return Some(tr!("repo_settings.remotes.name_exists"));
        }
        (self.name_valid == Some(false)).then(|| tr!("repo_settings.remotes.name_invalid"))
    }

    fn url_error(&self, cx: &App) -> Option<SharedString> {
        (self.tried && Self::typed(&self.fetch, cx).is_empty())
            .then(|| tr!("repo_settings.remotes.url_empty"))
    }

    /// The actions that saving needs, if the form is valid, and what Ramal
    /// follows of the change.
    fn actions(&self, cx: &App) -> Option<(Vec<Action>, Option<RemoteChange>)> {
        let (name, fetch) = (Self::typed(&self.name, cx), Self::typed(&self.fetch, cx));
        let push = Some(Self::typed(&self.push, cx)).filter(|p| !p.is_empty());
        if name.is_empty()
            || fetch.is_empty()
            || self.others.contains(&name)
            || self.name_valid != Some(true)
        {
            return None;
        }
        Some(match &self.editing {
            None => {
                let mut actions = vec![Action::AddRemote {
                    name: name.clone(),
                    fetch,
                    push,
                }];
                if self.fetch_now {
                    let choices = self.view.read(cx).fetch_choices();
                    actions.push(Action::Fetch {
                        remote: name,
                        prune: choices.prune,
                        prune_tags: choices.prune && choices.prune_tags,
                    });
                }
                (actions, None)
            }
            Some(r) => {
                let change = (r.name != name).then(|| RemoteChange::Renamed {
                    from: r.name.clone(),
                    to: name.clone(),
                });
                let action = Action::EditRemote {
                    name: r.name.clone(),
                    new_name: name,
                    fetch,
                    push,
                };
                (vec![action], change)
            }
        })
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tried = true;
        cx.notify();
        if self.view.read(cx).is_busy() {
            return;
        }
        let Some((actions, change)) = self.actions(cx) else {
            return;
        };
        window.close_dialog(cx);
        let _ = self
            .panel
            .update(cx, |this, cx| run(this, actions, change, cx));
    }
}

fn error_line(id: &'static str, text: SharedString, colour: Hsla) -> AnyElement {
    h_flex()
        .id(id)
        .test_support()
        .gap_1()
        .text_color(colour)
        .child(Icon::new(IconName::TriangleAlert).xsmall())
        .child(text)
        .into_any_element()
}

impl Render for RemoteForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.focus_once) {
            self.name.update(cx, |s, cx| s.focus(window, cx));
        }
        let theme = cx.theme().clone();
        let field = |label: SharedString, input: &Entity<InputState>, id: &'static str| {
            v_flex()
                .gap_1()
                .child(div().text_color(theme.muted_foreground).child(label))
                .child(Input::new(input).id(id))
        };
        let busy = self.view.read(cx).is_busy();
        let mut save = Button::new("remote-form-save")
            .primary()
            .label(tr!("repo_settings.remotes.save"))
            .disabled(busy)
            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)));
        if busy {
            save = save.tooltip(Blocked::Busy.reason());
        }
        v_flex()
            .id("remote-form")
            .test_support()
            .gap_3()
            .text_sm()
            .child(field(
                tr!("repo_settings.remotes.name"),
                &self.name,
                "remote-form-name",
            ))
            .children(
                self.name_error(cx)
                    .map(|e| error_line("remote-form-error-name", e, theme.danger)),
            )
            .children(self.editing.as_ref().map(|_| {
                div()
                    .text_color(theme.muted_foreground)
                    .child(tr!("repo_settings.remotes.rename_note"))
            }))
            .child(field(
                tr!("repo_settings.remotes.fetch_url"),
                &self.fetch,
                "remote-form-fetch",
            ))
            .children(
                self.url_error(cx)
                    .map(|e| error_line("remote-form-error-fetch", e, theme.danger)),
            )
            .child(field(
                tr!("repo_settings.remotes.push_url"),
                &self.push,
                "remote-form-push",
            ))
            .children(self.editing.is_none().then(|| {
                Checkbox::new("remote-form-fetch-now")
                    .label(tr!("repo_settings.remotes.fetch_now"))
                    .checked(self.fetch_now)
                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                        this.fetch_now = *on;
                        cx.notify();
                    }))
            }))
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("remote-form-cancel")
                            .label(tr!("common.cancel"))
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(save),
            )
    }
}

fn open_form(
    this: &mut RepoSettings,
    editing: Option<Remote>,
    window: &mut Window,
    cx: &mut Context<RepoSettings>,
) {
    if this.busy(cx) {
        return;
    }
    let title = match editing {
        Some(_) => tr!("repo_settings.remotes.edit_title"),
        None => tr!("repo_settings.remotes.add_title"),
    };
    let weak = cx.entity().downgrade();
    let form = cx.new(|cx| RemoteForm::new(this, weak, editing, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog.w(px(480.)).title(title.clone()).child(form.clone())
    });
}

/// A button of a row: it writes in git, so it waits for the action that
/// runs.
fn row_button(
    id: String,
    label: SharedString,
    busy: bool,
    on_click: impl Fn(&mut RepoSettings, &mut Window, &mut Context<RepoSettings>) + 'static,
    cx: &mut Context<RepoSettings>,
) -> Button {
    let mut b = Button::new(SharedString::from(id))
        .small()
        .label(label)
        .disabled(busy)
        .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)));
    if busy {
        b = b.tooltip(Blocked::Busy.reason());
    }
    b
}

fn render_remote(
    remote: &Remote,
    hidden: bool,
    busy: bool,
    cx: &mut Context<RepoSettings>,
) -> AnyElement {
    let theme = cx.theme().clone();
    let name = remote.name.clone();
    let id = |what: &str| format!("repo-settings-remote-{what}:{name}");
    let (icon, tooltip) = if hidden {
        (IconName::EyeOff, tr!("repo_settings.remotes.show"))
    } else {
        (IconName::Eye, tr!("repo_settings.remotes.hide"))
    };
    let eye = {
        let name = name.clone();
        Button::new(SharedString::from(id("eye")))
            .small()
            .ghost()
            .icon(icon)
            .tooltip(tooltip)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.view
                    .update(cx, |v, cx| v.toggle_remote_hidden(&name, cx));
            }))
    };
    let url = |label: SharedString, value: SharedString, what: &str| {
        h_flex()
            .gap_2()
            .child(
                div()
                    .flex_none()
                    .w(px(50.))
                    .text_color(theme.muted_foreground)
                    .child(label),
            )
            .child(
                div()
                    .id(SharedString::from(id(what)))
                    .test_support()
                    .min_w_0()
                    .truncate()
                    .child(value),
            )
    };
    let push = match &remote.push {
        Some(p) => SharedString::from(p.clone()),
        None => tr!("repo_settings.remotes.push_same"),
    };
    let buttons = {
        let (n1, n2, r3, r4) = (name.clone(), name.clone(), remote.clone(), remote.clone());
        h_flex()
            .gap_1()
            .child(eye)
            .child(row_button(
                id("fetch"),
                tr!("repo_settings.remotes.fetch"),
                busy,
                move |this, window, cx| ask_fetch(this, &n1, window, cx),
                cx,
            ))
            .child(row_button(
                id("prune"),
                tr!("repo_settings.remotes.prune"),
                busy,
                move |_, window, cx| ask_prune(&n2, window, cx),
                cx,
            ))
            .child(row_button(
                id("edit"),
                tr!("repo_settings.remotes.edit"),
                busy,
                move |this, window, cx| open_form(this, Some(r3.clone()), window, cx),
                cx,
            ))
            .child(row_button(
                id("delete"),
                tr!("repo_settings.remotes.delete"),
                busy,
                move |this, window, cx| ask_delete(this, &r4, window, cx),
                cx,
            ))
    };
    v_flex()
        .id(SharedString::from(id("row")))
        .test_support()
        .gap_1()
        .p_2()
        .border_1()
        .border_color(theme.border)
        .rounded_md()
        .when(hidden, |d| d.opacity(0.7))
        .child(
            h_flex()
                .justify_between()
                .gap_2()
                .child(div().font_semibold().child(name.clone()))
                .child(buttons),
        )
        .child(url(
            tr!("repo_settings.remotes.fetch_url"),
            remote.fetch.clone().into(),
            "fetch-url",
        ))
        .child(url(tr!("repo_settings.remotes.push_url"), push, "push-url"))
        .into_any_element()
}

pub(super) fn render(this: &RepoSettings, cx: &mut Context<RepoSettings>) -> AnyElement {
    let theme = cx.theme().clone();
    let view = this.view.read(cx);
    let busy = view.is_busy();
    let hidden = view.hidden_remotes().to_vec();
    let warning = view.remote_warning().map(str::to_string);
    let mut page = v_flex().gap_4().child(super::heading(
        tr!("repo_settings.section.remotes"),
        Some(tr!("repo_settings.remotes.description")),
        cx,
    ));
    if let Some(w) = warning {
        page = page.child(
            v_flex()
                .id("repo-settings-remotes-warning")
                .test_support()
                .gap_1()
                .text_color(theme.warning)
                .child(
                    h_flex()
                        .gap_1()
                        .child(Icon::new(IconName::TriangleAlert).xsmall())
                        .child(tr!("repo_settings.remotes.warning")),
                )
                .child(div().font_family(theme.mono_font_family.clone()).child(w)),
        );
    }
    match &this.remotes.load {
        Load::Loading => {
            page = page.child(
                div()
                    .id("repo-settings-remotes-loading")
                    .test_support()
                    .text_color(theme.muted_foreground)
                    .child(tr!("repo_settings.remotes.loading")),
            );
        }
        Load::Failed(e) => {
            page = page.child(error_line(
                "repo-settings-remotes-failed",
                tr!("repo_settings.remotes.read_failed", error = e),
                theme.danger,
            ));
        }
        Load::Loaded(remotes) if remotes.is_empty() => {
            page = page.child(
                div()
                    .id("repo-settings-remotes-none")
                    .test_support()
                    .text_color(theme.muted_foreground)
                    .child(tr!("repo_settings.remotes.none")),
            );
        }
        Load::Loaded(remotes) => {
            let remotes = remotes.clone();
            for r in &remotes {
                let h = hidden.contains(&r.name);
                page = page.child(render_remote(r, h, busy, cx));
            }
        }
    }
    let mut add = Button::new("repo-settings-remote-add")
        .small()
        .label(tr!("repo_settings.remotes.add"))
        .disabled(busy || matches!(this.remotes.load, Load::Loading))
        .on_click(cx.listener(|this, _, window, cx| open_form(this, None, window, cx)));
    if busy {
        add = add.tooltip(Blocked::Busy.reason());
    }
    page.child(h_flex().child(add)).into_any_element()
}
