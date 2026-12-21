//! The graph of one repository (PRD corte 2): commit list with the graph,
//! refs and resizable columns, automatic loading at the end of the scroll,
//! the skeleton while the first page loads and the "Acelera este repo"
//! advice. A click on a row opens its detail under it (corte 3), so rows
//! are not all equally tall and the list is a gpui `list`.

mod actions;
mod commands;
mod compare;
mod credentials;
mod detail;
mod errors;
mod fetch;
mod files;
mod filters;
mod find;
mod issues;
mod navigate;
mod network;
mod operation;
mod pull_requests;
mod rebase;
mod refresh;
mod remote;
mod resume;
mod review;
mod scrollbar;
mod settings;
pub(crate) use settings::RemoteChange;
mod shared;
mod stash;
mod sync;
mod uncommitted;

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode};
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use ramal_core::integrations::{CustomProvider, IssueLinker, IssueLinking, PullRequestConfig};
use ramal_core::review::Review;
use ramal_core::settings::{
    DEFAULT_COLOURS, DateFormat, DateType, DetailPosition, MessageSettings, Presentation, Settings,
    VisibleColumns,
};
use ramal_core::state::{ColumnWidths, DialogChoices, FetchChoices, FindChoices};
use ramal_core::watch::RepoWatcher;
use ramal_core::{
    ActionQueue, DetailReader, History, HistoryConfig, LoadEvent, ParentRef, RepoSession,
};
use ramal_git::{ActionError, Fingerprint, GitError, Repo};

use self::actions::Dialog;
pub(crate) use self::credentials::AskpassGlobal;
use self::detail::{Loaded, OpenDetail, Target};
use self::filters::{BranchPicker, columns_menu};
pub(crate) use self::rebase::RebaseTodoProgram;
use self::refresh::{Pending, Reload};
use self::scrollbar::CommitsScroll;
use crate::columns::{Column, Columns, Separator};
use crate::detail_layout::{DetailHeight, centre_top};
use crate::diff_options::DiffPrefs;
use crate::diff_view::{DiffSource, DiffView, DiffViewEvent};
use crate::graph_paint::{LANE_WIDTH, Look, ROW_HEIGHT, Vertex, paint_row, paint_uncommitted};
use crate::graph_shapes::GraphStyle;
use crate::i18n::{error_text, format_number, t_count, tr};
use crate::labels::{LabelKind, RefLabel, combine, format_date, row_labels};
use crate::pager::Pager;

/// Width of a column separator in the header and of the gap between cells.
const SEPARATOR: f32 = 5.0;
/// The graph column starts wide enough for the lanes of the first page,
/// between 3 (room for its title) and this many.
const INITIAL_LANES: u16 = 12;

#[derive(Clone, Debug)]
pub struct ViewConfig {
    pub history: HistoryConfig,
    /// From this many commits a repo without commit-graph is large enough
    /// to offer writing one.
    pub large_repo: usize,
    /// Scroll an opened detail to the middle (story 28).
    pub centre_detail: bool,
    /// Show the uncommitted changes row (story 24).
    pub show_uncommitted: bool,
    /// Watch the repo for changes made outside Ramal (story 46).
    pub watch: bool,
    pub date_format: DateFormat,
    pub date_type: DateType,
    pub graph_style: GraphStyle,
    /// `0xrrggbb`; never empty.
    pub palette: Arc<[u32]>,
    /// Columns of a repo that has not chosen its own.
    pub columns: VisibleColumns,
    /// Signature, gitmoji and Markdown (PRD 02, stories 43-47).
    pub messages: MessageSettings,
    /// Dimming, combined labels, where the detail goes and how its files
    /// show (PRD 02, stories 27-32).
    pub presentation: Presentation,
    /// The global issue linking (PRD 04, story 18), under the repo's own.
    pub issue_linking: Option<IssueLinking>,
    /// The pull request providers of the user's own (PRD 04, story 24).
    pub providers: Vec<CustomProvider>,
}

impl ViewConfig {
    /// What the preferences say about a view; the rest stays. How a repo
    /// opens (`only_current_branch`) is up to who opens it.
    pub fn with_settings(mut self, s: &Settings) -> Self {
        self.history.initial = s.initial_commits;
        self.history.more = s.more_commits;
        self.centre_detail = s.centre_detail;
        self.show_uncommitted = s.show_uncommitted;
        self.date_format = s.date_format;
        self.date_type = s.date_type;
        self.graph_style = s.graph_style;
        self.palette = s.graph_colours.as_slice().into();
        self.columns = s.columns;
        self.messages = s.messages;
        self.presentation = s.presentation;
        self.issue_linking = s.integrations.issue_linking.clone();
        self.providers = s.integrations.providers.clone();
        self
    }
}

impl Default for ViewConfig {
    fn default() -> Self {
        Self {
            history: HistoryConfig::default(),
            large_repo: 10_000,
            centre_detail: true,
            show_uncommitted: true,
            watch: true,
            date_format: DateFormat::default(),
            date_type: DateType::default(),
            graph_style: GraphStyle::default(),
            palette: DEFAULT_COLOURS.into(),
            columns: VisibleColumns::default(),
            messages: MessageSettings::default(),
            presentation: Presentation::default(),
            issue_linking: None,
            providers: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Advice {
    Unknown,
    Hidden,
    Offered,
    Writing,
    Failed(String),
}

/// What the pointer is dragging, with its last position on the axis that
/// matters.
#[derive(Clone, Copy)]
enum Drag {
    Column {
        separator: Separator,
        last_x: Pixels,
    },
    /// The handle under an open detail (issue #37).
    Detail { last_y: Pixels },
    /// The handle over the detail at the bottom (PRD 02, story 31).
    Panel { last_y: Pixels },
}

/// Height of the handle at the bottom edge of an open detail.
const RESIZE_HANDLE: f32 = 6.0;

/// What an open detail shows, for tests and callers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailTarget {
    Uncommitted,
    /// A commit, by its row.
    Commit(usize),
}

/// What a repo view asks to remember between sessions (#14).
#[derive(Clone, Copy, Debug)]
pub enum RepoViewEvent {
    /// A column was resized.
    Columns(ColumnWidths),
    /// "Acelera este repo" was dismissed for good.
    AdviceDismissed,
    /// The last diff was shown this way: the next ones open the same way.
    DiffPrefs(DiffPrefs),
    /// The commit detail was resized.
    DetailHeight(f32),
    /// The view started or stopped waiting for a refresh (story 48).
    Pending(bool),
    /// A dialog was left with other options (story 37).
    DialogChoices(DialogChoices),
    /// The repo shows these columns from now on (story 15).
    VisibleColumns(VisibleColumns),
    /// The remote branches were hidden or shown (story 22).
    HideRemotes(bool),
    /// What the repo loads changed: the branch filter, its patterns, what
    /// View hides, the order or first parent (PRD 02, story 25).
    Loads,
    /// An action started or ended: the tab bar shows it (PRD 01, story 6).
    Running(bool),
    /// The fetch options of the repo changed (PRD 01, stories 11 and 12).
    Fetch(FetchChoices),
    /// Ignore Date was left ticked or not in the rebase dialog (PRD 02,
    /// story 60): the repo remembers it.
    IgnoreDate(bool),
    /// A question of git waits, or no longer: the tab bar marks the tab
    /// (PRD 01, story 26).
    Attention(bool),
    /// The options of the finder changed: Aa, .* or "Open Detail" (PRD
    /// 02, stories 3 and 6).
    Find(FindChoices),
    /// A code review started, ended or changed (PRD 03): the workspace
    /// saves [`RepoView::reviews`].
    Reviews,
    /// The display name of the repo changed (PRD 04, story 3): the
    /// workspace saves [`RepoView::display_name`] and shows it.
    DisplayName,
    /// The issue linking of this repo changed (PRD 04, story 15): the
    /// workspace saves [`RepoView::local_issue_linking`].
    IssueLinking,
    /// The configuration of pull requests of this repo changed (PRD 04,
    /// story 22): the workspace saves [`RepoView::local_pull_requests`].
    PullRequests,
}

/// What a new view starts from: the state of its repo and of the app.
#[derive(Clone, Debug, Default)]
pub struct Remembered {
    pub columns: Option<ColumnWidths>,
    pub advice_dismissed: bool,
    pub diff: DiffPrefs,
    pub detail_height: Option<f32>,
    pub dialogs: DialogChoices,
    pub visible_columns: Option<VisibleColumns>,
    pub fetch: FetchChoices,
    /// The branch patterns of the repo (PRD 02, story 17).
    pub patterns: Vec<String>,
    /// The repo has a filter of its own (PRD 02, story 25).
    pub filter_chosen: bool,
    pub hide_remote_head: bool,
    /// Ignore Date of the rebase dialog (PRD 02, story 60).
    pub ignore_date: bool,
    /// The options of the finder (PRD 02, stories 3 and 6).
    pub find: FindChoices,
    /// The code reviews of the repo (PRD 03).
    pub reviews: BTreeMap<String, Review>,
    /// The name shown for the repo, if it has one (PRD 04, story 3).
    pub display_name: Option<String>,
    /// The issue linking of this repo (PRD 04, story 15).
    pub issue_linking: Option<IssueLinking>,
    /// The configuration of pull requests of this repo (PRD 04, story 22).
    pub pull_requests: Option<PullRequestConfig>,
}

impl EventEmitter<RepoViewEvent> for RepoView {}

pub struct RepoView {
    session: Option<RepoSession>,
    config: ViewConfig,
    history: Option<History>,
    error: Option<String>,
    started: Instant,
    columns: Columns,
    graph_width_set: bool,
    pager: Pager,
    /// The columns chosen for this repo; `None` follows the preferences.
    visible_columns: Option<VisibleColumns>,
    filter: BranchPicker,
    /// The branch patterns of the repo, ticked or not.
    patterns: Vec<String>,
    /// The repo has a filter of its own; until then it opens as the
    /// preferences say.
    filter_chosen: bool,
    /// View → `origin/HEAD` unticked.
    hide_remote_head: bool,
    /// The load whose snapshots are shown; older ones are late.
    generation: u64,
    list: ListState,
    /// Items in `list`: the uncommitted row (0 or 1), then the commits.
    list_items: (usize, usize),
    uncommitted: Option<usize>,
    advice: Advice,
    separators: [FocusHandle; 4],
    focus: FocusHandle,
    drag: Option<Drag>,
    detail_height: DetailHeight,
    resize_focus: FocusHandle,
    resize_focused: bool,
    /// Height of the window, which limits the detail.
    viewport: f32,
    details: Option<DetailReader>,
    open: Option<OpenDetail>,
    /// The diff view, over the whole tab while it is open (corte 4).
    diff: Option<Entity<DiffView>>,
    /// The code review the diff view can show: of the commit, the stash or
    /// the comparison it compares (PRD 03).
    diff_review: Option<ramal_core::review::ReviewId>,
    /// The editor of the list of an interactive rebase, over the whole tab
    /// while it is open (PRD 02, story 61).
    rebase_list: Option<rebase::Editing>,
    /// How the last diff was shown; the next one opens the same way.
    diff_prefs: DiffPrefs,
    _subscriptions: Vec<Subscription>,
    tz: TimeZone,
    /// Watches the repo while the view lives.
    watcher: Option<RepoWatcher>,
    /// The tab is the one shown; hidden tabs only note that a refresh is due.
    active: bool,
    pending: Pending,
    /// A refresh under way: the old history stays on screen until the new
    /// one has as many rows.
    reload: Option<Reload>,
    /// Of the refs when the history was last loaded.
    fingerprint: Option<Fingerprint>,
    loads: usize,
    actions: Option<ActionQueue>,
    /// The write that runs (story 39; PRD 01, stories 1-9).
    running: Option<network::Running>,
    /// A push was cancelled: the remote may have it or not (PRD 01, story 4).
    push_cancelled: bool,
    action_error: Option<ActionError>,
    /// Said over the error, if the action that failed has something to add.
    action_note: Option<SharedString>,
    dialog: Option<Dialog>,
    dialog_choices: DialogChoices,
    /// The remotes of the repo, as last loaded (story 44).
    remotes: Vec<String>,
    /// Upstreams and counters for Pull and Push (PRD 01, story 15).
    sync: Option<ramal_git::SyncState>,
    /// The operation in progress and the files in conflict.
    op: operation::OperationState,
    /// Prune, Prune tags and the periodic fetch of the repo.
    fetch: FetchChoices,
    periodic: fetch::Periodic,
    /// The window has the focus: the periodic fetch only runs then.
    window_focused: bool,
    /// The questions of git for this tab (PRD 01, stories 25-29).
    credentials: credentials::Credentials,
    /// The last action that failed, for its message and its button (story 30).
    failed: Option<errors::Failed>,
    /// What the commands of a row act on (ADR 0005): the row or label
    /// whose menu was opened last, or whose detail was opened.
    selection: Option<commands::Selection>,
    /// Ignore Date of the rebase dialog, as left last time in this repo
    /// (PRD 02, story 60).
    ignore_date: bool,
    /// What HEAD reaches, while the preferences dim the rest.
    ancestry: Option<navigate::Ancestry>,
    /// A commit to select once it loads (PRD 02, stories 33 and 34).
    seek: Option<ramal_git::ObjectId>,
    /// A ref chosen in the palette whose commit is still loading.
    seeking: Option<commands::Seek>,
    /// The finder (PRD 02, stories 1-7).
    finder: find::Finder,
    /// A row selected without its detail, by the finder or Go to HEAD
    /// (PRD 02, stories 6 and 8).
    picked: Option<Target>,
    /// Go to HEAD waits for HEAD to load: its row, or `None` once
    /// everything has loaded without it.
    seeking_head: Option<async_channel::Sender<Option<usize>>>,
    /// The detail compared with a second row (PRD 02, stories 35-38).
    compare: Option<compare::Comparison>,
    /// The file whose menu opened last (story 39).
    file_target: Option<crate::file_view::FileTarget>,
    /// A file in a revision, over the tab or the diff view (story 42).
    file_view: Option<Entity<crate::file_view::FileView>>,
    _file_sub: Option<Subscription>,
    /// The code reviews of the repo, by key (PRD 03).
    reviews: BTreeMap<String, Review>,
    /// The last "Review finished", so its timer closes only that one.
    review_note: u64,
    /// The name shown for the repo, if it has one (PRD 04, story 3).
    display_name: Option<String>,
    /// What the repository settings keep of the remotes (PRD 04, stories
    /// 9 and 11).
    remote_edit: settings::RemoteEdit,
    /// The issue linking of this repo (PRD 04, story 15), and the one
    /// that applies, compiled.
    issue_linking: Option<IssueLinking>,
    linker: Option<Rc<IssueLinker>>,
    /// The configuration of pull requests of this repo (PRD 04, story 22).
    pull_requests: Option<PullRequestConfig>,
    /// The shared configuration of the repo (PRD 04, stories 27-32):
    /// `.ramal.toml` or `vscode-git-graph.json`, if either exists.
    shared: Option<ramal_core::shared_config::SharedConfig>,
    _tasks: Vec<Task<()>>,
}

impl RepoView {
    pub fn new(
        repo: Result<Repo, GitError>,
        config: ViewConfig,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let filter = BranchPicker::new(window, cx);
        let finder = find::Finder::new(window, cx);
        let mut columns = Columns::new(LANE_WIDTH * 3.0);
        columns.set_visible(config.columns);
        let mut view = Self {
            session: None,
            config,
            history: None,
            error: None,
            started: Instant::now(),
            columns,
            graph_width_set: false,
            pager: Pager::default(),
            visible_columns: None,
            filter,
            patterns: Vec::new(),
            filter_chosen: false,
            hide_remote_head: false,
            generation: 0,
            list: ListState::new(0, ListAlignment::Top, px(ROW_HEIGHT * 10.0))
                .with_uniform_item_height(px(ROW_HEIGHT)),
            list_items: (0, 0),
            uncommitted: None,
            advice: Advice::Unknown,
            separators: std::array::from_fn(|_| cx.focus_handle()),
            focus: cx.focus_handle(),
            drag: None,
            detail_height: DetailHeight::default(),
            resize_focus: cx.focus_handle(),
            resize_focused: false,
            viewport: 0.0,
            details: None,
            open: None,
            diff: None,
            diff_review: None,
            rebase_list: None,
            diff_prefs: DiffPrefs::default(),
            _subscriptions: Vec::new(),
            tz: TimeZone::system(),
            watcher: None,
            active: true,
            pending: Pending::default(),
            reload: None,
            fingerprint: None,
            loads: 0,
            actions: None,
            running: None,
            push_cancelled: false,
            action_error: None,
            action_note: None,
            dialog: None,
            dialog_choices: DialogChoices::default(),
            remotes: Vec::new(),
            sync: None,
            op: Default::default(),
            fetch: FetchChoices::default(),
            periodic: Default::default(),
            window_focused: false,
            credentials: credentials::Credentials::new(window, cx),
            failed: None,
            selection: None,
            ignore_date: false,
            ancestry: None,
            seek: None,
            seeking: None,
            finder,
            picked: None,
            seeking_head: None,
            compare: None,
            file_target: None,
            file_view: None,
            _file_sub: None,
            reviews: BTreeMap::new(),
            review_note: 0,
            display_name: None,
            remote_edit: Default::default(),
            issue_linking: None,
            linker: None,
            pull_requests: None,
            shared: None,
            _tasks: Vec::new(),
        };
        match repo {
            Ok(repo) => view.start(repo, cx),
            Err(e) => view.error = Some(open_error_message(&e)),
        }
        view
    }

    /// Starts from what was remembered. Call it right after [`Self::new`].
    pub fn restore(&mut self, r: Remembered) {
        if let Some(w) = r.columns {
            self.columns = Columns::from_widths(w);
            self.graph_width_set = true;
        }
        self.visible_columns = r.visible_columns;
        self.sync_visible_columns();
        if r.advice_dismissed && self.advice == Advice::Unknown {
            self.advice = Advice::Hidden;
        }
        self.diff_prefs = r.diff;
        if let Some(h) = r.detail_height {
            self.detail_height = DetailHeight::new(h);
        }
        self.dialog_choices = r.dialogs;
        self.fetch = r.fetch;
        self.patterns = r.patterns;
        self.filter_chosen = r.filter_chosen;
        self.hide_remote_head = r.hide_remote_head;
        self.ignore_date = r.ignore_date;
        self.finder.set_choices(r.find);
        self.reviews = r.reviews;
        self.display_name = r.display_name;
        self.issue_linking = r.issue_linking;
        self.pull_requests = r.pull_requests;
        self.sync_linker();
    }

    /// The diff layout chosen in another tab.
    pub fn set_diff_prefs(&mut self, prefs: DiffPrefs) {
        self.diff_prefs = prefs;
    }

    /// The detail height chosen in another tab.
    pub fn set_detail_height(&mut self, height: f32, cx: &mut Context<Self>) {
        self.resize_detail(|h, _| *h = DetailHeight::new(height), cx);
    }

    fn start(&mut self, repo: Repo, cx: &mut Context<Self>) {
        self.shared = ramal_core::shared_config::SharedConfig::read(repo.root());
        self.sync_linker();
        let session = RepoSession::new(repo.clone());
        self.details = Some(session.details());
        self.session = Some(session);
        self.load(self.config.history.clone(), cx);
        if self.config.watch {
            self.watch(&repo, cx);
        }
        self.init_actions(&repo);
        self.init_credentials(cx);
        self.start_periodic_fetch(cx);

        // The skeleton shows the time spent while git walks the history.
        self._tasks.push(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let waiting = this
                    .update(cx, |v, cx| {
                        cx.notify();
                        v.history.is_none() && v.error.is_none()
                    })
                    .unwrap_or(false);
                if !waiting {
                    break;
                }
            }
        }));

        let large = self.config.large_repo;
        let probe = RepoSession::new(repo.clone());
        let check = cx.background_spawn(async move { probe.should_offer_commit_graph(large) });
        self._tasks.push(cx.spawn(async move |this, cx| {
            let offer = check.await.unwrap_or(false);
            let _ = this.update(cx, |v, cx| {
                if v.advice == Advice::Unknown {
                    v.advice = if offer {
                        Advice::Offered
                    } else {
                        Advice::Hidden
                    };
                    cx.notify();
                }
            });
        }));

        self.recount(cx);
    }

    /// Keeps the list items in step with the uncommitted row and the
    /// loaded commits. Commits are only appended, so scrolled rows stay.
    fn sync_list(&mut self) {
        let offset = usize::from(self.uncommitted_row());
        let commits = self.history_len();
        let (old_offset, old_commits) = self.list_items;
        if offset != old_offset {
            self.list.splice(0..old_offset, offset);
        }
        if commits > old_commits {
            let end = offset + old_commits;
            self.list.splice(end..end, commits - old_commits);
        }
        self.list_items = (offset, commits);
    }

    /// List index of a detail target, if its row is shown.
    fn item_of(&self, t: Target) -> Option<usize> {
        let offset = self.list_items.0;
        match t {
            Target::Uncommitted => (offset == 1).then_some(0),
            Target::Commit { row, .. } => (row < self.list_items.1).then_some(row + offset),
        }
    }

    /// A click on a row: selects it with its detail. In the list, a click
    /// on the row whose detail is open closes it; at the bottom, the row
    /// stays selected (PRD 02, story 31).
    /// With Ctrl and a detail open, the row compares with it instead (PRD 02,
    /// stories 35 and 36).
    fn toggle_detail(
        &mut self,
        target: Target,
        compare: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        if compare && self.open.is_some() {
            self.compare_click(target, cx);
            return;
        }
        if self.open.as_ref().is_some_and(|o| o.target == target) {
            if !self.bottom() {
                self.close_detail(cx);
            }
            return;
        }
        self.select_row(target, true, cx);
    }

    fn close_detail(&mut self, cx: &mut Context<Self>) {
        self.compare = None;
        if let Some(ix) = self.open.take().and_then(|o| self.item_of(o.target)) {
            self.list.remeasure_items(ix..ix + 1);
        }
        cx.notify();
    }

    fn toggle_folder(&mut self, path: &str, cx: &mut Context<Self>) {
        if let Some(open) = &mut self.open
            && !open.collapsed.remove(path)
        {
            open.collapsed.insert(path.to_string());
        }
        cx.notify();
    }

    /// The target of the open detail, if any.
    pub fn open_detail(&self) -> Option<DetailTarget> {
        self.open.as_ref().map(|o| match o.target {
            Target::Uncommitted => DetailTarget::Uncommitted,
            Target::Commit { row, .. } => DetailTarget::Commit(row),
        })
    }

    /// The diff view, while it is open.
    pub fn diff(&self) -> Option<&Entity<DiffView>> {
        self.diff.as_ref()
    }

    /// A click on a file of the open detail: the diff view of the detail,
    /// with that file in view (story 32), or of the comparison (PRD 02,
    /// story 35).
    fn open_diff(&mut self, file: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = &self.open else {
            return;
        };
        if self.compare.is_some() {
            if let Some(ends) = self.compare_ends() {
                let source = DiffSource::Compare {
                    from: ends.from,
                    to: ends.to,
                    title: self.compare_title(ends),
                };
                self.show_diff(source, file, window, cx);
            }
            return;
        }
        let stash = self.open_stash();
        let source = match (&open.target, &open.loaded) {
            (Target::Commit { id, .. }, Loaded::Commit(d)) if stash.is_some() => {
                DiffSource::Stash {
                    id: *id,
                    base: d.summary.parents.first().copied(),
                    untracked: d.summary.parents.get(2).copied(),
                    title: format!(
                        "{}  {}",
                        ramal_git::Stash::name(stash.unwrap_or_default()),
                        d.summary.message.lines().next().unwrap_or_default()
                    ),
                }
            }
            (Target::Commit { id, .. }, Loaded::Commit(d)) => {
                let hash = id.to_string();
                let subject = d.summary.message.lines().next().unwrap_or_default();
                DiffSource::Commit {
                    id: *id,
                    parent: d.summary.parents.first().copied(),
                    title: format!("{}  {subject}", &hash[..8]),
                }
            }
            (Target::Uncommitted, Loaded::Uncommitted(_)) => DiffSource::Uncommitted,
            _ => return,
        };
        self.show_diff(source, file, window, cx);
    }

    /// The diff view of `source` over the tab, with `file` in view.
    fn show_diff(
        &mut self,
        source: DiffSource,
        file: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = &self.session else {
            return;
        };
        self.diff_review = review::review_id_of(&source);
        let reader = session.diffs();
        let prefs = self.diff_prefs;
        let menu = Self::file_menu(cx);
        let view = cx
            .new(|cx| DiffView::new(source, reader, file, prefs, window, cx).with_file_menu(menu));
        let sub = cx.subscribe_in(
            &view,
            window,
            |this, _, e: &DiffViewEvent, window, cx| match e {
                DiffViewEvent::Close => {
                    this.diff = None;
                    this.diff_review = None;
                    window.focus(&this.focus, cx);
                    cx.notify();
                }
                DiffViewEvent::Prefs(p) => {
                    this.diff_prefs = *p;
                    cx.emit(RepoViewEvent::DiffPrefs(*p));
                }
                DiffViewEvent::StartReview => this.start_review(cx),
                DiffViewEvent::EndReview => this.end_review(cx),
                DiffViewEvent::ReviewClicked(path) => this.review_mark(path, window, cx),
                DiffViewEvent::ReviewChecked(path, true) => this.review_mark(path, window, cx),
                DiffViewEvent::ReviewChecked(path, false) => this.review_unmark(path, cx),
            },
        );
        self._subscriptions = vec![sub];
        self.diff = Some(view);
        self.file_view = None;
        // Opening the diff view of a review is activity (PRD 03, story 16).
        if self.diff_review_context().is_some() {
            self.touch_review(cx);
        }
        self.sync_diff_review(cx);
        cx.notify();
    }

    /// Whether the signature of the open detail is known, or not asked for
    /// (PRD 02, story 43).
    pub fn signature_loaded(&self) -> bool {
        self.open
            .as_ref()
            .is_some_and(|o| !matches!(o.signature, detail::SignatureLoad::Loading))
    }

    /// Whether the open detail has finished loading.
    pub fn detail_loaded(&self) -> bool {
        self.open
            .as_ref()
            .is_some_and(|o| !matches!(o.loaded, Loaded::Loading))
    }

    fn apply(&mut self, event: LoadEvent, cx: &mut Context<Self>) {
        if let LoadEvent::Snapshot(h) = &event {
            if h.generation() < self.generation {
                return;
            }
            self.filter_loaded(h, cx);
        }
        match event {
            LoadEvent::Snapshot(h) if self.reload.is_some() => self.reloaded(h, cx),
            LoadEvent::Snapshot(h) => {
                if !self.graph_width_set && !h.is_empty() {
                    let lanes = (0..h.len())
                        .map(|r| h.graph_width(r))
                        .max()
                        .unwrap_or(1)
                        .clamp(3, INITIAL_LANES);
                    self.columns = Columns::new(lanes as f32 * LANE_WIDTH + LANE_WIDTH / 2.0);
                    self.sync_visible_columns();
                    self.graph_width_set = true;
                }
                self.history = Some(h);
                self.sync_list();
            }
            LoadEvent::Failed(e) => self.error = Some(error_text(&e)),
        }
        self.continue_seek(cx);
        self.seek();
        self.continue_head();
        self.find_more(cx);
        cx.notify();
    }

    pub fn history_len(&self) -> usize {
        self.history.as_ref().map_or(0, History::len)
    }

    pub fn head_row(&self) -> Option<usize> {
        self.history.as_ref()?.head_row()
    }

    pub fn columns(&self) -> &Columns {
        &self.columns
    }

    /// Files of the uncommitted changes row, once counted.
    pub fn uncommitted(&self) -> Option<usize> {
        self.uncommitted
    }

    /// Whether the commit-graph check has finished.
    pub fn advice_checked(&self) -> bool {
        self.advice != Advice::Unknown
    }

    /// The uncommitted changes row shows above the commits (story 24),
    /// once the history has commits.
    fn uncommitted_row(&self) -> bool {
        self.uncommitted.is_some_and(|n| n > 0) && self.history_len() > 0
    }

    /// A commit row is being laid out: the list draws the visible rows
    /// plus some overdraw, so this tells how far down the user has seen.
    fn on_row_rendered(&mut self, row: usize) {
        let Some(h) = &self.history else { return };
        if self
            .pager
            .wants_more(row..row + 1, h.len(), h.is_complete())
            && let Some(s) = &self.session
        {
            s.load_more();
        }
    }

    fn accept_advice(&mut self, cx: &mut Context<Self>) {
        let Some(s) = &self.session else { return };
        self.advice = Advice::Writing;
        let writer = RepoSession::new(s.repo().clone());
        let write = cx.background_spawn(async move { writer.write_commit_graph() });
        self._tasks.push(cx.spawn(async move |this, cx| {
            let result = write.await;
            let _ = this.update(cx, |v, cx| {
                v.advice = match result {
                    Ok(()) => Advice::Hidden,
                    Err(e) => Advice::Failed(error_text(&e)),
                };
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn render_advice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = cx.theme();
        let text = match &self.advice {
            Advice::Unknown | Advice::Hidden => return None,
            Advice::Offered => tr!("repo.speed_up.offer"),
            Advice::Writing => tr!("repo.speed_up.writing"),
            Advice::Failed(e) => tr!("repo.speed_up.failed", error = e),
        };
        let offered = self.advice == Advice::Offered;
        Some(
            h_flex()
                .id("speed-up")
                .test_support()
                .gap_2()
                .px_3()
                .py_1()
                .text_sm()
                .bg(theme.secondary)
                .border_b_1()
                .border_color(theme.border)
                .child(div().flex_1().min_w_0().child(text))
                .when(offered, |d| {
                    d.child(
                        Button::new("speed-up-accept")
                            .small()
                            .primary()
                            .label(tr!("repo.speed_up.accept"))
                            .on_click(cx.listener(|this, _, _, cx| this.accept_advice(cx))),
                    )
                })
                .when(self.advice != Advice::Writing, |d| {
                    d.child(
                        Button::new("speed-up-dismiss")
                            .small()
                            .ghost()
                            .label(tr!("repo.speed_up.dismiss"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.advice = Advice::Hidden;
                                cx.emit(RepoViewEvent::AdviceDismissed);
                                cx.notify();
                            })),
                    )
                })
                .into_any_element(),
        )
    }

    fn render_header(&self, focused: [bool; 4], cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let cell = |id: &'static str, title: SharedString| {
            div()
                .id(id)
                .test_support()
                .flex_none()
                .overflow_hidden()
                .truncate()
                .px_1()
                .child(title)
        };
        let view = cx.entity().downgrade();
        let visible = self.columns_shown();
        let mut header = h_flex()
            .id("header")
            .context_menu(move |menu, _, _| columns_menu(menu, visible, view.clone()))
            .h(px(ROW_HEIGHT))
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.muted_foreground)
            .border_b_1()
            .border_color(theme.border);
        let cells: [(Column, &'static str, SharedString); 5] = [
            (Column::Graph, "col-graph", tr!("column.graph")),
            (
                Column::Description,
                "col-description",
                tr!("column.description"),
            ),
            (Column::Date, "col-date", tr!("column.date")),
            (Column::Author, "col-author", tr!("column.author")),
            (Column::Commit, "col-commit", tr!("column.commit")),
        ];
        let separators = self.columns.separators();
        for (i, (col, id, title)) in cells.into_iter().enumerate() {
            if !self.columns.is_visible(col) {
                continue;
            }
            let c = cell(id, title);
            header = header.child(if col == Column::Description {
                c.flex_1().min_w(px(self.columns.width(col)))
            } else {
                c.w(px(self.columns.width(col)))
            });
            if let Some(&sep) = Separator::ALL.get(i)
                && separators.contains(&sep)
            {
                header = header.child(self.render_separator(sep, i, focused[i], &theme, cx));
            }
        }
        header.into_any_element()
    }

    fn render_separator(
        &self,
        sep: Separator,
        i: usize,
        focused: bool,
        theme: &component::Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(sep.id())
            .test_support()
            .track_focus(&self.separators[i])
            .flex_none()
            .w(px(SEPARATOR))
            .h_full()
            .cursor_col_resize()
            .child(div().mx_auto().w(px(1.)).h_full().bg(if focused {
                theme.ring
            } else {
                theme.border
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    window.focus(&this.separators[i], cx);
                    this.drag = Some(Drag::Column {
                        separator: sep,
                        last_x: e.position.x,
                    });
                    cx.stop_propagation();
                }),
            )
            .on_key_down(cx.listener(move |this, e: &KeyDownEvent, _, cx| {
                let right = match e.keystroke.key.as_str() {
                    "left" => false,
                    "right" => true,
                    _ => return,
                };
                this.columns.nudge(sep, right);
                cx.emit(RepoViewEvent::Columns(this.columns.widths()));
                cx.stop_propagation();
                cx.notify();
            }))
    }

    fn render_body(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        if let Some(e) = &self.error {
            return div()
                .id("load-error")
                .test_support()
                .p_4()
                .text_color(theme.danger)
                .child(e.clone())
                .into_any_element();
        }
        let Some(h) = &self.history else {
            let secs = self.started.elapsed().as_secs();
            return v_flex()
                .id("skeleton")
                .test_support()
                .gap_2()
                .p_3()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(tr!("repo.reading", seconds = secs)),
                )
                .children((0..12).map(|i| {
                    Skeleton::new()
                        .h(px(ROW_HEIGHT - 10.0))
                        .w(relative(0.45 + 0.05 * (i % 5) as f32))
                }))
                .into_any_element();
        };
        if h.is_empty() {
            return v_flex()
                .id("empty-repo")
                .test_support()
                .size_full()
                .items_center()
                .justify_center()
                .gap_1()
                .child(div().text_lg().child(tr!("repo.empty")))
                .child(div().text_sm().text_color(theme.muted_foreground).child(
                    match self.uncommitted {
                        Some(n) if n > 0 => t_count!("repo.empty_uncommitted", n),
                        _ => tr!("repo.empty_hint").to_string(),
                    },
                ))
                .into_any_element();
        }

        let list = list(
            self.list.clone(),
            cx.processor(|this, ix: usize, _window, cx| this.render_item(ix, cx)),
        )
        .size_full();
        // Always shown: a long history needs to say where in it you are. It
        // only measures the rows loaded so far, and grows as pages arrive.
        let handle = CommitsScroll {
            list: self.list.clone(),
            items: self.list_items.0 + self.list_items.1,
            open: self
                .open
                .as_ref()
                .filter(|_| !self.bottom())
                .and_then(|o| self.item_of(o.target))
                .map(|ix| (ix, self.detail_px())),
        };
        let scrollbar = Scrollbar::vertical(&handle)
            .id("commits-scrollbar")
            .mode(ScrollbarMode::Always);
        div()
            .id("commits")
            .test_support()
            .relative()
            .flex_1()
            .min_h_0()
            .child(list)
            .child(scrollbar)
            .into_any_element()
    }

    /// Item `ix` of the list: a row, and its detail under it when open.
    fn render_item(&mut self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let offset = self.list_items.0;
        let target = match ix.checked_sub(offset) {
            None => Target::Uncommitted,
            Some(row) => {
                self.on_row_rendered(row);
                let Some(h) = &self.history else {
                    return div().into_any_element();
                };
                Target::Commit {
                    row,
                    id: h.hash(row),
                }
            }
        };
        let row = self.render_row(ix, offset, cx);
        let row = div().w_full().child(row).on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                let compare = e.modifiers.secondary(cx);
                this.toggle_detail(target, compare, window, cx);
            }),
        );
        if self.bottom() || self.open.as_ref().is_none_or(|o| o.target != target) {
            return row.into_any_element();
        }
        v_flex()
            .w_full()
            .child(row)
            .child(
                h_flex()
                    .w_full()
                    .child(self.render_continuing_lines(target))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .relative()
                            .child(self.render_detail(cx))
                            .child(self.render_resize_handle(cx)),
                    ),
            )
            .into_any_element()
    }

    /// Height of an open detail in the current window.
    fn detail_px(&self) -> f32 {
        self.detail_height.get(self.viewport)
    }

    /// A new height for the open detail: its item is measured again.
    fn resize_detail(
        &mut self,
        change: impl FnOnce(&mut DetailHeight, f32),
        cx: &mut Context<Self>,
    ) {
        change(&mut self.detail_height, self.viewport);
        if let Some(ix) = self.open.as_ref().and_then(|o| self.item_of(o.target)) {
            self.list.remeasure_items(ix..ix + 1);
        }
        cx.notify();
    }

    /// The handle along the bottom edge of the open detail: drag it, or
    /// focus it and use ↑ ↓, to change the height (issue #37).
    fn render_resize_handle(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let focused = self.resize_focused;
        div()
            .id("detail-resize")
            .test_support()
            .track_focus(&self.resize_focus)
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(RESIZE_HANDLE))
            .cursor_row_resize()
            .when(focused, |d| d.border_b_2().border_color(theme.ring))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    window.focus(&this.resize_focus, cx);
                    this.drag = Some(Drag::Detail {
                        last_y: e.position.y,
                    });
                    cx.stop_propagation();
                }),
            )
            // ↑ ↓ resize it while focused: as keys, and as the actions they
            // are in a tab, which come first (PRD 02, story 34).
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                if let Some(down) = arrow(e) {
                    this.nudge_detail(down, cx);
                    cx.stop_propagation();
                }
            }))
            .on_action(
                cx.listener(|this, _: &crate::commands::SelectPreviousRow, _, cx| {
                    this.nudge_detail(false, cx);
                }),
            )
            .on_action(
                cx.listener(|this, _: &crate::commands::SelectNextRow, _, cx| {
                    this.nudge_detail(true, cx);
                }),
            )
            .into_any_element()
    }

    /// ↑ (`down == false`) or ↓ on a focused handle of the detail.
    fn nudge_detail(&mut self, down: bool, cx: &mut Context<Self>) {
        self.resize_detail(|h, viewport| h.nudge(down, viewport), cx);
        cx.emit(RepoViewEvent::DetailHeight(self.detail_height.chosen()));
    }

    /// The lines that leave the row of an open detail go on, straight,
    /// past the detail to the next row.
    fn render_continuing_lines(&self, target: Target) -> AnyElement {
        let graph_w = self.columns.width(Column::Graph);
        let lanes = match (target, &self.history) {
            (Target::Commit { row, .. }, Some(h)) => {
                crate::graph_paint::lanes_below(&h.graph_row(row))
            }
            _ => Vec::new(),
        };
        let palette = self.config.palette.clone();
        div()
            .flex_none()
            .w(px(graph_w))
            .h(px(self.detail_px()))
            .overflow_hidden()
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        crate::graph_paint::paint_straight(&lanes, &palette, bounds, window)
                    },
                )
                .size_full(),
            )
            .into_any_element()
    }

    fn render_row(&self, ix: usize, offset: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let h = self
            .history
            .as_ref()
            .expect("rows only exist with a history");
        let graph_w = self.columns.width(Column::Graph);
        let fixed = |c: Column| {
            div()
                .flex_none()
                .w(px(self.columns.width(c)))
                .px_1()
                .overflow_hidden()
                .truncate()
        };
        let row = h_flex()
            .h(px(ROW_HEIGHT))
            .w_full()
            .gap(px(SEPARATOR))
            .text_sm()
            .hover(|d| d.bg(theme.list_hover));

        // The second row of a comparison shows selected too (PRD 02, story 36).
        let selected_item = self.selected_target().and_then(|t| self.item_of(t)) == Some(ix)
            || self.compared_item() == Some(ix);
        let row = row.when(selected_item, |d| d.bg(theme.list_active));

        if ix < offset {
            let n = self.uncommitted.unwrap_or(0);
            let head = h.head_row();
            let lane = head.map_or(0, |r| h.graph_row(r).lane);
            let line_down = head == Some(0);
            let view = cx.entity().downgrade();
            return row
                .id("uncommitted")
                .test_support()
                .context_menu(move |menu, window, cx| {
                    Self::select_for_menu(&view, commands::Selection::Uncommitted, menu, window, cx)
                })
                .text_color(theme.muted_foreground)
                .child(
                    div()
                        .flex_none()
                        .w(px(graph_w))
                        .h_full()
                        .overflow_hidden()
                        .child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, window, _| {
                                    paint_uncommitted(lane, line_down, bounds, window)
                                },
                            )
                            .size_full(),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .px_1()
                        .truncate()
                        .italic()
                        .child(tr!("repo.uncommitted", count = format_number(n))),
                )
                .into_any_element();
        }

        let r = ix - offset;
        let graph_row = h.graph_row(r);
        let is_head = h.head_row() == Some(r);
        let last = r + 1 == h.len();
        let style = self.config.graph_style;
        let palette = self.config.palette.clone();
        let lanes = h.graph_width(r) as f32;
        let bg = theme.background;
        let (author, _) = h.author(r);
        let mut labels = row_labels(h, r, !self.hide_remote_head);
        if self.config.presentation.combine_labels
            && let Some(sync) = &self.sync
        {
            labels = combine(labels, &sync.upstreams);
        }
        // The finder marks the rows that match, and the current one more
        // (PRD 02, story 4); neither is dimmed (story 28).
        let (matched, current) = self.finder.row_state(h, r);
        let mark = theme.warning.opacity(0.45);
        let dim = self.dimmed(h, r, selected_item || current);
        let fade = |d: Div| if dim { d.opacity(0.5) } else { d };
        let tip = SharedString::from(self.vertex_text(h, r, &labels));
        let vertex_x = graph_row.lane as f32 * LANE_WIDTH;
        let hash = h.hash(r).to_string();
        let stash = h.stash(r);
        let menu_stash = stash.map(|n| stash::MenuStash {
            name: ramal_git::Stash::name(n),
            hash: hash.clone(),
        });
        let vertex = match (stash, is_head) {
            (Some(_), _) => Vertex::Stash,
            (None, true) => Vertex::Head,
            (None, false) => Vertex::Commit,
        };
        let commit = commands::menu_commit(h, r);
        let view = cx.entity().downgrade();
        let secs = match self.config.date_type {
            DateType::Author => h.author_time(r),
            DateType::Commit => h.commit_time(r),
        };
        let now = Timestamp::now().as_second();
        let date = format_date(secs, &self.tz, self.config.date_format, now);
        let full_date = format_date(secs, &self.tz, DateFormat::DateTime, now);
        let show = |c: Column| self.columns.is_visible(c);
        let hash_marks = match self.found_in_hash(matched, &hash, 8) {
            0 => self.found_in(matched, &hash[..8]),
            n => std::iter::once(0..n).collect(),
        };

        row.id(("row", r))
            .test_support()
            .context_menu(move |menu, window, cx| {
                let selection = match &menu_stash {
                    Some(s) => commands::Selection::Stash(s.clone()),
                    None => commands::Selection::Commit(commit.clone()),
                };
                Self::select_for_menu(&view, selection, menu, window, cx)
            })
            .when(is_head && !selected_item, |d| {
                d.bg(theme.accent.opacity(0.5))
            })
            .when(matched && !current, |d| d.bg(theme.warning.opacity(0.12)))
            .when(current, |d| d.bg(theme.warning.opacity(0.3)))
            .child(
                div()
                    .flex_none()
                    .w(px(graph_w))
                    .h_full()
                    .relative()
                    .overflow_hidden()
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                let look = Look {
                                    style,
                                    palette: &palette,
                                    dim,
                                };
                                paint_row(&graph_row, look, vertex, last, bg, bounds, window)
                            },
                        )
                        .w(px(lanes * LANE_WIDTH))
                        .h_full(),
                    )
                    // The vertex says more after a while (PRD 02, story 29).
                    .child(
                        div()
                            .id(("vertex", r))
                            .test_support()
                            .absolute()
                            .top_0()
                            .left(px(vertex_x))
                            .w(px(LANE_WIDTH))
                            .h(px(ROW_HEIGHT))
                            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx)),
                    ),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_w(px(self.columns.width(Column::Description)))
                    .gap_1()
                    .px_1()
                    .overflow_hidden()
                    .children(stash.map(|n| self.render_stash_label(n, cx)))
                    .children(labels.into_iter().map(|l| self.render_label(l, cx)))
                    .children(self.render_review_icon(h.hash(r), r, cx))
                    .child(fade(div().min_w_0().truncate().child(self.subject_marked(
                        h.subject(r),
                        matched,
                        cx,
                    )))),
            )
            .when(show(Column::Date), |d| {
                d.child(
                    fade(fixed(Column::Date))
                        .id("date")
                        .text_color(theme.muted_foreground)
                        .child(marked(self.found_in(matched, &date), date, mark))
                        .tooltip(move |window, cx| {
                            Tooltip::new(full_date.clone()).build(window, cx)
                        }),
                )
            })
            .when(show(Column::Author), |d| {
                d.child(
                    fade(fixed(Column::Author))
                        .text_color(theme.muted_foreground)
                        .child(marked(
                            self.found_in(matched, author),
                            author.to_string(),
                            mark,
                        )),
                )
            })
            .when(show(Column::Commit), |d| {
                d.child(
                    fade(fixed(Column::Commit))
                        .font_family("monospace")
                        .text_color(theme.muted_foreground)
                        .child(marked(hash_marks, hash[..8].to_string(), mark)),
                )
            })
            .into_any_element()
    }
}

impl Render for RepoView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.viewport = f32::from(window.viewport_size().height);
        self.resize_focused = self.resize_focus.is_focused(window);
        let theme = cx.theme().clone();
        self.sync_branch_picker(window, cx);
        let filters = self.render_filters(cx);
        let finder = self.render_finder(cx);
        let operation = self.render_operation(cx);
        let advice = self.render_advice(cx);
        let status = self.render_action_status(cx);
        let push_cancelled = self.render_push_cancelled(cx);
        let dialog = self.render_dialog(cx);
        let question = self.render_question(window, cx);
        let cancelled = self.render_cancelled(cx);
        let focused = std::array::from_fn(|i| self.separators[i].is_focused(window));
        let header = self.render_header(focused, cx);
        self.sync_ancestry();
        let body = self.render_body(cx);
        let opened = self.session.is_some();
        // The detail at the bottom (PRD 02, story 31), once there are rows.
        let rows = self.history.as_ref().is_some_and(|h| !h.is_empty());
        // The diff view, a file view or the editor of the rebase list take
        // the tab.
        let covered = self.diff.is_some() || self.file_view.is_some() || self.rebase_list.is_some();
        let bottom = (opened && rows && !covered && self.error.is_none() && self.bottom())
            .then(|| self.render_bottom(cx));
        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .id("repo-view")
            .key_context(crate::menus::GRAPH)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                // Esc ends a comparison first (PRD 02, story 36).
                if e.keystroke.key == "escape" && this.compare.is_some() {
                    this.end_compare(cx);
                    cx.stop_propagation();
                } else if e.keystroke.key == "escape" && this.open.is_some() {
                    this.close_detail(cx);
                    cx.stop_propagation();
                } else if e.keystroke.key == "escape" && this.picked.take().is_some() {
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            // In a field, Ctrl+F and Ctrl+H are the field's: the finder and
            // Go to HEAD all the same (PRD 02, stories 1 and 8).
            .on_action(
                cx.listener(|this, _: &gpui_kit::component::input::Search, window, cx| {
                    this.command(crate::commands::Command::Find, window, cx);
                }),
            )
            .on_action(cx.listener(
                |this, _: &gpui_kit::component::input::Replace, window, cx| {
                    this.command(crate::commands::Command::GoToHead, window, cx);
                },
            ))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                let Some(drag) = &mut this.drag else { return };
                if e.pressed_button != Some(MouseButton::Left) {
                    this.drag = None;
                    return;
                }
                match drag {
                    Drag::Column { separator, last_x } => {
                        let dx = e.position.x - *last_x;
                        *last_x = e.position.x;
                        let sep = *separator;
                        this.columns.drag(sep, f32::from(dx));
                        cx.notify();
                    }
                    Drag::Detail { last_y } => {
                        let dy = f32::from(e.position.y - *last_y);
                        *last_y = e.position.y;
                        this.resize_detail(|h, viewport| h.drag(dy, viewport), cx);
                    }
                    Drag::Panel { last_y } => {
                        // The edge is on top: up makes the panel taller.
                        let dy = f32::from(*last_y - e.position.y);
                        *last_y = e.position.y;
                        this.resize_detail(|h, viewport| h.drag(dy, viewport), cx);
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| match this.drag.take() {
                    Some(Drag::Column { .. }) => {
                        cx.emit(RepoViewEvent::Columns(this.columns.widths()));
                    }
                    Some(Drag::Detail { .. } | Drag::Panel { .. }) => {
                        cx.emit(RepoViewEvent::DetailHeight(this.detail_height.chosen()));
                    }
                    None => {}
                }),
            )
            .children(operation)
            .children(advice)
            .children(push_cancelled)
            .children(cancelled)
            .children(status)
            .when(!opened, |d| {
                d.child(
                    div()
                        .id("open-error")
                        .test_support()
                        .p_4()
                        .text_color(theme.danger)
                        .child(self.error.clone().unwrap_or_default()),
                )
            })
            // A file in a revision goes over the diff view it came from
            // (PRD 02, story 42).
            .when_some(self.file_view.clone(), |d, f| d.child(f))
            .when(self.file_view.is_none(), |d| {
                d.when_some(self.diff.clone(), |d, diff| d.child(diff))
            })
            .when_some(self.rebase_editor().cloned(), |d, e| d.child(e))
            .when(opened && !covered, |d| {
                d.child(filters).children(finder).child(header).child(body)
            })
            .children(bottom)
            .relative()
            .children(dialog)
            .children(question)
    }
}

/// ↓ (`true`) or ↑.
fn arrow(e: &KeyDownEvent) -> Option<bool> {
    match e.keystroke.key.as_str() {
        "up" => Some(false),
        "down" => Some(true),
        _ => None,
    }
}

/// Why a repo could not be opened (PRD story 10), with what to do next.
fn open_error_message(e: &GitError) -> String {
    format!("{}.", error_text(e))
}

/// `text` with the ranges the finder found on a background (PRD 02, story
/// 4).
fn marked(ranges: Vec<std::ops::Range<usize>>, text: String, bg: Hsla) -> StyledText {
    let style = HighlightStyle {
        background_color: Some(bg),
        ..HighlightStyle::default()
    };
    StyledText::new(text).with_highlights(ranges.into_iter().map(|r| (r, style)))
}
