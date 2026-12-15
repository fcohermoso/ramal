//! The window with its tabs (PRD stories 1-9, 14, 25): the welcome screen
//! with recent repos, a tab per repo, the picker for a folder with several
//! repos, and what is remembered in `state.json` between sessions (#14).

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::base::Selectable as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ramal_core::state::{AppState, StateFile, WindowState, repo_key};
use ramal_core::{Discovery, SEARCH_DEPTH, discover};
use ramal_git::{Git, GitError, Repo};

use crate::Refresh;
use crate::repo_view::{Remembered, RepoView, RepoViewEvent, ViewConfig};

actions!(ramal, [OpenFolder, CloseTab]);

/// How long the window must stay put before its bounds are saved.
const BOUNDS_SAVE_DELAY: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, Default)]
pub struct WorkspaceConfig {
    pub view: ViewConfig,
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
    tabs: Vec<Tab>,
    active: Option<usize>,
    picker: Option<Picker>,
    error: Option<String>,
    focus: FocusHandle,
    _bounds: Subscription,
    _activation: Subscription,
    save_bounds: Option<Task<()>>,
}

impl Workspace {
    /// Opens the tabs of the last session that still exist.
    pub fn new(
        store: StateFile,
        config: WorkspaceConfig,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let state = store.load();
        let bounds = cx.observe_window_bounds(window, |this, window, cx| {
            this.window_moved(window, cx);
        });
        // Back to the window: did something change while away? (story 48)
        let activation = cx.observe_window_activation(window, |this, window, cx| {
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
            tabs: Vec::new(),
            active: None,
            picker: None,
            error: None,
            focus: cx.focus_handle(),
            _bounds: bounds,
            _activation: activation,
            save_bounds: None,
        };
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

    /// Opens what was asked for, from the command line, a drop or the
    /// "Open folder…" dialog (stories 2-6). Several folders of repos are
    /// offered one picker at a time, the last one first.
    pub fn open_paths(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        self.error = None;
        let git = match &self.git {
            Ok(git) => git.clone(),
            Err(e) => {
                self.error = Some(e.to_string());
                cx.notify();
                return;
            }
        };
        for path in paths {
            match discover(&git, &path, SEARCH_DEPTH) {
                Ok(Discovery::Repo(repo)) => self.open_repo(repo, window, cx),
                Ok(Discovery::Repos(repos)) => match repos.as_slice() {
                    [] => {
                        self.error = Some(format!(
                            "No git repository in {} or the folders below it.",
                            path.display()
                        ));
                    }
                    [one] => self.open_root(&one.clone(), window, cx),
                    _ => {
                        self.picker = Some(Picker {
                            folder: path,
                            repos,
                        });
                    }
                },
                Err(e) => self.error = Some(format!("{}: {e}", path.display())),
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
            prompt: Some("Open".into()),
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
            Ok(Err(e)) => self.error = Some(format!("{}: {e}", root.display())),
            Err(e) => self.error = Some(e.to_string()),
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
        let config = self.config.view;
        let repo_state = self.state.repo(&root).cloned().unwrap_or_default();
        let remembered = Remembered {
            columns: repo_state.columns,
            advice_dismissed: repo_state.commit_graph_advice_dismissed,
            diff: self.state.diff.into(),
            detail_height: self.state.detail_height,
            dialogs: self.state.dialogs,
        };
        let view = cx.new(|cx| {
            let mut v = RepoView::new(Ok(repo), config, window, cx);
            v.restore(remembered);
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
            // Shown in the tab bar; nothing to remember.
            RepoViewEvent::Pending(_) => {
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

    fn refresh_active(&self, cx: &mut Context<Self>) {
        if let Some(t) = self.active.and_then(|i| self.tabs.get(i)) {
            t.view.update(cx, |v, cx| v.refresh(cx));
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

    fn close_tab(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        if i >= self.tabs.len() {
            return;
        }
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

    fn update_title(&self, window: &mut Window) {
        let title = match self.active.and_then(|i| self.tabs.get(i)) {
            Some(t) => format!(
                "{} — Ramal",
                t.root.file_name().map_or_else(
                    || t.root.display().to_string(),
                    |n| n.to_string_lossy().into_owned()
                )
            ),
            None => "Ramal".to_string(),
        };
        window.set_window_title(&title);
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
                        let name = t.root.file_name().map_or_else(
                            || t.root.display().to_string(),
                            |n| n.to_string_lossy().into_owned(),
                        );
                        h_flex()
                            .h_full()
                            .flex_none()
                            .pl_3()
                            .pr_1()
                            .gap_1()
                            .border_r_1()
                            .border_color(theme.border)
                            .when(active, |d| d.bg(theme.background))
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
                                    .tooltip("Close tab")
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
                    .tooltip("Open folder…")
                    .on_click(cx.listener(|this, _, window, cx| this.prompt_open(window, cx))),
            )
            .child(div().flex_1())
            .child(
                Button::new("refresh")
                    .xsmall()
                    .ghost()
                    .label("Refresh")
                    .tooltip(if cfg!(target_os = "macos") {
                        "Refresh (Cmd+R)"
                    } else {
                        "Refresh (Ctrl+R)"
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.refresh_active(cx))),
            )
            .into_any_element()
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
                            .child("Drop a folder here, or"),
                    )
                    .child(
                        Button::new("welcome-open")
                            .primary()
                            .label("Open folder…")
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
                                .child("Recent"),
                        )
                        .children(recents.into_iter().map(|r| {
                            let shown = r.path.display().to_string();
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
                                        .child(shown.clone())
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.open_root(&open, window, cx);
                                        })),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("recent-pin:{shown}")))
                                        .xsmall()
                                        .ghost()
                                        .label(if pinned { "Unpin" } else { "Pin" })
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
                                    .tooltip("Remove from the list")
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
                    .child(div().child(format!(
                        "{} repositories in {}",
                        picker.repos.len(),
                        picker.folder.display()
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
                                    .label("Cancel")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.picker = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("picker-all")
                                    .primary()
                                    .label("Open all")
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let active = self
            .active
            .and_then(|i| self.tabs.get(i))
            .map(|t| t.view.clone());
        let tab_bar = (!self.tabs.is_empty()).then(|| self.render_tab_bar(cx));
        let welcome = active.is_none().then(|| self.render_welcome(cx));
        let picker = self.picker.as_ref().map(|p| self.render_picker(p, cx));
        v_flex()
            .id("workspace")
            .key_context("Workspace")
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .on_action(cx.listener(|this, _: &Refresh, _, cx| this.refresh_active(cx)))
            .on_action(cx.listener(|this, _: &OpenFolder, window, cx| this.prompt_open(window, cx)))
            .on_action(cx.listener(|this, _: &CloseTab, window, cx| {
                if let Some(i) = this.active {
                    this.close_tab(i, window, cx);
                }
            }))
            .drag_over::<ExternalPaths>(|s, _, _, cx| s.bg(cx.theme().drop_target))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.open_paths(paths.paths().to_vec(), window, cx);
            }))
            .children(tab_bar)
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
