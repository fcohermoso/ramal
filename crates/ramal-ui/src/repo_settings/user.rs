//! The section User (PRD 04, stories 4-6): `user.name` and `user.email` of
//! this repo and global, each saved apart, and which one applies.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{
    Disableable as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::*;
use ramal_core::identity::{IDENTITY_KEYS, Identity, Levels, Source, valid_value};
use ramal_git::{Action, ConfigLevel, ConfigScope};

use super::RepoSettings;
use crate::commands::Blocked;
use crate::i18n::{error_text, tr};

/// What was read last.
enum Load {
    Loading,
    Loaded(Identity),
    Failed(String),
}

/// A value of one key in one level.
struct Field {
    key: &'static str,
    level: ConfigLevel,
    input: Entity<InputState>,
    /// The text is not a valid value: shown, and not saved.
    invalid: bool,
    _sub: Subscription,
}

impl Field {
    fn id(&self, what: &str) -> SharedString {
        let level = match self.level {
            ConfigLevel::Local => "local",
            ConfigLevel::Global => "global",
        };
        SharedString::from(format!("repo-settings-{what}:{}:{level}", self.key))
    }
}

pub(super) struct User {
    load: Load,
    /// `user.name` local and global, then `user.email`.
    fields: Vec<Field>,
    /// A write of the panel runs: the configuration is read again when it
    /// ends.
    waiting: bool,
    _task: Option<Task<()>>,
}

impl User {
    pub(super) fn new(window: &mut Window, cx: &mut Context<RepoSettings>) -> Self {
        let mut fields = Vec::new();
        for key in IDENTITY_KEYS {
            for level in [ConfigLevel::Local, ConfigLevel::Global] {
                let input = cx.new(|cx| {
                    InputState::new(window, cx).placeholder(tr!("repo_settings.user.no_value"))
                });
                let i = fields.len();
                let sub = cx.subscribe_in(
                    &input,
                    window,
                    move |this: &mut RepoSettings, _, e: &InputEvent, window, cx| match e {
                        InputEvent::Change => {
                            this.user.fields[i].invalid = false;
                            cx.notify();
                        }
                        InputEvent::PressEnter { .. } => save(this, i, window, cx),
                        _ => {}
                    },
                );
                fields.push(Field {
                    key,
                    level,
                    input,
                    invalid: false,
                    _sub: sub,
                });
            }
        }
        Self {
            load: Load::Loading,
            fields,
            waiting: false,
            _task: None,
        }
    }

    /// What the field says now in git, `None` while it is not known.
    fn current(&self, i: usize) -> Option<Option<&str>> {
        let Load::Loaded(identity) = &self.load else {
            return None;
        };
        let f = &self.fields[i];
        Some(identity.key(f.key).get(f.level))
    }
}

/// Reads the identity again, in the background, and puts it in the fields.
pub(super) fn read(this: &mut RepoSettings, window: &mut Window, cx: &mut Context<RepoSettings>) {
    let repo = this.repo.clone();
    let read = cx
        .background_executor()
        .spawn(async move { Identity::read(&repo) });
    this.user._task = Some(cx.spawn_in(window, async move |this, cx| {
        let result = read.await;
        let _ = this.update_in(cx, |this, window, cx| {
            this.user.load = match result {
                Ok(identity) => {
                    for f in &this.user.fields {
                        let value = identity.key(f.key).get(f.level).unwrap_or_default();
                        let value = value.to_string();
                        f.input.update(cx, |s, cx| s.set_value(value, window, cx));
                    }
                    for f in &mut this.user.fields {
                        f.invalid = false;
                    }
                    Load::Loaded(identity)
                }
                Err(e) => Load::Failed(error_text(&e)),
            };
            cx.notify();
        });
    }));
}

/// The tab changed: when the write of the panel has ended, what git has
/// now is read again (story 5).
pub(super) fn view_changed(
    this: &mut RepoSettings,
    window: &mut Window,
    cx: &mut Context<RepoSettings>,
) {
    if this.user.waiting && !this.busy(cx) {
        this.user.waiting = false;
        read(this, window, cx);
    }
}

/// The write that saving field `i` needs, if any: empty removes the value
/// of its level (story 6), and nothing else is touched.
fn write_of(user: &User, i: usize, text: &str) -> Option<Action> {
    let f = &user.fields[i];
    let now = user.current(i)?;
    let (scope, key) = (f.level, f.key.to_string());
    if text.is_empty() {
        now.is_some().then_some(Action::UnsetConfig { scope, key })
    } else {
        (now != Some(text)).then(|| Action::SetConfig {
            scope,
            key,
            value: text.to_string(),
        })
    }
}

/// Saves field `i`, if it changed and is valid.
fn save(this: &mut RepoSettings, i: usize, _: &mut Window, cx: &mut Context<RepoSettings>) {
    if this.busy(cx) {
        return;
    }
    let text = this.user.fields[i]
        .input
        .read(cx)
        .value()
        .trim()
        .to_string();
    if !valid_value(&text) {
        this.user.fields[i].invalid = true;
        cx.notify();
        return;
    }
    if let Some(action) = write_of(&this.user, i, &text) {
        this.user.waiting = true;
        this.view.update(cx, |v, cx| v.run_setting(action, cx));
    }
    cx.notify();
}

/// What applies for a key, and where it comes from.
fn applied(levels: &Levels) -> SharedString {
    let Some(a) = &levels.applied else {
        return tr!("repo_settings.user.applied_none");
    };
    let value = a.value.as_str();
    match &a.from {
        Source::Local => tr!("repo_settings.user.applied_local", value = value),
        Source::Global => tr!("repo_settings.user.applied_global", value = value),
        Source::Elsewhere {
            file: Some(file), ..
        } => tr!(
            "repo_settings.user.applied_file",
            value = value,
            file = file.display()
        ),
        Source::Elsewhere {
            scope: ConfigScope::Command,
            ..
        }
        | Source::Elsewhere { file: None, .. } => {
            tr!("repo_settings.user.applied_command", value = value)
        }
    }
}

fn warning(id: SharedString, text: SharedString, colour: Hsla) -> AnyElement {
    h_flex()
        .id(id)
        .test_support()
        .gap_1()
        .text_color(colour)
        .child(Icon::new(IconName::TriangleAlert).xsmall())
        .child(text)
        .into_any_element()
}

fn render_field(
    this: &RepoSettings,
    i: usize,
    cx: &mut Context<RepoSettings>,
) -> impl IntoElement + use<> {
    let theme = cx.theme().clone();
    let user = &this.user;
    let f = &user.fields[i];
    let label = match f.level {
        ConfigLevel::Local => tr!("repo_settings.user.local"),
        ConfigLevel::Global => tr!("repo_settings.user.global"),
    };
    let text = f.input.read(cx).value().trim().to_string();
    let changed = valid_value(&text) && write_of(user, i, &text).is_some();
    let busy = this.busy(cx);
    let mut button = Button::new(f.id("save"))
        .small()
        .primary()
        .label(tr!("repo_settings.user.save"))
        .disabled(busy || !changed)
        .on_click(cx.listener(move |this, _, window, cx| save(this, i, window, cx)));
    if busy {
        button = button.tooltip(Blocked::Busy.reason());
    }
    let invalid = f.invalid.then(|| {
        warning(
            f.id("invalid"),
            tr!("repo_settings.user.invalid"),
            theme.danger,
        )
    });
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .gap_2()
                .child(
                    div()
                        .flex_none()
                        .w(px(90.))
                        .text_color(theme.muted_foreground)
                        .child(label),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(&f.input).id(f.id("input"))),
                )
                .child(button),
        )
        .children(invalid)
}

pub(super) fn render(
    this: &RepoSettings,
    _: &mut Window,
    cx: &mut Context<RepoSettings>,
) -> AnyElement {
    let theme = cx.theme().clone();
    let mut page = v_flex().gap_4().child(super::heading(
        tr!("repo_settings.section.user"),
        Some(tr!("repo_settings.user.description")),
        cx,
    ));
    let identity = match &this.user.load {
        Load::Loading => None,
        Load::Loaded(identity) => Some(identity.clone()),
        Load::Failed(e) => {
            page = page.child(warning(
                "repo-settings-user-failed".into(),
                tr!("repo_settings.user.read_failed", error = e),
                theme.danger,
            ));
            None
        }
    };
    for (k, key) in IDENTITY_KEYS.into_iter().enumerate() {
        let title = if k == 0 {
            tr!("repo_settings.user.name")
        } else {
            tr!("repo_settings.user.email")
        };
        let state = match &identity {
            None => div()
                .id(SharedString::from(format!("repo-settings-loading:{key}")))
                .test_support()
                .text_color(theme.muted_foreground)
                .child(tr!("repo_settings.user.loading"))
                .into_any_element(),
            Some(identity) => {
                let levels = identity.key(key);
                let elsewhere = matches!(
                    levels.applied.as_ref().map(|a| &a.from),
                    Some(Source::Elsewhere { .. })
                );
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .id(SharedString::from(format!("repo-settings-applied:{key}")))
                            .test_support()
                            .child(applied(levels)),
                    )
                    .children(elsewhere.then(|| {
                        warning(
                            SharedString::from(format!("repo-settings-elsewhere:{key}")),
                            tr!("repo_settings.user.elsewhere"),
                            theme.warning,
                        )
                    }))
                    .into_any_element()
            }
        };
        page = page.child(
            v_flex()
                .gap_2()
                .child(div().font_semibold().child(title))
                .child(render_field(this, 2 * k, cx))
                .child(render_field(this, 2 * k + 1, cx))
                .child(state),
        );
    }
    page.child(
        div()
            .text_color(theme.muted_foreground)
            .child(tr!("repo_settings.user.empty_hint")),
    )
    .into_any_element()
}
