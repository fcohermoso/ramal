//! The Preferences window (PRD story 49). Every change is saved and applied
//! at once; a text that is not a valid value says so and changes nothing.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::radio::Radio;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use ramal_core::settings::{
    Choice, DateFormat, DateType, GraphStyle, MAX_SEARCH_DEPTH, Settings, ThemeChoice,
    format_colour, parse_colour,
};

use crate::{CloseTab, Workspace};

/// A setting that is typed.
struct Field {
    id: &'static str,
    title: &'static str,
    /// Shown while the text is not valid.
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
        title: "Graph colours",
        hint: "Colours as #rrggbb, separated by commas.",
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
        title: "Commits loaded at first",
        hint: "A number from 1.",
        show: |s| s.initial_commits.to_string(),
        read: |s, text| {
            s.initial_commits = number(text, 1, i64::MAX as usize)?;
            Some(())
        },
    },
    Field {
        id: "pref-more-commits",
        title: "Commits loaded while scrolling",
        hint: "A number from 1.",
        show: |s| s.more_commits.to_string(),
        read: |s, text| {
            s.more_commits = number(text, 1, i64::MAX as usize)?;
            Some(())
        },
    },
    Field {
        id: "pref-search-depth",
        title: "Folders deep to look for repositories",
        hint: "A number from 0 to 10.",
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
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            ws: ws.downgrade(),
            settings,
            typed,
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

    fn row(title: &'static str, control: impl IntoElement, cx: &App) -> Div {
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
        title: &'static str,
        labels: &[&'static str],
        get: fn(&Settings) -> C,
        set: fn(&mut Settings, C),
        cx: &mut Context<Self>,
    ) -> Div {
        let now = get(&self.settings);
        let options = C::ALL.iter().zip(labels).map(|(&(value, name), label)| {
            Radio::new(SharedString::from(format!("{id}:{name}")))
                .label(*label)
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
        label: &'static str,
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
                .child(f.hint)
        });
        let control = v_flex()
            .gap_1()
            .child(Input::new(&t.input).id(f.id))
            .children(hint);
        Self::row(f.title, control, cx)
    }
}

impl Render for Preferences {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let dates = [
            "Date and time",
            "Date only",
            "ISO date and time",
            "ISO date only",
            "Relative",
        ];
        let columns = h_flex()
            .gap_4()
            .child(self.check(
                "pref-column-date",
                "Date",
                |s| s.columns.date,
                |s, on| s.columns.date = on,
                cx,
            ))
            .child(self.check(
                "pref-column-author",
                "Author",
                |s| s.columns.author,
                |s, on| s.columns.author = on,
                cx,
            ))
            .child(self.check(
                "pref-column-commit",
                "Commit",
                |s| s.columns.commit,
                |s, on| s.columns.commit = on,
                cx,
            ));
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
                "Theme",
                &["As the system", "Light", "Dark"],
                |s| s.theme,
                |s, v| s.theme = v,
                cx,
            ))
            .child(self.choice::<DateFormat>(
                "pref-date-format",
                "Date format",
                &dates,
                |s| s.date_format,
                |s, v| s.date_format = v,
                cx,
            ))
            .child(self.choice::<DateType>(
                "pref-date-type",
                "Date shown",
                &["Author date", "Commit date"],
                |s| s.date_type,
                |s, v| s.date_type = v,
                cx,
            ))
            .child(self.choice::<GraphStyle>(
                "pref-graph-style",
                "Graph style",
                &["Rounded", "Angular"],
                |s| s.graph_style,
                |s, v| s.graph_style = v,
                cx,
            ))
            .child(self.field(COLOURS, cx))
            .child(Self::row(
                "Columns, unless the repository has its own",
                columns,
                cx,
            ))
            .child(self.field(INITIAL, cx))
            .child(self.field(MORE, cx))
            .child(self.field(DEPTH, cx))
            .child(self.check(
                "pref-centre-detail",
                "Centre the detail of a commit when it opens",
                |s| s.centre_detail,
                |s, on| s.centre_detail = on,
                cx,
            ))
            .child(self.check(
                "pref-show-uncommitted",
                "Show uncommitted changes",
                |s| s.show_uncommitted,
                |s, on| s.show_uncommitted = on,
                cx,
            ))
            .child(self.check(
                "pref-only-current-branch",
                "Show only the current branch when a repository opens",
                |s| s.only_current_branch,
                |s, on| s.only_current_branch = on,
                cx,
            ))
    }
}
