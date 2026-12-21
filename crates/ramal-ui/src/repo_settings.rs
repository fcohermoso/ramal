//! "Repository Settings…" (PRD 04, story 1): a dialog over the tab with a
//! bar of sections on the left. Every change is saved and applied at
//! once, as in Preferences; what writes in git goes through the queue of
//! the tab, and a text that is not valid says so and changes nothing.
//!
//! Each section lives in its own module, with its state and its
//! rendering: this one only knows their names and where they go.

mod general;
mod issues;
mod pull_requests;
mod remotes;
mod share;
mod user;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use ramal_git::Repo;

use crate::RepoView;
use crate::i18n::tr;

/// A section of the panel, in the order of its bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    General,
    User,
    Remotes,
    Issues,
    PullRequests,
    Share,
}

impl Section {
    pub const ALL: [Section; 6] = [
        Section::General,
        Section::User,
        Section::Remotes,
        Section::Issues,
        Section::PullRequests,
        Section::Share,
    ];

    /// Its name in the ids of the elements: `repo-settings-section:<id>`
    /// in the bar and `repo-settings-<id>` for its page.
    pub fn id(self) -> &'static str {
        match self {
            Section::General => "general",
            Section::User => "user",
            Section::Remotes => "remotes",
            Section::Issues => "issues",
            Section::PullRequests => "pull-requests",
            Section::Share => "share",
        }
    }

    fn label(self) -> SharedString {
        match self {
            Section::General => tr!("repo_settings.section.general"),
            Section::User => tr!("repo_settings.section.user"),
            Section::Remotes => tr!("repo_settings.section.remotes"),
            Section::Issues => tr!("repo_settings.section.issues"),
            Section::PullRequests => tr!("repo_settings.section.pull_requests"),
            Section::Share => tr!("repo_settings.section.share"),
        }
    }
}

/// What the panel needs of its tab when it opens.
pub(crate) struct Opened {
    pub repo: Repo,
    pub folder: String,
    pub display_name: Option<String>,
    /// The issue linking that applies, and the subjects loaded for its
    /// proposal (PRD 04, stories 15 and 17).
    pub issue_linking: Option<ramal_core::integrations::IssueLinking>,
    pub subjects: Vec<String>,
}

/// The panel of one tab.
pub struct RepoSettings {
    view: Entity<RepoView>,
    /// The repo of the tab, to read its configuration.
    repo: Repo,
    section: Section,
    focus: FocusHandle,
    general: general::General,
    user: user::User,
    remotes: remotes::Remotes,
    issues: issues::Issues,
    _subs: Vec<Subscription>,
}

impl RepoSettings {
    /// For the tab `view`, which is being updated: what the panel needs of
    /// it comes apart.
    pub(crate) fn new(
        view: Entity<RepoView>,
        mut opened: Opened,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let general = general::General::new(&opened, window, cx);
        let user = user::User::new(window, cx);
        let issues = issues::Issues::new(&opened, window, cx);
        let subjects = std::mem::take(&mut opened.subjects);
        // The View menu, the end of an action and the display name change
        // what the panel shows.
        let subs = vec![
            cx.observe_in(&view, window, |this: &mut Self, _, window, cx| {
                user::view_changed(this, window, cx);
                remotes::view_changed(this, window, cx);
                issues::view_changed(this, window, cx);
                cx.notify();
            }),
        ];
        let mut this = Self {
            view,
            repo: opened.repo,
            section: Section::General,
            focus: cx.focus_handle(),
            general,
            user,
            remotes: remotes::Remotes::new(),
            issues,
            _subs: subs,
        };
        // The identity is read once on opening, and after each write: the
        // global file is not watched.
        user::read(&mut this, window, cx);
        remotes::read(&mut this, window, cx);
        issues::read(&mut this, subjects, cx);
        this
    }

    pub(crate) fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus, cx);
    }

    /// The section shown.
    pub fn section(&self) -> Section {
        self.section
    }

    pub fn show(&mut self, section: Section, cx: &mut Context<Self>) {
        self.section = section;
        cx.notify();
    }

    /// Another action runs in the tab: what writes in git waits.
    fn busy(&self, cx: &App) -> bool {
        self.view.read(cx).is_busy()
    }

    fn render_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        v_flex()
            .id("repo-settings-bar")
            .flex_none()
            .w(px(170.))
            .gap_0p5()
            .pr_2()
            .border_r_1()
            .border_color(theme.border)
            .children(Section::ALL.into_iter().map(|s| {
                let shown = s == self.section;
                div()
                    .id(SharedString::from(format!(
                        "repo-settings-section:{}",
                        s.id()
                    )))
                    .test_support()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .when(shown, |d| d.bg(theme.secondary_active))
                    .when(!shown, |d| d.hover(|d| d.bg(theme.secondary_hover)))
                    .child(s.label())
                    .on_click(cx.listener(move |this, _, _, cx| this.show(s, cx)))
            }))
    }
}

/// The title and the description of a section.
fn heading(title: SharedString, description: Option<SharedString>, cx: &App) -> Div {
    v_flex()
        .gap_1()
        .child(div().text_lg().child(title))
        .children(description.map(|d| div().text_color(cx.theme().muted_foreground).child(d)))
}

/// A section that is still empty.
fn empty(section: Section, cx: &App) -> AnyElement {
    v_flex()
        .gap_4()
        .child(heading(section.label(), None, cx))
        .child(
            div()
                .text_color(cx.theme().muted_foreground)
                .child(tr!("repo_settings.empty")),
        )
        .into_any_element()
}

impl Render for RepoSettings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = match self.section {
            Section::General => general::render(self, cx),
            Section::User => user::render(self, window, cx),
            Section::Remotes => remotes::render(self, cx),
            Section::Issues => issues::render(self, cx),
            Section::PullRequests => pull_requests::render(self, cx),
            Section::Share => share::render(self, cx),
        };
        h_flex()
            .id("repo-settings")
            .test_support()
            .track_focus(&self.focus)
            .w_full()
            .h(px(480.))
            .items_start()
            .gap_4()
            .text_sm()
            .child(self.render_bar(cx))
            .child(
                div()
                    .id(SharedString::from(format!(
                        "repo-settings-{}",
                        self.section.id()
                    )))
                    .test_support()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .pr_2()
                    .child(page),
            )
    }
}
