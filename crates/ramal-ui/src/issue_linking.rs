//! What the views share of issue linking (PRD 04, stories 15-21): the two
//! fields of a regex and its URL, validated as they are typed, for the
//! Issues section of the repository settings and for Preferences ›
//! Integrations, and the only way the integrations open the browser.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::notification::{Notification, NotificationType};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use ramal_core::integrations::{IssueError, IssueLinking, Source, openable};

use crate::i18n::tr;

/// Opens `url` in the browser if it is `http(s)` (story 21); if not, says
/// why and opens nothing.
pub(crate) fn open_url(url: &str, window: &mut Window, cx: &mut App) {
    match openable(url) {
        Some(url) => cx.open_url(url),
        None => not_openable(window, cx),
    }
}

/// Says that a URL is not opened because it is not `http(s)`.
pub(crate) fn not_openable(window: &mut Window, cx: &mut App) {
    let note = Notification::new()
        .with_type(NotificationType::Error)
        .id::<NotOpenable>()
        .content(|_, _, _| {
            div()
                .id("url-not-openable")
                .test_support()
                .text_sm()
                .child(tr!("issue_linking.not_openable"))
                .into_any_element()
        });
    window.push_notification(note, cx);
}

/// The note of a URL that is not opened: one at a time.
struct NotOpenable;

/// Why a linking is not valid, in the language of the UI.
pub(crate) fn error_text(e: &IssueError) -> SharedString {
    match e {
        IssueError::Regex(why) => tr!("issue_linking.error_regex", error = why),
        IssueError::NoGroups => tr!("issue_linking.error_no_groups"),
        IssueError::NotHttp => tr!("issue_linking.error_not_http"),
        IssueError::NoGroupInUrl => tr!("issue_linking.error_no_group_in_url"),
        IssueError::MissingGroup(n) => tr!("issue_linking.error_missing_group", number = n),
    }
}

/// Where what applies comes from (story 15).
pub(crate) fn source_text(source: Source) -> SharedString {
    match source {
        Source::Local => tr!("issue_linking.source_local"),
        Source::RamalToml => tr!("issue_linking.source_ramal_toml"),
        Source::GitGraphJson => tr!("issue_linking.source_git_graph"),
        Source::Global => tr!("issue_linking.source_global"),
        Source::None => tr!("issue_linking.source_none"),
    }
}

/// What the two fields say now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Typed {
    /// Both empty.
    Empty,
    Valid(IssueLinking),
    Invalid,
}

/// The regex and the URL of an issue linking, with the error of each one
/// under it (story 16).
pub(crate) struct IssueFields {
    /// `pref-issues` or `repo-settings-issues`: `<id>-regex`, `<id>-url`
    /// and `<id>-regex-error`, `<id>-url-error`.
    id: &'static str,
    regex: Entity<InputState>,
    url: Entity<InputState>,
    error: Option<IssueError>,
    _subs: [Subscription; 2],
}

impl IssueFields {
    /// With `value` in them; `changed` runs at every key in either field.
    pub(crate) fn new<T: 'static>(
        id: &'static str,
        value: Option<&IssueLinking>,
        changed: fn(&mut T, &mut Window, &mut Context<T>),
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> Self {
        let (regex, url) = value.map_or((String::new(), String::new()), |l| {
            (l.regex.clone(), l.url.clone())
        });
        let regex = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(r"#(\d+)")
                .default_value(regex)
        });
        let url = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("https://github.com/owner/repo/issues/$1")
                .default_value(url)
        });
        let on = |input: &Entity<InputState>, window: &mut Window, cx: &mut Context<T>| {
            cx.subscribe_in(input, window, move |this, _, e: &InputEvent, window, cx| {
                if matches!(e, InputEvent::Change) {
                    changed(this, window, cx);
                }
            })
        };
        let subs = [on(&regex, window, cx), on(&url, window, cx)];
        Self {
            id,
            regex,
            url,
            error: None,
            _subs: subs,
        }
    }

    /// What the fields say, checked; the error shows under its field.
    pub(crate) fn check(&mut self, cx: &App) -> Typed {
        let linking = self.value(cx);
        if linking.regex.is_empty() && linking.url.is_empty() {
            self.error = None;
            return Typed::Empty;
        }
        match linking.compile() {
            Ok(_) => {
                self.error = None;
                Typed::Valid(linking)
            }
            Err(e) => {
                self.error = Some(e);
                Typed::Invalid
            }
        }
    }

    /// What the fields say, without spaces around.
    pub(crate) fn value(&self, cx: &App) -> IssueLinking {
        IssueLinking {
            regex: self.regex.read(cx).value().trim().to_string(),
            url: self.url.read(cx).value().trim().to_string(),
        }
    }

    /// Puts `value` in the fields, without errors.
    pub(crate) fn fill(&mut self, value: Option<&IssueLinking>, window: &mut Window, cx: &mut App) {
        let (regex, url) = value.map_or((String::new(), String::new()), |l| {
            (l.regex.clone(), l.url.clone())
        });
        self.regex
            .update(cx, |s, cx| s.set_value(regex, window, cx));
        self.url.update(cx, |s, cx| s.set_value(url, window, cx));
        self.error = None;
    }

    fn row(&self, what: &str, title: SharedString, input: &Entity<InputState>, cx: &App) -> Div {
        let theme = cx.theme();
        let error = self
            .error
            .as_ref()
            .filter(|e| e.in_regex() == (what == "regex"))
            .map(|e| {
                div()
                    .id(SharedString::from(format!("{}-{what}-error", self.id)))
                    .test_support()
                    .text_color(theme.danger)
                    .child(error_text(e))
            });
        h_flex()
            .w_full()
            .items_start()
            .gap_4()
            .child(
                div()
                    .flex_none()
                    .w(px(60.))
                    .text_color(theme.muted_foreground)
                    .child(title),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(Input::new(input).id(SharedString::from(format!("{}-{what}", self.id))))
                    .children(error),
            )
    }

    pub(crate) fn render(&self, cx: &App) -> Div {
        v_flex()
            .gap_2()
            .child(self.row("regex", tr!("issue_linking.regex"), &self.regex, cx))
            .child(self.row("url", tr!("issue_linking.url"), &self.url, cx))
    }
}
