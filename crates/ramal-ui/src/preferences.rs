//! The Preferences window (PRD story 49). Every change is saved and applied
//! at once; a text that is not a valid value says so and changes nothing.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::radio::Radio;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use ramal_core::settings::{
    Choice, DateFormat, DateType, DetailPosition, FileView, GraphStyle, LanguageChoice,
    MAX_SEARCH_DEPTH, Settings, ThemeChoice, format_colour, parse_colour,
};

use crate::i18n::{after_restart, tr};
use crate::issue_linking::{IssueFields, Typed as IssueTyped};
use crate::{CloseTab, Workspace};

/// A setting that is typed.
struct Field {
    id: &'static str,
    /// The keys of its name and of what is shown while the text is not valid.
    title: &'static str,
    hint: &'static str,
    show: fn(&Settings) -> String,
    /// `None` if the text is not valid.
    read: fn(&mut Settings, &str) -> Option<()>,
}

fn number(text: &str, min: usize, max: usize) -> Option<usize> {
    let n = text.trim().parse().ok()?;
    (min..=max).contains(&n).then_some(n)
}

const COLOURS: usize = 0;
const INITIAL: usize = 1;
const MORE: usize = 2;
const DEPTH: usize = 3;

const FIELDS: [Field; 4] = [
    Field {
        id: "pref-graph-colours",
        title: "prefs.graph_colours",
        hint: "prefs.graph_colours_hint",
        show: |s| {
            let all: Vec<_> = s.graph_colours.iter().map(|c| format_colour(*c)).collect();
            all.join(", ")
        },
        read: |s, text| {
            s.graph_colours = text.split(',').map(parse_colour).collect::<Option<_>>()?;
            Some(())
        },
    },
    Field {
        id: "pref-initial-commits",
        title: "prefs.initial_commits",
        hint: "prefs.commits_hint",
        show: |s| s.initial_commits.to_string(),
        read: |s, text| {
            s.initial_commits = number(text, 1, i64::MAX as usize)?;
            Some(())
        },
    },
    Field {
        id: "pref-more-commits",
        title: "prefs.more_commits",
        hint: "prefs.commits_hint",
        show: |s| s.more_commits.to_string(),
        read: |s, text| {
            s.more_commits = number(text, 1, i64::MAX as usize)?;
            Some(())
        },
    },
    Field {
        id: "pref-search-depth",
        title: "prefs.search_depth",
        hint: "prefs.search_depth_hint",
        show: |s| s.search_depth.to_string(),
        read: |s, text| {
            s.search_depth = number(text, 0, MAX_SEARCH_DEPTH)?;
            Some(())
        },
    },
];

struct Typed {
    input: Entity<InputState>,
    invalid: bool,
    _sub: Subscription,
}

pub(crate) struct Preferences {
    ws: WeakEntity<Workspace>,
    /// As the workspace has them.
    settings: Settings,
    typed: Vec<Typed>,
    /// The global issue linking (PRD 04, story 18).
    issues: IssueFields,
    focus: FocusHandle,
    _subs: Vec<Subscription>,
}

impl Preferences {
    pub(crate) fn new(ws: &Entity<Workspace>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = ws.read(cx).settings().clone();
        let typed = FIELDS
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let value = (f.show)(&settings);
                let input = cx.new(|cx| InputState::new(window, cx).default_value(value));
                let sub = cx.subscribe_in(
                    &input,
                    window,
                    move |this: &mut Self, input, e: &InputEvent, window, cx| {
                        if matches!(e, InputEvent::Change) {
                            let text = input.read(cx).value().to_string();
                            this.typed(i, &text, window, cx);
                        }
                    },
                );
                Typed {
                    input,
                    invalid: false,
                    _sub: sub,
                }
            })
            .collect();
        let subs = vec![
            // "View > Graph style" changes them too.
            cx.observe(ws, |this, ws, cx| {
                this.settings = ws.read(cx).settings().clone();
                cx.notify();
            }),
            // Without the window of the tabs there is nothing to set.
            cx.observe_release_in(ws, window, |_, _, window, _| window.remove_window()),
        ];
        let issues = IssueFields::new(
            "pref-issues",
            settings.integrations.issue_linking.as_ref(),
            Self::issues_changed,
            window,
            cx,
        );
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            ws: ws.downgrade(),
            settings,
            typed,
            issues,
            focus,
            _subs: subs,
        }
    }

    fn change(
        &mut self,
        f: impl FnOnce(&mut Settings),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        f(&mut self.settings);
        let new = self.settings.clone();
        let _ = self
            .ws
            .update(cx, |ws, cx| ws.set_settings(new, window, cx));
        cx.notify();
    }

    fn typed(&mut self, i: usize, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let mut new = self.settings.clone();
        let valid = (FIELDS[i].read)(&mut new, text).is_some();
        self.typed[i].invalid = !valid;
        if valid {
            self.change(|s| *s = new, window, cx);
        }
        cx.notify();
    }

    /// A key in the global regex or URL: saved once both are valid, and
    /// taken away when both are empty (story 18).
    fn issues_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.settings.integrations.issue_linking.clone();
        let new = match self.issues.check(cx) {
            IssueTyped::Valid(l) => Some(l),
            IssueTyped::Empty => None,
            IssueTyped::Invalid => {
                cx.notify();
                return;
            }
        };
        if new != now {
            self.change(|s| s.integrations.issue_linking = new, window, cx);
        }
        cx.notify();
    }

    fn row(title: SharedString, control: impl IntoElement, cx: &App) -> Div {
        h_flex()
            .w_full()
            .items_start()
            .gap_4()
            .child(
                div()
                    .flex_none()
                    .w(px(220.))
                    .text_color(cx.theme().muted_foreground)
                    .child(title),
            )
            .child(div().flex_1().min_w_0().child(control))
    }

    /// One of a list of values: a radio button each.
    fn choice<C: Choice>(
        &self,
        id: &'static str,
        title: SharedString,
        labels: &[SharedString],
        get: fn(&Settings) -> C,
        set: fn(&mut Settings, C),
        cx: &mut Context<Self>,
    ) -> Div {
        let now = get(&self.settings);
        let options = C::ALL.iter().zip(labels).map(|(&(value, name), label)| {
            Radio::new(SharedString::from(format!("{id}:{name}")))
                .label(label.clone())
                .checked(value == now)
                .on_click(cx.listener(move |this, _: &bool, window, cx| {
                    this.change(|s| set(s, value), window, cx);
                }))
        });
        let options = h_flex().flex_wrap().gap_x_4().gap_y_1().children(options);
        Self::row(title, options, cx)
    }

    fn check(
        &self,
        id: &'static str,
        label: SharedString,
        get: fn(&Settings) -> bool,
        set: fn(&mut Settings, bool),
        cx: &mut Context<Self>,
    ) -> Checkbox {
        Checkbox::new(id)
            .label(label)
            .checked(get(&self.settings))
            .on_click(cx.listener(move |this, on: &bool, window, cx| {
                let on = *on;
                this.change(|s| set(s, on), window, cx);
            }))
    }

    fn field(&self, i: usize, cx: &App) -> Div {
        let (f, t) = (&FIELDS[i], &self.typed[i]);
        let hint = t.invalid.then(|| {
            div()
                .id(SharedString::from(format!("{}-invalid", f.id)))
                .test_support()
                .text_color(cx.theme().danger)
                .child(tr!(f.hint))
        });
        let control = v_flex()
            .gap_1()
            .child(Input::new(&t.input).id(f.id))
            .children(hint);
        Self::row(tr!(f.title), control, cx)
    }
}

impl Render for Preferences {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let dates = [
            tr!("prefs.date_time"),
            tr!("prefs.date_only"),
            tr!("prefs.iso_date_time"),
            tr!("prefs.iso_date"),
            tr!("prefs.relative"),
        ];
        let columns = h_flex()
            .gap_4()
            .child(self.check(
                "pref-column-date",
                tr!("column.date"),
                |s| s.columns.date,
                |s, on| s.columns.date = on,
                cx,
            ))
            .child(self.check(
                "pref-column-author",
                tr!("column.author"),
                |s| s.columns.author,
                |s, on| s.columns.author = on,
                cx,
            ))
            .child(self.check(
                "pref-column-commit",
                tr!("column.commit"),
                |s| s.columns.commit,
                |s, on| s.columns.commit = on,
                cx,
            ));
        let language = self.choice::<LanguageChoice>(
            "pref-language",
            tr!("prefs.language"),
            &[
                tr!("prefs.language_system"),
                tr!("prefs.language_en"),
                tr!("prefs.language_es"),
            ],
            |s| s.language,
            |s, v| s.language = v,
            cx,
        );
        // In the language chosen, for whoever does not read the current one.
        let restart = after_restart(self.settings.language).map(|next| {
            div()
                .id("pref-language-restart")
                .test_support()
                .text_color(theme.muted_foreground)
                .child(tr!("prefs.language_restart", locale = next))
        });
        v_flex()
            .id("preferences")
            .track_focus(&self.focus)
            .size_full()
            .overflow_y_scroll()
            .p_6()
            .gap_4()
            .text_sm()
            .bg(theme.background)
            .text_color(theme.foreground)
            .on_action(|_: &CloseTab, window, _| window.remove_window())
            .on_key_down(|e: &KeyDownEvent, window, _| {
                if e.keystroke.key == "escape" {
                    window.remove_window();
                }
            })
            .child(self.choice::<ThemeChoice>(
                "pref-theme",
                tr!("prefs.theme"),
                &[
                    tr!("prefs.theme_system"),
                    tr!("prefs.theme_light"),
                    tr!("prefs.theme_dark"),
                ],
                |s| s.theme,
                |s, v| s.theme = v,
                cx,
            ))
            .child(v_flex().gap_1().child(language).children(restart))
            .child(self.choice::<DateFormat>(
                "pref-date-format",
                tr!("prefs.date_format"),
                &dates,
                |s| s.date_format,
                |s, v| s.date_format = v,
                cx,
            ))
            .child(self.choice::<DateType>(
                "pref-date-type",
                tr!("prefs.date_type"),
                &[tr!("prefs.author_date"), tr!("prefs.commit_date")],
                |s| s.date_type,
                |s, v| s.date_type = v,
                cx,
            ))
            .child(self.choice::<GraphStyle>(
                "pref-graph-style",
                tr!("prefs.graph_style"),
                &[tr!("prefs.rounded"), tr!("prefs.angular")],
                |s| s.graph_style,
                |s, v| s.graph_style = v,
                cx,
            ))
            // How the graph and the detail show (PRD 02, stories 27-32).
            .child(self.check(
                "pref-dim-merges",
                tr!("prefs.dim_merges"),
                |s| s.presentation.dim_merges,
                |s, on| s.presentation.dim_merges = on,
                cx,
            ))
            .child(self.check(
                "pref-dim-not-head",
                tr!("prefs.dim_not_head"),
                |s| s.presentation.dim_not_head,
                |s, on| s.presentation.dim_not_head = on,
                cx,
            ))
            .child(self.check(
                "pref-combine-labels",
                tr!("prefs.combine_labels"),
                |s| s.presentation.combine_labels,
                |s, on| s.presentation.combine_labels = on,
                cx,
            ))
            .child(self.field(COLOURS, cx))
            .child(Self::row(tr!("prefs.columns"), columns, cx))
            .child(self.field(INITIAL, cx))
            .child(self.field(MORE, cx))
            .child(self.field(DEPTH, cx))
            .child(self.choice::<DetailPosition>(
                "pref-detail",
                tr!("prefs.detail_position"),
                &[tr!("prefs.detail_inline"), tr!("prefs.detail_bottom")],
                |s| s.presentation.detail,
                |s, v| s.presentation.detail = v,
                cx,
            ))
            .child(self.choice::<FileView>(
                "pref-files",
                tr!("prefs.files"),
                &[tr!("prefs.files_tree"), tr!("prefs.files_list")],
                |s| s.presentation.files,
                |s, v| s.presentation.files = v,
                cx,
            ))
            .child(self.check(
                "pref-centre-detail",
                tr!("prefs.centre_detail"),
                |s| s.centre_detail,
                |s, on| s.centre_detail = on,
                cx,
            ))
            .child(self.check(
                "pref-show-uncommitted",
                tr!("prefs.show_uncommitted"),
                |s| s.show_uncommitted,
                |s, on| s.show_uncommitted = on,
                cx,
            ))
            .child(self.check(
                "pref-only-current-branch",
                tr!("prefs.only_current_branch"),
                |s| s.only_current_branch,
                |s, on| s.only_current_branch = on,
                cx,
            ))
            .child(self.check(
                "pref-show-signature",
                tr!("prefs.show_signature"),
                |s| s.messages.signature,
                |s, on| s.messages.signature = on,
                cx,
            ))
            .child(self.check(
                "pref-shortcodes",
                tr!("prefs.shortcodes"),
                |s| s.messages.shortcodes,
                |s, on| s.messages.shortcodes = on,
                cx,
            ))
            .child(self.check(
                "pref-markdown",
                tr!("prefs.markdown"),
                |s| s.messages.markdown,
                |s, on| s.messages.markdown = on,
                cx,
            ))
            // Preferences › Integrations (PRD 04, story 18).
            .child(
                v_flex()
                    .id("pref-integrations")
                    .gap_2()
                    .pt_2()
                    .border_t_1()
                    .border_color(theme.border)
                    .child(div().text_lg().child(tr!("issue_linking.prefs_title")))
                    .child(
                        div()
                            .font_semibold()
                            .child(tr!("issue_linking.prefs_issues")),
                    )
                    .child(
                        div()
                            .text_color(theme.muted_foreground)
                            .child(tr!("issue_linking.prefs_description")),
                    )
                    .child(self.issues.render(cx)),
            )
    }
}
