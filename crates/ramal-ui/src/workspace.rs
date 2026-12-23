//! The window with its tabs (PRD stories 1-9, 14, 25): the welcome screen
//! with recent repos, a tab per repo, the picker for a folder with several
//! repos, and what is remembered in `state.json` between sessions (#14).

mod updates;

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::base::Selectable as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::AppMenuBar;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Sizable as _, Theme, ThemeMode, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ramal_core::channel::Channel;
use ramal_core::settings::{
    DetailPosition, FileView, GraphStyle, MessageSettings, Presentation, Settings, SettingsFile,
    ThemeChoice, Warning,
};
use ramal_core::state::{AppState, StateFile, WindowState, repo_key};
use ramal_core::{BranchFilter, Discovery, discover};
use ramal_git::{Git, GitError, Repo};

use crate::commands::{self, Command, Facts};
use crate::i18n::{error_text, format_number, tr, warning_text};
use crate::menus;
use crate::palette::{self, PaletteStart, PaletteView, RefChoice, ReviewChoice};
use crate::preferences::Preferences;
use crate::repo_view::{Remembered, RepoView, RepoViewEvent, ViewConfig};

use updates::Updates;
pub use updates::{UpdateChecker, UpdateInstaller};

/// How long the window must stay put before its bounds are saved.
const BOUNDS_SAVE_DELAY: Duration = Duration::from_millis(500);

#[derive(Clone, Debug, Default)]
pub struct WorkspaceConfig {
    pub view: ViewConfig,
    /// Where this copy of Ramal comes from (PRD 05).
    pub channel: Channel,
    /// What looks for a newer version. `None`, as in the tests, never does;
    /// the copy of the Store ignores it (PRD 05, story 15).
    pub updates: Option<UpdateChecker>,
    /// What downloads and installs it; the copy of the Store ignores it too.
    pub installer: Option<UpdateInstaller>,
}

struct Tab {
    /// Canonical path of the repo root.
    root: PathBuf,
    view: Entity<RepoView>,
    _sub: Subscription,
}

/// A folder with several repos, waiting for the user to choose.
struct Picker {
    folder: PathBuf,
    repos: Vec<PathBuf>,
}

pub struct Workspace {
    git: Result<Git, GitError>,
    store: StateFile,
    state: AppState,
    config: WorkspaceConfig,
    settings_file: SettingsFile,
    settings: Settings,
    /// What is wrong in `settings.toml`, until dismissed (story 52).
    settings_warnings: Vec<Warning>,
    preferences: PreferencesWindow,
    menu_bar: Option<Entity<AppMenuBar>>,
    tabs: Vec<Tab>,
    active: Option<usize>,
    picker: Option<Picker>,
    error: Option<String>,
    focus: FocusHandle,
    _bounds: Subscription,
    _activation: Subscription,
    _appearance: Subscription,
    save_bounds: Option<Task<()>>,
    /// The user agreed to cancel what runs and close.
    closing: bool,
    /// The title of the window, as last set.
    title: String,
    updates: Updates,
}

/// Why Ramal closes, and so what comes after cancelling what runs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Closing {
    Window,
    Quit,
    /// Quits too, once the installer of a newer version runs (PRD 05).
    Install,
}

/// The Preferences window: there is one at most.
enum PreferencesWindow {
    Closed,
    Opening,
    Open(AnyWindowHandle),
}

impl Workspace {
    /// Opens the tabs of the last session that still exist.
    pub fn new(
        store: StateFile,
        config: WorkspaceConfig,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut state = store.load();
        // Reviews without activity for 90 days go (PRD 03, story 16).
        if state.purge_reviews(ramal_core::review::now()) > 0 {
            let _ = store.save(&state);
        }
        let settings_file = SettingsFile::at(store.path().with_file_name("settings.toml"));
        let (settings, settings_warnings) = settings_file.load();
        apply_theme(settings.theme, window, cx);
        let appearance = cx.observe_window_appearance(window, |this, window, cx| {
            apply_theme(this.settings.theme, window, cx);
        });
        menus::tick(settings.messages, settings.presentation, cx);
        // The Store updates its own copy.
        let nsis = config.channel == Channel::Nsis;
        let updates = Updates::new(
            config.updates.clone().filter(|_| nsis),
            config.installer.clone().filter(|_| nsis),
        );
        // Before the bar, which reads the menus.
        menus::set_updates(updates.enabled(), cx);
        let menu_bar = (!menus::SYSTEM_BAR).then(|| AppMenuBar::new(cx));
        let bounds = cx.observe_window_bounds(window, |this, window, cx| {
            this.window_moved(window, cx);
        });
        // Back to the window: did something change while away? (story 48)
        let activation = cx.observe_window_activation(window, |this, window, cx| {
            // The periodic fetch only runs with the window focused (PRD 01,
            // story 12).
            let focused = window.is_window_active();
            for t in &this.tabs {
                t.view.update(cx, |v, _| v.set_window_focused(focused));
            }
            if window.is_window_active()
                && let Some(t) = this.active.and_then(|i| this.tabs.get(i))
            {
                t.view.update(cx, |v, cx| v.check_for_changes(cx));
            }
        });
        let mut ws = Self {
            git: Git::locate(None),
            store,
            state,
            config,
            settings_file,
            settings,
            settings_warnings,
            preferences: PreferencesWindow::Closed,
            menu_bar,
            tabs: Vec::new(),
            active: None,
            picker: None,
            error: None,
            focus: cx.focus_handle(),
            _bounds: bounds,
            _activation: activation,
            _appearance: appearance,
            save_bounds: None,
            closing: false,
            title: String::new(),
            updates,
        };
        let this = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            this.update(cx, |ws, cx| ws.close_window(Closing::Window, window, cx))
                .unwrap_or(true)
        });
        let saved = std::mem::take(&mut ws.state.tabs);
        let active = ws.state.active_tab;
        let mut active_root = None;
        if let Ok(git) = ws.git.as_ref().map(Git::clone) {
            for (i, root) in saved.iter().enumerate() {
                let Ok(repo) = Repo::open(&git, root) else {
                    continue;
                };
                let root = PathBuf::from(repo_key(repo.root()));
                if i == active {
                    active_root = Some(root.clone());
                }
                if ws.tabs.iter().all(|t| t.root != root) {
                    ws.add_tab(root, repo, window, cx);
                }
            }
        }
        ws.active = match active_root {
            Some(root) => ws.tabs.iter().position(|t| t.root == root),
            None => ws.tabs.len().checked_sub(1),
        };
        ws.sync_active(cx);
        ws.sync_tabs();
        ws.update_title(window);
        // So that Ctrl/Cmd+R and friends reach it before any click.
        window.focus(&ws.focus, cx);
        ws.clean_updates(cx);
        ws.check_at_startup(window, cx);
        ws
    }

    /// Canonical roots of the open tabs, in order.
    pub fn tabs(&self) -> Vec<PathBuf> {
        self.tabs.iter().map(|t| t.root.clone()).collect()
    }

    pub fn active_tab(&self) -> Option<usize> {
        self.active
    }

    pub fn tab_view(&self, i: usize) -> Option<Entity<RepoView>> {
        self.tabs.get(i).map(|t| t.view.clone())
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// New preferences: saved, and applied at once to every tab.
    pub fn set_settings(&mut self, s: Settings, window: &mut Window, cx: &mut Context<Self>) {
        if s == self.settings {
            return;
        }
        if s.theme != self.settings.theme {
            apply_theme(s.theme, window, cx);
        }
        if s.messages != self.settings.messages || s.presentation != self.settings.presentation {
            menus::tick(s.messages, s.presentation, cx);
            if let Some(bar) = &self.menu_bar {
                bar.update(cx, |bar, cx| bar.reload(cx));
            }
        }
        self.settings = s;
        if let Err(e) = self.settings_file.save(&self.settings) {
            self.error = Some(tr!("prefs.save_failed", error = e).to_string());
        }
        for t in &self.tabs {
            t.view
                .update(cx, |v, cx| v.apply_settings(&self.settings, cx));
        }
        cx.notify();
    }

    /// Opens the Preferences window, or brings it to the front.
    fn open_preferences(&mut self, cx: &mut Context<Self>) {
        match self.preferences {
            PreferencesWindow::Opening => return,
            PreferencesWindow::Open(w) => {
                if w.update(cx, |_, w, _| w.activate_window()).is_ok() {
                    return;
                }
            }
            PreferencesWindow::Closed => {}
        }
        self.preferences = PreferencesWindow::Opening;
        let ws = cx.entity();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(720.), px(700.)), cx)),
            titlebar: Some(TitlebarOptions {
                title: Some(tr!("prefs.title")),
                ..Default::default()
            }),
            ..Default::default()
        };
        cx.spawn(async move |this, cx| {
            let opened = cx.update(|cx| {
                gpui_kit::open_window(options, cx, move |window, cx| {
                    cx.new(|cx| Preferences::new(&ws, window, cx))
                })
            });
            let opened = opened.await;
            let _ = this.update(cx, |ws, cx| {
                ws.preferences = match opened {
                    Ok((window, _)) => PreferencesWindow::Open(window),
                    Err(e) => {
                        ws.error = Some(tr!("prefs.open_failed", error = e).to_string());
                        cx.notify();
                        PreferencesWindow::Closed
                    }
                };
            });
        })
        .detach();
    }

    /// View → the gitmoji shortcodes or the Markdown marks of the messages
    /// (PRD 02, stories 46 and 47), for every tab and saved.
    fn toggle_message(
        &mut self,
        flip: fn(&mut MessageSettings),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut s = self.settings.clone();
        flip(&mut s.messages);
        self.set_settings(s, window, cx);
    }

    /// View, Preferences or the detail change how the graph and the detail
    /// show (PRD 02, stories 27-32), for every tab and saved.
    fn present(
        &mut self,
        change: fn(&mut Presentation),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut s = self.settings.clone();
        change(&mut s.presentation);
        self.set_settings(s, window, cx);
    }

    fn toggle_graph_style(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut s = self.settings.clone();
        s.graph_style = match s.graph_style {
            GraphStyle::Rounded => GraphStyle::Angular,
            GraphStyle::Angular => GraphStyle::Rounded,
        };
        self.set_settings(s, window, cx);
    }

    fn show_about(channel: Channel, window: &mut Window, cx: &mut App) {
        let version = format!("Ramal {}", env!("CARGO_PKG_VERSION"));
        let installed_from = match channel {
            Channel::Nsis => tr!("window.from_github"),
            Channel::Packaged => tr!("window.from_store"),
        };
        let detail = format!("{installed_from}\n\n{}", tr!("window.about"));
        // Nothing to do with the answer.
        drop(window.prompt(
            PromptLevel::Info,
            &version,
            Some(&detail),
            &[tr!("common.ok").as_ref()],
            cx,
        ));
    }

    /// Opens what was asked for, from the command line, a drop or the
    /// "Open folder…" dialog (stories 2-6). Several folders of repos are
    /// offered one picker at a time, the last one first.
    pub fn open_paths(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        self.error = None;
        let git = match &self.git {
            Ok(git) => git.clone(),
            Err(e) => {
                self.error = Some(error_text(e));
                cx.notify();
                return;
            }
        };
        for path in paths {
            match discover(&git, &path, self.settings.search_depth) {
                Ok(Discovery::Repo(repo)) => self.open_repo(repo, window, cx),
                Ok(Discovery::Repos(repos)) => match repos.as_slice() {
                    [] => {
                        self.error =
                            Some(tr!("window.no_repo", folder = path.display()).to_string());
                    }
                    [one] => self.open_root(&one.clone(), window, cx),
                    _ => {
                        self.picker = Some(Picker {
                            folder: path,
                            repos,
                        });
                    }
                },
                Err(e) => self.error = Some(format!("{}: {}", path.display(), error_text(&e))),
            }
        }
        cx.notify();
    }

    /// The "Open folder…" dialog.
    pub fn prompt_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: true,
            prompt: Some(tr!("window.open")),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = answer.await {
                let _ = this.update_in(cx, |ws, window, cx| ws.open_paths(paths, window, cx));
            }
        })
        .detach();
    }

    fn open_root(&mut self, root: &Path, window: &mut Window, cx: &mut Context<Self>) {
        match self.git.as_ref().map(|git| Repo::open(git, root)) {
            Ok(Ok(repo)) => self.open_repo(repo, window, cx),
            Ok(Err(e)) => self.error = Some(format!("{}: {}", root.display(), error_text(&e))),
            Err(e) => self.error = Some(error_text(e)),
        }
        cx.notify();
    }

    fn open_repo(&mut self, repo: Repo, window: &mut Window, cx: &mut Context<Self>) {
        let root = PathBuf::from(repo_key(repo.root()));
        let i = match self.tabs.iter().position(|t| t.root == root) {
            Some(i) => i,
            None => {
                self.add_tab(root.clone(), repo, window, cx);
                self.tabs.len() - 1
            }
        };
        self.state.recents.opened(&root);
        self.activate(i, window, cx);
    }

    fn add_tab(&mut self, root: PathBuf, repo: Repo, window: &mut Window, cx: &mut Context<Self>) {
        let repo_state = self.state.repo(&root).cloned().unwrap_or_default();
        let mut config = self.config.view.clone().with_settings(&self.settings);
        config.history.remotes = !repo_state.hide_remotes;
        config.history.hidden_remotes = repo_state.hidden_remotes.iter().cloned().collect();
        // PRD 02, story 25: what the repo loaded last time; a repo without
        // a filter of its own opens as `only_current_branch` says.
        config.history.branch = match &repo_state.filter {
            Some(f) => f.clone(),
            None if self.settings.only_current_branch => BranchFilter::current(),
            None => BranchFilter::all(),
        };
        config.history.tags = !repo_state.hide_tags;
        config.history.stashes = !repo_state.hide_stashes;
        config.history.order = repo_state.order;
        config.history.first_parent = repo_state.first_parent;
        let remembered = Remembered {
            columns: repo_state.columns,
            advice_dismissed: repo_state.commit_graph_advice_dismissed,
            diff: self.state.diff.into(),
            detail_height: self.state.detail_height,
            dialogs: self.state.dialogs,
            visible_columns: repo_state.visible_columns,
            fetch: repo_state.fetch,
            patterns: repo_state.patterns.clone(),
            filter_chosen: repo_state.filter.is_some(),
            hide_remote_head: repo_state.hide_remote_head,
            ignore_date: repo_state.rebase_ignore_date,
            find: self.state.find,
            reviews: repo_state.reviews.clone(),
            display_name: repo_state.display_name.clone(),
            issue_linking: repo_state.issue_linking.clone(),
            pull_requests: repo_state.pull_requests.clone(),
        };
        let view = cx.new(|cx| {
            let mut v = RepoView::new(Ok(repo), config, window, cx);
            v.restore(remembered);
            v.set_window_focused(window.is_window_active());
            v
        });
        let key = root.clone();
        let sub = cx.subscribe(&view, move |this, view, e: &RepoViewEvent, cx| {
            this.remember(&key, &view, *e, cx);
        });
        self.tabs.push(Tab {
            root,
            view,
            _sub: sub,
        });
    }

    fn remember(
        &mut self,
        root: &Path,
        from: &Entity<RepoView>,
        e: RepoViewEvent,
        cx: &mut Context<Self>,
    ) {
        match e {
            RepoViewEvent::Columns(w) => self.state.repo_mut(root).columns = Some(w),
            RepoViewEvent::AdviceDismissed => {
                self.state.repo_mut(root).commit_graph_advice_dismissed = true;
            }
            RepoViewEvent::DiffPrefs(p) => {
                self.state.diff = p.into();
                self.for_other_tabs(from, cx, |v, _| v.set_diff_prefs(p));
            }
            RepoViewEvent::DetailHeight(h) => {
                self.state.detail_height = Some(h);
                self.for_other_tabs(from, cx, |v, cx| v.set_detail_height(h, cx));
            }
            RepoViewEvent::DialogChoices(c) => {
                self.state.dialogs = c;
                self.for_other_tabs(from, cx, |v, _| v.set_dialog_choices(c));
            }
            RepoViewEvent::VisibleColumns(v) => {
                self.state.repo_mut(root).visible_columns = Some(v);
            }
            RepoViewEvent::HideRemotes(hide) => self.state.repo_mut(root).hide_remotes = hide,
            RepoViewEvent::Loads => {
                let v = from.read(cx);
                let h = &v.config().history;
                let s = self.state.repo_mut(root);
                s.filter = v.filter_chosen().then(|| v.filter().clone());
                s.patterns = v.patterns().to_vec();
                s.hide_tags = !h.tags;
                s.hide_stashes = !h.stashes;
                s.hide_remote_head = v.hides_remote_head();
                s.order = h.order;
                s.first_parent = h.first_parent;
                s.hidden_remotes = h.hidden_remotes.iter().cloned().collect();
                cx.notify();
            }
            RepoViewEvent::Fetch(c) => self.state.repo_mut(root).fetch = c,
            RepoViewEvent::IgnoreDate(on) => self.state.repo_mut(root).rebase_ignore_date = on,
            RepoViewEvent::Find(c) => {
                self.state.find = c;
                self.for_other_tabs(from, cx, |v, _| v.set_find_choices(c));
            }
            RepoViewEvent::Reviews => {
                self.state.repo_mut(root).reviews = from.read(cx).reviews().clone();
            }
            RepoViewEvent::DisplayName => {
                let name = from.read(cx).display_name().unwrap_or_default().to_string();
                self.state.repo_mut(root).set_display_name(&name);
                cx.notify();
            }
            RepoViewEvent::IssueLinking => {
                self.state.repo_mut(root).issue_linking =
                    from.read(cx).local_issue_linking().cloned();
            }
            RepoViewEvent::PullRequests => {
                self.state.repo_mut(root).pull_requests =
                    from.read(cx).local_pull_requests().cloned();
            }
            // Shown in the tab bar; nothing to remember.
            RepoViewEvent::Pending(_) | RepoViewEvent::Running(_) | RepoViewEvent::Attention(_) => {
                cx.notify();
                return;
            }
        }
        self.save();
    }

    /// Only the tab on screen refreshes itself; the others wait (story 48).
    fn sync_active(&self, cx: &mut Context<Self>) {
        for (i, t) in self.tabs.iter().enumerate() {
            let active = self.active == Some(i);
            t.view.update(cx, |v, cx| v.set_active(active, cx));
        }
    }

    fn active_view(&self) -> Option<Entity<RepoView>> {
        self.active
            .and_then(|i| self.tabs.get(i))
            .map(|t| t.view.clone())
    }

    /// What the commands need to know (ADR 0005): of the active tab, if
    /// there is one.
    pub fn command_facts(&self, cx: &App) -> Facts {
        let facts = match self.active_view() {
            Some(v) => v.read(cx).command_facts(),
            None => Facts {
                tabs: !self.tabs.is_empty(),
                ..Facts::default()
            },
        };
        Facts {
            other_tabs: self.tabs.len() > 1,
            updates: self.updates_itself(),
            ..facts
        }
    }

    /// The palette of commands (PRD 02, story 9), or straight on its second
    /// step: the refs of the active tab ("Go to Branch or Tag…", story 11)
    /// or its code reviews (PRD 03, stories 11 and 12). Only one dialog at
    /// a time.
    fn open_palette(&mut self, start: PaletteStart, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) {
            return;
        }
        let facts = self.command_facts(cx);
        let recent = palette::recent(&self.state.recent_commands);
        let sections = palette::sections(&facts, &recent);
        let subject = self
            .active_view()
            .and_then(|v| v.read(cx).selected_subject());
        let ws = cx.entity().downgrade();
        let view = cx.new(|cx| PaletteView::new(ws, sections, subject, window, cx));
        match start {
            PaletteStart::Commands => {}
            PaletteStart::Refs => {
                let choices = self.ref_choices(cx);
                view.update(cx, |p, cx| p.show_refs(choices, window, cx));
            }
            PaletteStart::Reviews { end } => {
                let choices = self.review_choices(cx);
                view.update(cx, |p, cx| p.show_reviews(choices, end, window, cx));
            }
        }
        let shown = view.clone();
        window.open_dialog(cx, move |dialog, _, _| {
            dialog.w(px(640.)).close_button(false).child(shown.clone())
        });
        view.update(cx, |p, cx| p.focus(window, cx));
    }

    /// A command launched from the palette goes first in "Recent".
    pub(crate) fn remember_command(&mut self, command: Command) {
        palette::remember(&mut self.state.recent_commands, command);
        self.save();
    }

    /// The refs of the active tab, for "Go to Branch or Tag…".
    pub(crate) fn ref_choices(&self, cx: &App) -> Vec<RefChoice> {
        self.active_view()
            .map(|v| v.read(cx).ref_choices())
            .unwrap_or_default()
    }

    /// Selects a ref chosen in the palette in the graph of the active tab.
    pub(crate) fn go_to_ref(&mut self, choice: RefChoice, window: &mut Window, cx: &mut App) {
        if let Some(v) = self.active_view() {
            v.update(cx, |v, cx| v.go_to_ref(choice, window, cx));
        }
    }

    /// The code reviews of the active tab, for "Resume a Review…" and "End
    /// a Review…" (PRD 03, stories 11 and 12).
    pub(crate) fn review_choices(&self, cx: &App) -> Vec<ReviewChoice> {
        self.active_view()
            .map(|v| palette::review_choices(v.read(cx).reviews()))
            .unwrap_or_default()
    }

    /// A review chosen in the palette: the active tab resumes it or, with
    /// `end`, ends it.
    pub(crate) fn review_chosen(
        &mut self,
        key: &str,
        end: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(v) = self.active_view() {
            v.update(cx, |v, cx| {
                if end {
                    v.end_review_of(key, cx);
                } else {
                    v.resume_review(key, window, cx);
                }
            });
        }
    }

    /// The next tab, or the previous one, round the end.
    fn switch_tab(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.tabs.len();
        if let Some(i) = self.active.filter(|_| n > 1) {
            let next = if forward {
                (i + 1) % n
            } else {
                (i + n - 1) % n
            };
            self.activate(next, window, cx);
        }
    }

    /// A command, from a menu, a shortcut or a button: the global ones run
    /// here, the others in the active tab, which knows its selection.
    pub(crate) fn command(
        &mut self,
        command: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !command.app_wide() {
            if let Some(v) = self.active_view() {
                v.update(cx, |v, cx| v.command(command, window, cx));
            }
            return;
        }
        let facts = self.command_facts(cx);
        if !commands::may_run(command, &facts, window, cx) {
            return;
        }
        match command {
            Command::OpenFolder => self.prompt_open(window, cx),
            Command::CloseTab => {
                if let Some(i) = self.active {
                    self.close_tab(i, window, cx);
                }
            }
            Command::OpenPreferences => self.open_preferences(cx),
            Command::Quit => {
                if self.close_window(Closing::Quit, window, cx) {
                    cx.quit();
                }
            }
            Command::About => Self::show_about(self.config.channel, window, cx),
            Command::OpenWebsite => cx.open_url(menus::WEBSITE),
            Command::CheckForUpdates => self.check_for_updates(window, cx),
            Command::InstallUpdate => self.install_update(window, cx),
            Command::OpenCommandPalette => self.open_palette(PaletteStart::Commands, window, cx),
            Command::GoToRef => self.open_palette(PaletteStart::Refs, window, cx),
            Command::ResumeReview => {
                self.open_palette(PaletteStart::Reviews { end: false }, window, cx)
            }
            Command::EndReviewFrom => {
                self.open_palette(PaletteStart::Reviews { end: true }, window, cx)
            }
            Command::NextTab => self.switch_tab(true, window, cx),
            Command::PreviousTab => self.switch_tab(false, window, cx),
            Command::ToggleGraphStyle => self.toggle_graph_style(window, cx),
            Command::ToggleShortcodes => {
                self.toggle_message(|m| m.shortcodes = !m.shortcodes, window, cx);
            }
            Command::ToggleMarkdown => {
                self.toggle_message(|m| m.markdown = !m.markdown, window, cx);
            }
            Command::ToggleDimMerges => {
                self.present(|p| p.dim_merges = !p.dim_merges, window, cx);
            }
            Command::ToggleDimNotHead => {
                self.present(|p| p.dim_not_head = !p.dim_not_head, window, cx);
            }
            Command::ToggleCombineLabels => {
                self.present(|p| p.combine_labels = !p.combine_labels, window, cx);
            }
            Command::DetailInline => {
                self.present(|p| p.detail = DetailPosition::Inline, window, cx);
            }
            Command::DetailBottom => {
                self.present(|p| p.detail = DetailPosition::Bottom, window, cx);
            }
            Command::FilesAsTree => self.present(|p| p.files = FileView::Tree, window, cx),
            Command::FilesAsList => self.present(|p| p.files = FileView::List, window, cx),
            _ => {}
        }
    }

    fn for_other_tabs(
        &self,
        from: &Entity<RepoView>,
        cx: &mut Context<Self>,
        f: impl Fn(&mut RepoView, &mut Context<RepoView>),
    ) {
        for t in self.tabs.iter().filter(|t| &t.view != from) {
            t.view.update(cx, &f);
        }
    }

    fn activate(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.active = Some(i);
        self.sync_active(cx);
        self.save();
        self.update_title(window);
        cx.notify();
    }

    /// Closes a tab. With a push or a pull running it asks first; any
    /// other network action is cancelled without asking (PRD 01, story 7).
    fn close_tab(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(t) = self.tabs.get(i) else { return };
        let view = t.view.clone();
        if !view.read(cx).close_needs_confirmation() {
            self.remove_tab(&view, window, cx);
            return;
        }
        let answer = ask_cancel_and_close(&tr!("network.close_tab_ask"), window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if answer.await {
                let _ = this.update_in(cx, |ws, window, cx| ws.remove_tab(&view, window, cx));
            }
        })
        .detach();
    }

    /// Whether some tab runs a push or a pull. Installing asks about a fetch
    /// too (PRD 05, story 8): the user may have pressed it long before.
    fn needs_close_confirmation(&self, how: Closing, cx: &App) -> bool {
        self.tabs.iter().any(|t| {
            let view = t.view.read(cx);
            view.close_needs_confirmation() || how == Closing::Install && view.runs_network_action()
        })
    }

    fn cancel_all(&self, cx: &mut Context<Self>) {
        for t in &self.tabs {
            t.view.update(cx, |v, cx| v.cancel_action(cx));
        }
    }

    /// Closing the window or quitting: asks first while a push or a pull
    /// runs, and cancels every network action (PRD 01, story 7). Returns
    /// whether it may close now.
    fn close_window(&mut self, how: Closing, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.closing || !self.needs_close_confirmation(how, cx) {
            self.cancel_all(cx);
            return true;
        }
        let question = match how {
            Closing::Window | Closing::Quit => tr!("network.close_app_ask"),
            Closing::Install => tr!("network.install_ask"),
        };
        let answer = ask_cancel_and_close(&question, window, cx);
        cx.spawn_in(window, async move |this, cx| {
            let yes = answer.await;
            let _ = this.update_in(cx, |ws, window, cx| {
                if !yes {
                    if how == Closing::Install {
                        ws.keep_open();
                    }
                    return;
                }
                ws.closing = true;
                ws.cancel_all(cx);
                match how {
                    Closing::Window => window.remove_window(),
                    Closing::Quit => cx.quit(),
                    Closing::Install => ws.run_installer(window, cx),
                }
            });
        })
        .detach();
        false
    }

    fn remove_tab(&mut self, view: &Entity<RepoView>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self.tabs.iter().position(|t| &t.view == view) else {
            return;
        };
        view.update(cx, |v, cx| v.cancel_action(cx));
        self.tabs.remove(i);
        self.active = match self.active {
            _ if self.tabs.is_empty() => None,
            Some(a) if a > i || a == self.tabs.len() => Some(a - 1),
            a => a,
        };
        self.sync_active(cx);
        self.save();
        self.update_title(window);
        cx.notify();
    }

    fn sync_tabs(&mut self) {
        self.state.tabs = self.tabs();
        self.state.active_tab = self.active.unwrap_or(0);
    }

    /// Writes `state.json`. A failure is not worth interrupting the user:
    /// the next change tries again.
    fn save(&mut self) {
        self.sync_tabs();
        let _ = self.store.save(&self.state);
    }

    /// The name of the active repo, or just Ramal (PRD 04, story 3). Set
    /// only when it changes.
    fn update_title(&mut self, window: &mut Window) {
        let title = match self.active.and_then(|i| self.tabs.get(i)) {
            Some(t) => format!("{} — Ramal", self.state.display_name(&t.root)),
            None => "Ramal".to_string(),
        };
        if self.title != title {
            window.set_window_title(&title);
            self.title = title;
        }
    }

    /// The name a tab shows: the display name of its repo, or the name of
    /// its folder (PRD 04, story 3).
    pub fn tab_name(&self, i: usize) -> Option<String> {
        self.tabs.get(i).map(|t| self.state.display_name(&t.root))
    }

    /// The title of the window.
    pub fn title(&self) -> &str {
        &self.title
    }

    fn window_moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (b, maximized) = match window.window_bounds() {
            WindowBounds::Windowed(b) => (b, false),
            WindowBounds::Maximized(b) | WindowBounds::Fullscreen(b) => (b, true),
        };
        self.state.window = Some(WindowState {
            x: f32::from(b.origin.x),
            y: f32::from(b.origin.y),
            width: f32::from(b.size.width),
            height: f32::from(b.size.height),
            maximized,
        });
        self.save_bounds = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(BOUNDS_SAVE_DELAY).await;
            let _ = this.update(cx, |ws, _| ws.save());
        }));
    }

    fn render_tab_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let pending: Vec<bool> = self
            .tabs
            .iter()
            .map(|t| t.view.read(cx).is_pending())
            .collect();
        // A background tab shows its action, and whether it failed (PRD 01,
        // story 6).
        let activity: Vec<(bool, bool)> = self
            .tabs
            .iter()
            .map(|t| {
                let v = t.view.read(cx);
                (v.is_busy(), v.action_error().is_some())
            })
            .collect();
        // A question of git waits there (PRD 01, story 26).
        let attention: Vec<bool> = self
            .tabs
            .iter()
            .map(|t| t.view.read(cx).needs_attention())
            .collect();
        h_flex()
            .id("tab-bar")
            .w_full()
            .flex_none()
            .h(px(32.))
            .bg(theme.title_bar)
            .border_b_1()
            .border_color(theme.border)
            .overflow_x_scroll()
            .children(
                self.tabs
                    .iter()
                    .zip(pending)
                    .enumerate()
                    .map(|(i, (t, pending))| {
                        let active = self.active == Some(i);
                        let name = self.state.display_name(&t.root);
                        h_flex()
                            .h_full()
                            .flex_none()
                            .pl_3()
                            .pr_1()
                            .gap_1()
                            .border_r_1()
                            .border_color(theme.border)
                            .when(active, |d| d.bg(theme.background))
                            .when(!active && activity[i].0, |d| {
                                d.child(
                                    div()
                                        .id(SharedString::from(format!("tab-running:{i}")))
                                        .test_support()
                                        .child(Spinner::new().xsmall()),
                                )
                            })
                            .when(!active && !activity[i].0 && activity[i].1, |d| {
                                d.child(
                                    div()
                                        .id(SharedString::from(format!("tab-error:{i}")))
                                        .test_support()
                                        .size(px(6.))
                                        .rounded_full()
                                        .bg(theme.danger),
                                )
                            })
                            .when(!active && attention[i], |d| {
                                d.child(
                                    div()
                                        .id(SharedString::from(format!("tab-attention:{i}")))
                                        .test_support()
                                        .tooltip(|window, cx| {
                                            gpui_kit::component::tooltip::Tooltip::new(tr!(
                                                "credentials.attention"
                                            ))
                                            .build(window, cx)
                                        })
                                        .child(
                                            gpui_kit::component::Icon::new(
                                                gpui_kit::component::IconName::TriangleAlert,
                                            )
                                            .xsmall()
                                            .text_color(theme.warning),
                                        ),
                                )
                            })
                            .when(pending, |d| {
                                d.child(
                                    div()
                                        .id(SharedString::from(format!("tab-pending:{i}")))
                                        .test_support()
                                        .size(px(6.))
                                        .rounded_full()
                                        .bg(theme.primary),
                                )
                            })
                            .child(
                                div()
                                    .id(SharedString::from(format!("tab:{i}")))
                                    .test_support()
                                    .cursor_pointer()
                                    .text_sm()
                                    .when(!active, |d| d.text_color(theme.muted_foreground))
                                    .child(name)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.activate(i, window, cx);
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("tab-close:{i}")))
                                    .xsmall()
                                    .ghost()
                                    .label("×")
                                    .tooltip(tr!("window.close_tab"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.close_tab(i, window, cx);
                                    })),
                            )
                    }),
            )
            .child(
                Button::new("tab-open")
                    .xsmall()
                    .ghost()
                    .label("+")
                    .tooltip(tr!("window.open_folder"))
                    .on_click(cx.listener(|this, _, window, cx| this.prompt_open(window, cx))),
            )
            .child(div().flex_1())
            .child(
                Button::new("refresh")
                    .xsmall()
                    .ghost()
                    .label(tr!("window.refresh"))
                    .tooltip(tr!(
                        "window.refresh_hint",
                        keys = if cfg!(target_os = "macos") {
                            "Cmd+R"
                        } else {
                            "Ctrl+R"
                        }
                    ))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.command(Command::Refresh, window, cx)
                    })),
            )
            .into_any_element()
    }

    fn render_menu_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let bar = self.menu_bar.clone()?;
        let theme = cx.theme();
        Some(
            div()
                .id("menu-bar")
                .test_support()
                .flex_none()
                .w_full()
                .h(px(28.))
                .px_1()
                .bg(theme.title_bar)
                .border_b_1()
                .border_color(theme.border)
                .child(bar)
                .into_any_element(),
        )
    }

    fn render_settings_warnings(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.settings_warnings.is_empty() {
            return None;
        }
        let theme = cx.theme().clone();
        Some(
            h_flex()
                .id("settings-warning")
                .test_support()
                .flex_none()
                .w_full()
                .items_start()
                .px_4()
                .py_2()
                .gap_2()
                .text_sm()
                .bg(theme.secondary)
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(tr!(
                            "prefs.not_used",
                            file = self.settings_file.path().display()
                        ))
                        .children(self.settings_warnings.iter().map(|w| {
                            div()
                                .text_color(theme.muted_foreground)
                                .child(warning_text(w))
                        })),
                )
                .child(
                    Button::new("settings-warning-dismiss")
                        .xsmall()
                        .ghost()
                        .label("×")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.settings_warnings.clear();
                            cx.notify();
                        })),
                )
                .into_any_element(),
        )
    }

    fn render_welcome(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let recents: Vec<_> = self.state.recents.list().cloned().collect();
        v_flex()
            .id("welcome")
            .test_support()
            .size_full()
            .items_center()
            .justify_center()
            .gap_4()
            .child(div().text_xl().child("Ramal"))
            .child(
                v_flex()
                    .items_center()
                    .gap_2()
                    .p_6()
                    .w(px(420.))
                    .border_2()
                    .border_dashed()
                    .rounded_lg()
                    .border_color(theme.border)
                    .child(
                        div()
                            .text_color(theme.muted_foreground)
                            .child(tr!("window.drop")),
                    )
                    .child(
                        Button::new("welcome-open")
                            .primary()
                            .label(tr!("window.open_folder"))
                            .on_click(
                                cx.listener(|this, _, window, cx| this.prompt_open(window, cx)),
                            ),
                    ),
            )
            .when(!recents.is_empty(), |d| {
                d.child(
                    v_flex()
                        .w(px(420.))
                        .gap_1()
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.muted_foreground)
                                .child(tr!("window.recent")),
                        )
                        .children(recents.into_iter().map(|r| {
                            let shown = r.path.display().to_string();
                            // The display name over its path (PRD 04, story 3).
                            let name = self.state.display_name(&r.path);
                            let (open, pin, remove) =
                                (r.path.clone(), r.path.clone(), r.path.clone());
                            let pinned = r.pinned;
                            h_flex()
                                .w_full()
                                .gap_1()
                                .child(
                                    div()
                                        .id(SharedString::from(format!("recent:{shown}")))
                                        .test_support()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .cursor_pointer()
                                        .px_2()
                                        .py_1()
                                        .rounded_md()
                                        .hover(|s| s.bg(theme.secondary_hover))
                                        .child(div().truncate().child(name))
                                        .child(
                                            div()
                                                .truncate()
                                                .text_xs()
                                                .text_color(theme.muted_foreground)
                                                .child(shown.clone()),
                                        )
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.open_root(&open, window, cx);
                                        })),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("recent-pin:{shown}")))
                                        .xsmall()
                                        .ghost()
                                        .label(if pinned {
                                            tr!("window.unpin")
                                        } else {
                                            tr!("window.pin")
                                        })
                                        .selected(pinned)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.state.recents.pin(&pin, !pinned);
                                            this.save();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new(SharedString::from(format!(
                                        "recent-remove:{shown}"
                                    )))
                                    .xsmall()
                                    .ghost()
                                    .label("×")
                                    .tooltip(tr!("window.remove_recent"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.state.recents.remove(&remove);
                                        this.save();
                                        cx.notify();
                                    })),
                                )
                        })),
                )
            })
            .into_any_element()
    }

    fn render_picker(&self, picker: &Picker, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        div()
            .absolute()
            .inset_0()
            // What is under it must not get its clicks.
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.overlay)
            .child(
                v_flex()
                    .id("picker")
                    .test_support()
                    .w(px(520.))
                    .max_h(px(560.))
                    .p_4()
                    .gap_2()
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .child(div().child(tr!(
                        "window.repos_found",
                        count = format_number(picker.repos.len()),
                        folder = picker.folder.display()
                    )))
                    .child(v_flex().id("picker-list").overflow_y_scroll().children(
                        picker.repos.iter().map(|r| {
                            let shown = r.display().to_string();
                            let root = r.clone();
                            div()
                                .id(SharedString::from(format!("picker:{shown}")))
                                .test_support()
                                .cursor_pointer()
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .hover(|s| s.bg(theme.secondary_hover))
                                .child(shown)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.picker = None;
                                    this.open_root(&root, window, cx);
                                }))
                        }),
                    ))
                    .child(
                        h_flex()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("picker-cancel")
                                    .ghost()
                                    .label(tr!("common.cancel"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.picker = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("picker-all")
                                    .primary()
                                    .label(tr!("window.open_all"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        if let Some(p) = this.picker.take() {
                                            for r in p.repos {
                                                this.open_root(&r, window, cx);
                                            }
                                        }
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.update_title(window);
        let theme = cx.theme().clone();
        let active = self
            .active
            .and_then(|i| self.tabs.get(i))
            .map(|t| t.view.clone());
        let tab_bar = (!self.tabs.is_empty()).then(|| self.render_tab_bar(cx));
        let welcome = active.is_none().then(|| self.render_welcome(cx));
        let picker = self.picker.as_ref().map(|p| self.render_picker(p, cx));
        if let Some(v) = &active {
            let checks = v.read(cx).view_checks();
            menus::set_view_checks(checks, cx);
        }
        let menu_bar = self.render_menu_bar(cx);
        let warnings = self.render_settings_warnings(cx);
        // Every command passes through here, wherever the focus is in the
        // window (ADR 0005).
        let root = v_flex()
            .id("workspace")
            .key_context("Workspace")
            .track_focus(&self.focus);
        commands::on_commands(root, cx, Self::command)
            .relative()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .drag_over::<ExternalPaths>(|s, _, _, cx| s.bg(cx.theme().drop_target))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.open_paths(paths.paths().to_vec(), window, cx);
            }))
            .children(menu_bar)
            .children(tab_bar)
            .children(warnings)
            .when_some(self.error.clone(), |d, e| {
                d.child(
                    h_flex()
                        .id("open-error")
                        .test_support()
                        .w_full()
                        .px_4()
                        .py_2()
                        .gap_2()
                        .text_color(theme.danger)
                        .child(div().flex_1().child(e))
                        .child(
                            Button::new("open-error-dismiss")
                                .xsmall()
                                .ghost()
                                .label("×")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.error = None;
                                    cx.notify();
                                })),
                        ),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .children(active.map(|v| v.into_any_element()))
                    .children(welcome),
            )
            .children(picker)
    }
}

/// The theme of the system, or the one forced (story 50).
fn apply_theme(choice: ThemeChoice, window: &mut Window, cx: &mut App) {
    match choice {
        ThemeChoice::System => Theme::sync_system_appearance(Some(window), cx),
        ThemeChoice::Light => Theme::change(ThemeMode::Light, Some(window), cx),
        ThemeChoice::Dark => Theme::change(ThemeMode::Dark, Some(window), cx),
    }
}

/// Where the window opens: where it was, if that is still on a screen.
pub fn window_bounds(saved: Option<WindowState>, cx: &App) -> WindowBounds {
    let centred = Bounds::centered(None, size(px(1200.), px(800.)), cx);
    let Some(s) = saved else {
        return WindowBounds::Windowed(centred);
    };
    let b = Bounds::new(point(px(s.x), px(s.y)), size(px(s.width), px(s.height)));
    let visible = s.width >= 200.0
        && s.height >= 150.0
        && cx.displays().iter().any(|d| d.bounds().intersects(&b));
    match (visible, s.maximized) {
        (false, _) => WindowBounds::Windowed(centred),
        (true, true) => WindowBounds::Maximized(b),
        (true, false) => WindowBounds::Windowed(b),
    }
}

/// "Cancel it and close?" (PRD 01, story 7): resolves to whether to close.
fn ask_cancel_and_close(
    message: &str,
    window: &mut Window,
    cx: &mut App,
) -> impl std::future::Future<Output = bool> + use<> {
    let (ok, cancel) = (tr!("network.close_confirm"), tr!("common.cancel"));
    let answer = window.prompt(
        PromptLevel::Warning,
        message,
        None,
        &[ok.as_ref(), cancel.as_ref()],
        cx,
    );
    async move { answer.await == Ok(0) }
}
