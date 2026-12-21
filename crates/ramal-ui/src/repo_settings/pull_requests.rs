//! The section Pull requests of the repository settings (PRD 04, stories
//! 22-26): the configuration that applies, a line per field and where it
//! comes from, "Set Up…" or "Edit…" with its form, and "Use Inherited".
//!
//! The form is a dialog over the panel. Picking a remote fills the host
//! and its owner and repo from its URL, and guesses the provider by the
//! host; everything stays editable. Saving writes this repo, never git.

use std::collections::BTreeMap;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{Select, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::{
    Disableable as _, Icon, IconName, IndexPath, Sizable as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::*;
use ramal_core::integrations::{Provider, PullRequestConfig, RemoteUrl, default_branch, openable};
use ramal_core::remotes::Remote;
use ramal_git::{RefKind, Repo, split_remote_branch};

use super::{RepoSettings, Section};
use crate::RepoView;
use crate::i18n::tr;
use crate::issue_linking::source_text;

/// A line of a dropdown: what it stands for, by its place in a list.
#[derive(Clone, Debug)]
pub(super) struct Choice {
    value: usize,
    title: SharedString,
}

impl SelectItem for Choice {
    type Value = usize;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn value(&self) -> &usize {
        &self.value
    }
}

fn choices(titles: impl IntoIterator<Item = SharedString>) -> Vec<Choice> {
    titles
        .into_iter()
        .enumerate()
        .map(|(value, title)| Choice { value, title })
        .collect()
}

type Dropdown = Entity<SelectState<Vec<Choice>>>;

/// The providers of the dropdown: the three of the original Git Graph,
/// those of Preferences and the custom one saved, if Preferences no longer
/// have it.
fn providers(view: &RepoView, saved: Option<&Provider>) -> Vec<Provider> {
    let mut list = vec![Provider::GitHub, Provider::GitLab, Provider::Bitbucket];
    list.extend(view.custom_providers().iter().map(|p| p.provider()));
    if let Some(p @ Provider::Custom { name, .. }) = saved
        && !list.iter().any(|q| q.name() == name)
    {
        list.push(p.clone());
    }
    list
}

/// The form to set up the creation of pull requests (story 23).
pub(super) struct PullRequestForm {
    view: Entity<RepoView>,
    remotes: Vec<Remote>,
    providers: Vec<Provider>,
    /// The remote branches of each remote, once read.
    branches: Option<BTreeMap<String, Vec<String>>>,
    provider: Dropdown,
    source: Dropdown,
    /// The remotes and, last, "Not a remote".
    dest: Dropdown,
    /// The branches of the destination remote, when it has any.
    branch_list: Dropdown,
    host: Entity<InputState>,
    source_owner: Entity<InputState>,
    source_repo: Entity<InputState>,
    dest_owner: Entity<InputState>,
    dest_repo: Entity<InputState>,
    project_id: Entity<InputState>,
    /// The destination branch typed: when the destination is not a remote
    /// or has no branches.
    dest_branch: Entity<InputState>,
    /// Save was pressed: what is missing shows.
    tried: bool,
    _subs: Vec<Subscription>,
    _task: Option<Task<()>>,
}

/// What the form says is wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Missing {
    Provider,
    Host,
    Source,
    Dest,
    ProjectId,
    Branch,
}

impl PullRequestForm {
    fn new(
        view: Entity<RepoView>,
        repo: Repo,
        remotes: Vec<Remote>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let v = view.read(cx);
        let saved = v.applied_pull_requests().0.cloned();
        let providers = providers(v, saved.as_ref().map(|c| &c.provider));
        let names: Vec<&str> = remotes.iter().map(|r| r.name.as_str()).collect();
        let position = |name: &str| names.iter().position(|n| *n == name);
        // The saved ones, or `origin` and `upstream` as the original does.
        let source_ix = saved
            .as_ref()
            .and_then(|c| position(&c.source_remote))
            .or_else(|| position("origin"))
            .unwrap_or(0);
        let dest_ix = match &saved {
            Some(c) => match &c.dest_remote {
                Some(d) => position(d).unwrap_or(source_ix),
                None => names.len(),
            },
            None => position("upstream").unwrap_or(source_ix),
        };
        let provider_ix = saved
            .as_ref()
            .and_then(|c| providers.iter().position(|p| p.name() == c.provider.name()));

        let dropdown = |items: Vec<Choice>,
                        selected: Option<usize>,
                        window: &mut Window,
                        cx: &mut Context<Self>| {
            cx.new(|cx| SelectState::new(items, selected.map(IndexPath::new), window, cx))
        };
        let provider = dropdown(
            choices(providers.iter().map(|p| p.name().to_string().into())),
            provider_ix,
            window,
            cx,
        );
        let remote_titles = || names.iter().map(|n| SharedString::from(n.to_string()));
        let source = dropdown(choices(remote_titles()), Some(source_ix), window, cx);
        let dest = dropdown(
            choices(remote_titles().chain([tr!("pull_requests.not_a_remote")])),
            Some(dest_ix),
            window,
            cx,
        );
        let branch_list = dropdown(Vec::new(), None, window, cx);
        let input = |placeholder: &str, window: &mut Window, cx: &mut Context<Self>| {
            let placeholder = SharedString::from(placeholder.to_string());
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let host = input("https://github.com", window, cx);
        let source_owner = input("owner", window, cx);
        let source_repo = input("repo", window, cx);
        let dest_owner = input("owner", window, cx);
        let dest_repo = input("repo", window, cx);
        let project_id = input("1234", window, cx);
        let dest_branch = input("main", window, cx);

        let mut subs = Vec::new();
        subs.push(cx.subscribe_in(
            &provider,
            window,
            |_: &mut Self, _, _: &SelectEvent<Vec<Choice>>, _, cx| cx.notify(),
        ));
        subs.push(cx.subscribe_in(
            &source,
            window,
            |this: &mut Self, _, e: &SelectEvent<Vec<Choice>>, window, cx| {
                if let SelectEvent::Confirm(Some(ix)) = e {
                    this.source_picked(*ix, window, cx);
                }
            },
        ));
        subs.push(cx.subscribe_in(
            &dest,
            window,
            |this: &mut Self, _, e: &SelectEvent<Vec<Choice>>, window, cx| {
                if let SelectEvent::Confirm(Some(ix)) = e {
                    this.dest_picked(*ix, None, window, cx);
                }
            },
        ));
        for i in [
            &host,
            &source_owner,
            &source_repo,
            &dest_owner,
            &dest_repo,
            &project_id,
            &dest_branch,
        ] {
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

        let mut this = Self {
            view,
            remotes,
            providers,
            branches: None,
            provider,
            source,
            dest,
            branch_list,
            host,
            source_owner,
            source_repo,
            dest_owner,
            dest_repo,
            project_id,
            dest_branch,
            tried: false,
            _subs: subs,
            _task: None,
        };
        match &saved {
            Some(c) => {
                let set = |i: &Entity<InputState>, v: &str, window: &mut Window, cx: &mut App| {
                    let v = v.to_string();
                    i.update(cx, |s, cx| s.set_value(v, window, cx));
                };
                set(&this.host, &c.host, window, cx);
                set(&this.source_owner, &c.source_owner, window, cx);
                set(&this.source_repo, &c.source_repo, window, cx);
                set(&this.dest_owner, &c.dest_owner, window, cx);
                set(&this.dest_repo, &c.dest_repo, window, cx);
                set(&this.project_id, &c.dest_project_id, window, cx);
                set(&this.dest_branch, &c.dest_branch, window, cx);
            }
            None => {
                if !this.remotes.is_empty() {
                    this.source_picked(source_ix, window, cx);
                    this.dest_picked(dest_ix, None, window, cx);
                }
            }
        }
        this.read_branches(repo, saved.map(|c| c.dest_branch), window, cx);
        this
    }

    /// The remote branches of every remote, in the background; then the
    /// destination branch is picked among those of its remote.
    fn read_branches(
        &mut self,
        repo: Repo,
        saved: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let names: Vec<String> = self.remotes.iter().map(|r| r.name.clone()).collect();
        let read = cx.background_executor().spawn(async move {
            let mut by_remote: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for r in repo.refs().map(|r| r.refs).unwrap_or_default() {
                if r.kind != RefKind::Remote {
                    continue;
                }
                if let Some((remote, branch)) = split_remote_branch(&r.name, &names) {
                    by_remote
                        .entry(remote.to_string())
                        .or_default()
                        .push(branch.to_string());
                }
            }
            by_remote
        });
        self._task = Some(cx.spawn_in(window, async move |this, cx| {
            let branches = read.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.branches = Some(branches);
                let ix = this.dest.read(cx).selected_value().copied();
                if let Some(ix) = ix {
                    let keep = saved.or_else(|| Some(this.typed_branch(cx)));
                    this.list_branches(ix, keep.filter(|b| !b.is_empty()), window, cx);
                }
                cx.notify();
            });
        }));
    }

    fn typed(input: &Entity<InputState>, cx: &App) -> String {
        input.read(cx).value().trim().to_string()
    }

    fn typed_branch(&self, cx: &App) -> String {
        Self::typed(&self.dest_branch, cx)
    }

    fn set(&self, input: &Entity<InputState>, value: &str, window: &mut Window, cx: &mut App) {
        let value = value.to_string();
        input.update(cx, |s, cx| s.set_value(value, window, cx));
    }

    /// The URL of a remote, as far as its web pages care.
    fn remote_url(&self, ix: usize) -> Option<RemoteUrl> {
        self.remotes
            .get(ix)
            .and_then(|r| RemoteUrl::parse(&r.fetch))
    }

    /// A source remote picked: its host, owner and repo, and the provider
    /// its host names, if any.
    fn source_picked(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let url = self.remote_url(ix);
        let (host, owner, repo) = url
            .as_ref()
            .map(|u| (u.host_root(), u.owner.clone(), u.repo.clone()))
            .unwrap_or_default();
        self.set(&self.host, &host, window, cx);
        self.set(&self.source_owner, &owner, window, cx);
        self.set(&self.source_repo, &repo, window, cx);
        if let Some(guess) = url.and_then(|u| Provider::guess(&u.host))
            && let Some(p) = self.providers.iter().position(|p| *p == guess)
        {
            self.provider.update(cx, |s, cx| {
                s.set_selected_index(Some(IndexPath::new(p)), window, cx)
            });
        }
        cx.notify();
    }

    /// A destination picked: its owner and repo, and its branches to pick
    /// from. "Not a remote" empties them.
    fn dest_picked(
        &mut self,
        ix: usize,
        keep: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (owner, repo) = self
            .remote_url(ix)
            .map(|u| (u.owner, u.repo))
            .unwrap_or_default();
        self.set(&self.dest_owner, &owner, window, cx);
        self.set(&self.dest_repo, &repo, window, cx);
        self.list_branches(ix, keep, window, cx);
    }

    /// The branches of the destination `ix` to pick from, with `keep` or
    /// the one it suggests.
    fn list_branches(
        &mut self,
        ix: usize,
        keep: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut branches = self.dest_branches(ix);
        if let Some(k) = &keep
            && !branches.is_empty()
            && !branches.contains(k)
        {
            branches.push(k.clone());
        }
        let picked = keep.clone().unwrap_or_else(|| default_branch(&branches));
        let at = branches.iter().position(|b| *b == picked);
        let items = choices(branches.iter().map(|b| SharedString::from(b.clone())));
        self.branch_list.update(cx, |s, cx| {
            s.set_items(items, window, cx);
            s.set_selected_index(at.map(IndexPath::new), window, cx);
        });
        if keep.is_none() {
            self.set(&self.dest_branch, &picked, window, cx);
        }
        cx.notify();
    }

    /// The branches of the destination `ix`; none for "Not a remote" or
    /// while they are read.
    fn dest_branches(&self, ix: usize) -> Vec<String> {
        let (Some(remote), Some(all)) = (self.remotes.get(ix), &self.branches) else {
            return Vec::new();
        };
        all.get(&remote.name).cloned().unwrap_or_default()
    }

    fn selected_provider(&self, cx: &App) -> Option<Provider> {
        let ix = self.provider.read(cx).selected_value().copied()?;
        self.providers.get(ix).cloned()
    }

    /// The destination branch: picked from the list of its remote, or
    /// typed.
    fn branch(&self, cx: &App) -> String {
        let Some(dest) = self.dest.read(cx).selected_value().copied() else {
            return self.typed_branch(cx);
        };
        let mut branches = self.dest_branches(dest);
        if branches.is_empty() {
            return self.typed_branch(cx);
        }
        let typed = self.typed_branch(cx);
        if !typed.is_empty() && !branches.contains(&typed) {
            branches.push(typed);
        }
        self.branch_list
            .read(cx)
            .selected_value()
            .and_then(|ix| branches.get(*ix).cloned())
            .unwrap_or_default()
    }

    /// The configuration the form says, or what is missing.
    fn config(&self, cx: &App) -> Result<PullRequestConfig, Vec<Missing>> {
        let mut missing = Vec::new();
        let provider = self.selected_provider(cx);
        if provider.is_none() {
            missing.push(Missing::Provider);
        }
        let host = Self::typed(&self.host, cx);
        let host = host.trim_end_matches('/').to_string();
        if openable(&host).is_none() {
            missing.push(Missing::Host);
        }
        let source_ix = self.source.read(cx).selected_value().copied();
        let source_remote = source_ix
            .and_then(|i| self.remotes.get(i))
            .map(|r| r.name.clone());
        let (source_owner, source_repo) = (
            Self::typed(&self.source_owner, cx),
            Self::typed(&self.source_repo, cx),
        );
        if source_remote.is_none() || source_owner.is_empty() || source_repo.is_empty() {
            missing.push(Missing::Source);
        }
        let dest_remote = self
            .dest
            .read(cx)
            .selected_value()
            .and_then(|i| self.remotes.get(*i))
            .map(|r| r.name.clone());
        let (dest_owner, dest_repo) = (
            Self::typed(&self.dest_owner, cx),
            Self::typed(&self.dest_repo, cx),
        );
        if dest_owner.is_empty() || dest_repo.is_empty() {
            missing.push(Missing::Dest);
        }
        let gitlab = provider == Some(Provider::GitLab);
        let project_id = if gitlab {
            Self::typed(&self.project_id, cx)
        } else {
            String::new()
        };
        if !project_id.bytes().all(|b| b.is_ascii_digit()) {
            missing.push(Missing::ProjectId);
        }
        let dest_branch = self.branch(cx);
        if dest_branch.is_empty() {
            missing.push(Missing::Branch);
        }
        match (provider, source_remote) {
            (Some(provider), Some(source_remote)) if missing.is_empty() => Ok(PullRequestConfig {
                provider,
                source_remote,
                dest_remote,
                host,
                source_owner,
                source_repo,
                dest_owner,
                dest_repo,
                dest_project_id: project_id,
                dest_branch,
            }),
            _ => Err(missing),
        }
    }

    fn missing(&self, cx: &App) -> Vec<Missing> {
        if !self.tried {
            return Vec::new();
        }
        self.config(cx).err().unwrap_or_default()
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tried = true;
        cx.notify();
        let Ok(config) = self.config(cx) else {
            return;
        };
        window.close_dialog(cx);
        self.view
            .update(cx, |v, cx| v.set_pull_requests(Some(config), cx));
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

impl Render for PullRequestForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let missing = self.missing(cx);
        let error = |m: Missing, id: &'static str, text: SharedString| {
            missing
                .contains(&m)
                .then(|| error_line(id, text, theme.danger))
        };
        let label = |text: SharedString| {
            div()
                .flex_none()
                .w(px(130.))
                .text_color(theme.muted_foreground)
                .child(text)
        };
        let row = |text: SharedString, control: AnyElement| {
            h_flex()
                .w_full()
                .gap_3()
                .child(label(text))
                .child(div().flex_1().min_w_0().child(control))
        };
        let input =
            |i: &Entity<InputState>, id: &'static str| Input::new(i).id(id).into_any_element();
        let pair = |a: AnyElement, b: AnyElement| {
            h_flex()
                .gap_2()
                .child(div().flex_1().child(a))
                .child(div().text_color(theme.muted_foreground).child("/"))
                .child(div().flex_1().child(b))
                .into_any_element()
        };
        let gitlab = self.selected_provider(cx) == Some(Provider::GitLab);
        let dest_ix = self.dest.read(cx).selected_value().copied();
        let listed = dest_ix.is_some_and(|ix| !self.dest_branches(ix).is_empty());
        let branch = if listed {
            Select::new(&self.branch_list)
                .id("pr-form-branch-list")
                .into_any_element()
        } else {
            input(&self.dest_branch, "pr-form-branch")
        };
        v_flex()
            .id("pr-form")
            .test_support()
            .gap_3()
            .text_sm()
            .child(row(
                tr!("pull_requests.provider"),
                Select::new(&self.provider)
                    .id("pr-form-provider")
                    .placeholder(tr!("pull_requests.pick_provider"))
                    .into_any_element(),
            ))
            .children(error(
                Missing::Provider,
                "pr-form-error-provider",
                tr!("pull_requests.error_provider"),
            ))
            .child(row(
                tr!("pull_requests.source_remote"),
                Select::new(&self.source)
                    .id("pr-form-source")
                    .into_any_element(),
            ))
            .child(row(
                tr!("pull_requests.dest_remote"),
                Select::new(&self.dest)
                    .id("pr-form-dest")
                    .into_any_element(),
            ))
            .child(row(
                tr!("pull_requests.host"),
                input(&self.host, "pr-form-host"),
            ))
            .children(error(
                Missing::Host,
                "pr-form-error-host",
                tr!("pull_requests.error_host"),
            ))
            .child(row(
                tr!("pull_requests.source_repo"),
                pair(
                    input(&self.source_owner, "pr-form-source-owner"),
                    input(&self.source_repo, "pr-form-source-repo"),
                ),
            ))
            .children(error(
                Missing::Source,
                "pr-form-error-source",
                tr!("pull_requests.error_source"),
            ))
            .child(row(
                tr!("pull_requests.dest_repo"),
                pair(
                    input(&self.dest_owner, "pr-form-dest-owner"),
                    input(&self.dest_repo, "pr-form-dest-repo"),
                ),
            ))
            .children(error(
                Missing::Dest,
                "pr-form-error-dest",
                tr!("pull_requests.error_dest"),
            ))
            .children(gitlab.then(|| {
                row(
                    tr!("pull_requests.project_id"),
                    input(&self.project_id, "pr-form-project-id"),
                )
            }))
            .children(error(
                Missing::ProjectId,
                "pr-form-error-project-id",
                tr!("pull_requests.error_project_id"),
            ))
            .child(row(tr!("pull_requests.dest_branch"), branch))
            .children(error(
                Missing::Branch,
                "pr-form-error-branch",
                tr!("pull_requests.error_branch"),
            ))
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("pr-form-cancel")
                            .label(tr!("common.cancel"))
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("pr-form-save")
                            .primary()
                            .label(tr!("pull_requests.save"))
                            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
                    ),
            )
    }
}

/// "Set Up…" or "Edit…": the form over the panel.
fn open_form(this: &mut RepoSettings, window: &mut Window, cx: &mut Context<RepoSettings>) {
    let Some(remotes) = this.remotes.loaded().map(<[Remote]>::to_vec) else {
        return;
    };
    if remotes.is_empty() {
        return;
    }
    let (view, repo) = (this.view.clone(), this.repo.clone());
    let form = cx.new(|cx| PullRequestForm::new(view, repo, remotes, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(560.))
            .title(tr!("pull_requests.form_title"))
            .child(form.clone())
    });
}

/// "Use Inherited": asks, then this repo has no configuration of its own.
fn ask_inherit(this: &mut RepoSettings, window: &mut Window, cx: &mut Context<RepoSettings>) {
    let view = this.view.downgrade();
    window.open_alert_dialog(cx, move |alert, _, _| {
        let view = view.clone();
        alert
            .title(tr!("pull_requests.inherit_title"))
            .description(
                div()
                    .id("pr-inherit-ask")
                    .test_support()
                    .child(tr!("pull_requests.inherit_ask")),
            )
            .footer(
                DialogFooter::new()
                    .child(
                        Button::new("pr-inherit-cancel")
                            .label(tr!("common.cancel"))
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("pr-inherit-ok")
                            .primary()
                            .label(tr!("pull_requests.inherit_ok"))
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                let _ = view.update(cx, |v, cx| v.set_pull_requests(None, cx));
                            }),
                    ),
            )
    });
}

/// A line of what applies: its name and its value.
fn line(id: &'static str, name: SharedString, value: String, cx: &App) -> Div {
    h_flex()
        .gap_3()
        .child(
            div()
                .flex_none()
                .w(px(130.))
                .text_color(cx.theme().muted_foreground)
                .child(name),
        )
        .child(
            div()
                .id(id)
                .test_support()
                .min_w_0()
                .truncate()
                .child(value),
        )
}

fn summary(c: &PullRequestConfig, cx: &App) -> Div {
    let dest = match &c.dest_remote {
        Some(r) => format!("{}/{} ({r})", c.dest_owner, c.dest_repo),
        None => format!(
            "{}/{} ({})",
            c.dest_owner,
            c.dest_repo,
            tr!("pull_requests.not_a_remote")
        ),
    };
    v_flex()
        .gap_1()
        .child(line(
            "repo-settings-pr-provider",
            tr!("pull_requests.provider"),
            format!("{} ({})", c.provider.name(), c.host),
            cx,
        ))
        .child(line(
            "repo-settings-pr-source",
            tr!("pull_requests.source_repo"),
            format!("{}/{} ({})", c.source_owner, c.source_repo, c.source_remote),
            cx,
        ))
        .child(line(
            "repo-settings-pr-dest",
            tr!("pull_requests.dest_repo"),
            dest,
            cx,
        ))
        .children((!c.dest_project_id.is_empty()).then(|| {
            line(
                "repo-settings-pr-project-id",
                tr!("pull_requests.project_id"),
                c.dest_project_id.clone(),
                cx,
            )
        }))
        .child(line(
            "repo-settings-pr-dest-branch",
            tr!("pull_requests.dest_branch"),
            c.dest_branch.clone(),
            cx,
        ))
}

pub(super) fn render(this: &RepoSettings, cx: &mut Context<RepoSettings>) -> AnyElement {
    let theme = cx.theme().clone();
    let view = this.view.read(cx);
    let (config, source) = view.applied_pull_requests();
    let config = config.cloned();
    let local = view.local_pull_requests().is_some();
    let remotes = this.remotes.loaded().map(<[Remote]>::to_vec);
    // A remote the configuration names and the repo no longer has.
    let gone = match (&config, &remotes) {
        (Some(c), Some(remotes)) => [Some(&c.source_remote), c.dest_remote.as_ref()]
            .into_iter()
            .flatten()
            .find(|n| !remotes.iter().any(|r| &&r.name == n))
            .cloned(),
        _ => None,
    };
    let no_remotes = remotes.as_ref().is_some_and(Vec::is_empty);
    let label = match config {
        Some(_) => tr!("pull_requests.edit"),
        None => tr!("pull_requests.configure"),
    };
    let mut configure = Button::new("repo-settings-pr-configure")
        .small()
        .label(label)
        .disabled(remotes.is_none() || no_remotes)
        .on_click(cx.listener(|this, _, window, cx| open_form(this, window, cx)));
    if no_remotes {
        configure = configure.tooltip(tr!("pull_requests.no_remotes"));
    }
    let inherit = local.then(|| {
        Button::new("repo-settings-pr-inherit")
            .small()
            .label(tr!("issue_linking.use_inherited"))
            .on_click(cx.listener(|this, _, window, cx| ask_inherit(this, window, cx)))
    });
    v_flex()
        .gap_4()
        .child(super::heading(
            Section::PullRequests.label(),
            Some(tr!("pull_requests.description")),
            cx,
        ))
        .child(
            div()
                .id("repo-settings-pr-source-layer")
                .test_support()
                .child(tr!("issue_linking.applies", source = source_text(source))),
        )
        .children(super::share::warnings(
            this,
            Some(ramal_core::shared_config::Field::PullRequests),
            cx,
        ))
        .children(config.as_ref().map(|c| summary(c, cx)))
        .children(gone.map(|name| {
            error_line(
                "repo-settings-pr-gone",
                tr!("pull_requests.remote_gone", remote = name),
                theme.warning,
            )
        }))
        .children(no_remotes.then(|| {
            div()
                .id("repo-settings-pr-no-remotes")
                .test_support()
                .text_color(theme.muted_foreground)
                .child(tr!("pull_requests.no_remotes"))
        }))
        .child(h_flex().gap_2().child(configure).children(inherit))
        .into_any_element()
}
