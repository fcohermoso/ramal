//! The commands of Ramal (ADR 0005, PRD 02 story 15): each one is a gpui
//! action without parameters that acts on the active tab and its
//! selection, and one table gives its label, its group, its keywords and
//! whether it can run now. Menus, shortcuts and the palette
//! ([`crate::palette`]) ask the same table, so a blocked command gives the
//! same reason everywhere.
//!
//! Whether a command can run is decided on [`Facts`], a plain snapshot of
//! the window, so it is tested without one.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::notification::{Notification, NotificationType};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;
use ramal_git::{DropBlocked, OperationKind};

use crate::i18n::{t_count, tr};

/// Where the palette lists a command. The menus of a row use the groups
/// that the palette leaves out (ADR 0005).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    Global,
    Repository,
    /// The commit selected.
    Commit,
    Branch,
    RemoteBranch,
    Tag,
    Stash,
    Uncommitted,
    /// The operation in progress.
    Operation,
    /// A file of the detail, of a comparison or of the diff view (PRD 02,
    /// story 39).
    File,
    /// The code review of what is shown (PRD 03).
    Review,
}

impl Group {
    /// Whether the palette lists it (PRD 02, story 10); the actions on a
    /// concrete branch, tag or stash stay in their menus (story 11).
    pub fn in_palette(self) -> bool {
        matches!(
            self,
            Group::Global | Group::Repository | Group::Commit | Group::Operation | Group::Review
        )
    }
}

/// A row of the table.
#[derive(Debug)]
pub struct Spec {
    pub command: Command,
    /// The key of its label in `locales/*.yml`.
    pub label: &'static str,
    pub group: Group,
    /// Other names to find it by, in English and as git calls them.
    pub keywords: &'static [&'static str],
}

macro_rules! commands {
    ($($name:ident: $group:ident, $label:literal, [$($kw:literal),*];)*) => {
        actions!(ramal, [$($name),*]);

        /// A command of Ramal: one per action.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Command {
            $($name),*
        }

        /// The table of commands (ADR 0005), in the order of their menus.
        pub static TABLE: &[Spec] = &[
            $(Spec {
                command: Command::$name,
                label: $label,
                group: Group::$group,
                keywords: &[$($kw),*],
            }),*
        ];

        impl Command {
            /// The gpui action that launches it.
            pub fn action(self) -> Box<dyn Action> {
                match self {
                    $(Command::$name => Box::new($name)),*
                }
            }

            /// The command of a gpui action, if it is one of Ramal's.
            pub fn of_action(action: &dyn Action) -> Option<Self> {
                let any = action.as_any();
                $(if any.is::<$name>() {
                    return Some(Command::$name);
                })*
                None
            }
        }

        /// Sends every command that reaches `element` to `f`.
        pub(crate) fn on_commands<T: 'static>(
            element: Stateful<Div>,
            cx: &mut Context<T>,
            f: fn(&mut T, Command, &mut Window, &mut Context<T>),
        ) -> Stateful<Div> {
            element
                $(.on_action(cx.listener(move |this, _: &$name, window, cx| {
                    f(this, Command::$name, window, cx)
                })))*
        }
    };
}

commands! {
    // Global.
    OpenFolder: Global, "menu.open_folder", ["open", "repository", "folder"];
    CloseTab: Global, "menu.close_tab", ["close", "tab"];
    OpenPreferences: Global, "menu.preferences", ["settings", "options", "preferences"];
    Quit: Global, "menu.quit", ["exit", "quit"];
    About: Global, "menu.about", ["about", "version"];
    OpenWebsite: Global, "menu.website", ["github", "website", "help"];
    // Only in the copy that updates itself (PRD 05, story 15). The second is
    // the button of the note of a newer version, not of the palette.
    CheckForUpdates: Global, "updates.check", ["update", "actualizar", "version", "upgrade"];
    InstallUpdate: Global, "updates.install", ["update", "install", "restart"];
    // The palette (PRD 02, stories 9-11): it opens itself, never lists
    // itself, and goes to another tab or to a ref.
    OpenCommandPalette: Global, "palette.open", ["command", "palette"];
    NextTab: Global, "palette.next_tab", ["tab", "next", "switch"];
    PreviousTab: Global, "palette.previous_tab", ["tab", "previous", "switch"];
    // Repository.
    Refresh: Repository, "menu.refresh", ["refresh", "reload"];
    // The settings of the repo (PRD 04, story 1): writes in git wait in
    // each button of the panel, not here.
    OpenRepoSettings: Repository, "menu.repo_settings", ["settings", "repository", "remote", "user", "name", "email", "issues", "pull request", "config"];
    // The shared configuration (PRD 04, story 31): only from the palette
    // and the section Share. It only writes .ramal.toml, so it never waits.
    ExportRepoConfig: Repository, "share.export", ["export", "share", ".ramal.toml", "config", "issues", "pull request"];
    Fetch: Repository, "fetch.button", ["fetch"];
    Pull: Repository, "sync.pull", ["pull"];
    Push: Repository, "sync.push", ["push"];
    ToggleRemotes: Repository, "menu.toggle_remotes", ["remote", "branches"];
    ToggleGraphStyle: Repository, "menu.toggle_graph_style", ["graph", "style"];
    // How messages show (PRD 02, stories 46 and 47): preferences of the
    // app, like the graph style.
    ToggleShortcodes: Repository, "menu.toggle_shortcodes", ["gitmoji", "emoji", "shortcodes", "messages"];
    ToggleMarkdown: Repository, "menu.toggle_markdown", ["markdown", "messages", "bold", "code"];
    // How the graph and the detail show (PRD 02, stories 27-32): also
    // preferences of the app. The detail position and the file view are
    // one command per value.
    ToggleDimMerges: Repository, "menu.dim_merges", ["dim", "merges", "fade", "view"];
    ToggleDimNotHead: Repository, "menu.dim_not_head", ["dim", "head", "ancestors", "fade", "view"];
    ToggleCombineLabels: Repository, "menu.combine_labels", ["combine", "upstream", "labels", "remote", "tracking"];
    DetailInline: Repository, "command.detail_inline", ["detail", "inline", "layout"];
    DetailBottom: Repository, "command.detail_bottom", ["detail", "bottom", "panel", "layout"];
    FilesAsTree: Repository, "command.files_tree", ["files", "tree", "folders"];
    FilesAsList: Repository, "command.files_list", ["files", "list", "paths"];
    // What the tab loads (PRD 02, stories 18-23): the options of View. The
    // order is one command per value, as the table has no parameters.
    ToggleTags: Repository, "menu.toggle_tags", ["tags", "show", "hide", "view"];
    ToggleStashes: Repository, "menu.toggle_stashes", ["stash", "stashes", "show", "hide"];
    ToggleRemoteHead: Repository, "menu.toggle_remote_head", ["origin/HEAD", "remote", "head"];
    OrderByCommitDate: Repository, "command.order_date", ["order", "sort", "date", "--date-order"];
    OrderByAuthorDate: Repository, "command.order_author_date", ["order", "sort", "author", "--author-date-order"];
    OrderTopologically: Repository, "command.order_topo", ["order", "sort", "topological", "--topo-order"];
    ToggleFirstParent: Repository, "menu.first_parent", ["first-parent", "--first-parent", "mainline", "merges"];
    GoToRef: Repository, "palette.go_to_ref", ["go", "branch", "tag", "ref", "checkout"];
    // The finder and Go to HEAD (PRD 02, stories 1-8).
    Find: Repository, "find.open", ["find", "search", "filter", "commit", "hash"];
    GoToHead: Repository, "find.go_to_head", ["head", "go", "current", "checkout"];
    NextStash: Repository, "command.next_stash", ["stash", "next"];
    PreviousStash: Repository, "command.previous_stash", ["stash", "previous"];
    // The commit selected.
    AddTag: Commit, "menu.commit.add_tag", ["tag"];
    CreateBranch: Commit, "menu.commit.create_branch", ["branch"];
    CheckoutCommit: Commit, "menu.commit.checkout", ["checkout", "detach"];
    CherryPick: Commit, "menu.commit.cherry_pick", ["cherry-pick"];
    Revert: Commit, "menu.commit.revert", ["revert"];
    MergeCommit: Commit, "menu.commit.merge", ["merge"];
    ResetToCommit: Commit, "menu.commit.reset", ["reset"];
    // Rewriting the current branch (PRD 02, stories 58 and 69).
    RebaseOnCommit: Commit, "menu.commit.rebase", ["rebase", "onto", "base"];
    DropCommit: Commit, "menu.commit.drop", ["drop", "remove", "rebase"];
    // Comparing with the row selected or with the uncommitted changes (PRD
    // 02, stories 35-38): on a commit or a stash.
    CompareWithSelected: Commit, "compare.with_selected", ["compare", "diff", "range", "versus"];
    CompareWithUncommitted: Commit, "compare.with_uncommitted", ["compare", "diff", "working", "uncommitted"];
    CopyCommitHash: Commit, "menu.commit.copy_hash", ["copy", "hash", "sha"];
    CopyCommitSubject: Commit, "menu.commit.copy_subject", ["copy", "subject", "message"];
    // Moving with the detail open (PRD 02, story 34).
    SelectPreviousRow: Commit, "command.previous_row", ["up", "previous", "row"];
    SelectNextRow: Commit, "command.next_row", ["down", "next", "row"];
    GoToChild: Commit, "command.go_to_child", ["child", "up", "navigate"];
    GoToParent: Commit, "command.go_to_parent", ["parent", "first-parent", "down", "navigate"];
    GoToOtherChild: Commit, "command.go_to_other_child", ["child", "sibling", "navigate"];
    GoToSecondParent: Commit, "command.go_to_second_parent", ["parent", "merge", "second", "navigate"];
    // A local branch; Copy Branch Name also for a remote one.
    CheckoutBranch: Branch, "menu.branch.checkout", ["checkout", "switch"];
    RenameBranch: Branch, "menu.branch.rename", ["rename", "branch"];
    DeleteBranch: Branch, "menu.branch.delete", ["delete", "branch"];
    MergeBranch: Branch, "menu.branch.merge", ["merge"];
    PushBranch: Branch, "menu.branch.push", ["push"];
    // Also on a remote branch (story 58).
    RebaseOnBranch: Branch, "menu.branch.rebase", ["rebase", "onto", "base"];
    // The issue a local or remote branch names (PRD 04, story 20).
    // The page of a new pull request of a local or remote branch (PRD 04,
    // story 25).
    CreatePullRequest: Branch, "menu.branch.create_pull_request", ["pull request", "PR", "merge request", "MR", "browser"];
    ViewIssue: Branch, "menu.branch.view_issue", ["issue", "ticket", "open", "browser"];
    CopyBranchName: Branch, "menu.branch.copy", ["copy", "name"];
    // A remote branch.
    CheckoutRemoteBranch: RemoteBranch, "menu.branch.checkout_remote", ["checkout", "track"];
    DeleteRemoteBranch: RemoteBranch, "remote_branch.delete", ["delete", "remote"];
    FetchIntoBranch: RemoteBranch, "remote_branch.fetch_into", ["fetch"];
    PullIntoCurrent: RemoteBranch, "remote_branch.pull_into", ["pull", "merge"];
    // A tag.
    DeleteTag: Tag, "menu.tag.delete", ["delete", "tag"];
    PushTag: Tag, "menu.tag.push", ["push", "tag"];
    CopyTagName: Tag, "menu.tag.copy", ["copy", "tag"];
    // A stash.
    ApplyStash: Stash, "menu.stash.apply", ["stash", "apply"];
    BranchFromStash: Stash, "menu.stash.create_branch", ["stash", "branch"];
    PopStash: Stash, "menu.stash.pop", ["stash", "pop"];
    DropStash: Stash, "menu.stash.drop", ["stash", "drop"];
    CopyStashName: Stash, "menu.stash.copy_name", ["copy", "stash"];
    CopyStashHash: Stash, "menu.stash.copy_hash", ["copy", "stash", "hash"];
    // The uncommitted changes.
    StashChanges: Uncommitted, "uncommitted.stash", ["stash", "save"];
    ResetChanges: Uncommitted, "uncommitted.reset", ["reset", "discard"];
    CleanUntracked: Uncommitted, "uncommitted.clean", ["clean", "untracked"];
    // A file (PRD 02, stories 39-42), in the revision of where its menu
    // opened.
    ViewFileAtRevision: File, "file_menu.view", ["view", "file", "show", "cat-file"];
    DiffFileWithWorking: File, "file_menu.diff_working", ["diff", "working", "file"];
    OpenFile: File, "file_menu.open", ["open", "file"];
    ShowFileInFolder: File, "file_menu.show_in_folder", ["show", "folder", "explorer", "reveal"];
    ResetFile: File, "file_menu.reset", ["reset", "restore", "file"];
    CopyFileRelativePath: File, "file_menu.copy_relative", ["copy", "path", "relative"];
    CopyFileAbsolutePath: File, "file_menu.copy_absolute", ["copy", "path", "absolute"];
    // The code review of where the menu opened (PRD 03, story 8).
    MarkFileReviewed: File, "file_menu.mark_reviewed", ["review", "reviewed", "mark", "done"];
    MarkFileNotReviewed: File, "file_menu.mark_not_reviewed", ["review", "pending", "unmark"];
    // The code review of the detail, the comparison or the diff view
    // shown (PRD 03, stories 1, 3 and 10).
    StartReview: Review, "review.start", ["review", "start", "begin"];
    EndReview: Review, "review.end_command", ["review", "end", "finish", "stop"];
    ToggleReviewedAndNext: Review, "review.toggle_next", ["review", "reviewed", "mark", "next", "done"];
    NextPendingFile: Review, "review.next_pending", ["review", "pending", "next", "file"];
    PreviousPendingFile: Review, "review.previous_pending", ["review", "pending", "previous", "file"];
    // The code reviews of the repo (PRD 03, stories 11-13), from the
    // palette whatever is shown.
    ResumeReview: Review, "review.resume", ["review", "resume", "continue", "open"];
    EndReviewFrom: Review, "review.end_one", ["review", "end", "finish", "stop"];
    EndAllReviews: Review, "review.end_all", ["review", "end", "all", "finish", "clear"];
    // The operation in progress.
    ContinueOperation: Operation, "operation.continue", ["continue"];
    ContinueWithMessage: Operation, "operation.continue_message", ["continue", "message", "reword", "amend"];
    SkipOperation: Operation, "operation.skip", ["skip"];
    AbortOperation: Operation, "operation.abort", ["abort"];
}

impl Command {
    pub fn spec(self) -> &'static Spec {
        TABLE
            .iter()
            .find(|s| s.command == self)
            .expect("every command is in the table")
    }

    /// Its label in the current language.
    pub fn label(self) -> SharedString {
        tr!(self.spec().label)
    }

    pub fn group(self) -> Group {
        self.spec().group
    }

    /// Whether the window runs it, not the active tab: the global commands
    /// and the preferences that View changes for every tab.
    pub fn app_wide(self) -> bool {
        self.group() == Group::Global
            || matches!(
                self,
                Command::ToggleGraphStyle
                    | Command::ToggleShortcodes
                    | Command::ToggleMarkdown
                    | Command::ToggleDimMerges
                    | Command::ToggleDimNotHead
                    | Command::ToggleCombineLabels
                    | Command::DetailInline
                    | Command::DetailBottom
                    | Command::FilesAsTree
                    | Command::FilesAsList
                    | Command::GoToRef
                    | Command::ResumeReview
                    | Command::EndReviewFrom
            )
    }

    /// Writes that wait for the operation in progress (PRD 01, story 35).
    fn waits_for_operation(self) -> bool {
        use Command::*;
        matches!(
            self,
            Pull | CheckoutCommit
                | CherryPick
                | Revert
                | MergeCommit
                | ResetToCommit
                | CheckoutBranch
                | MergeBranch
                | CheckoutRemoteBranch
                | PullIntoCurrent
                | ApplyStash
                | BranchFromStash
                | PopStash
                | StashChanges
                | ResetChanges
                | RebaseOnCommit
                | RebaseOnBranch
                | DropCommit
                | ResetFile
        )
    }

    /// Commands that change what the tab shows or loads, not the repo:
    /// they never wait.
    fn views(self) -> bool {
        use Command::*;
        matches!(
            self,
            CheckForUpdates
                | InstallUpdate
                | Refresh
                | OpenRepoSettings
                | NextTab
                | PreviousTab
                | GoToRef
                | Find
                | GoToHead
                | ToggleRemotes
                | NextStash
                | PreviousStash
                | ToggleTags
                | ToggleStashes
                | ToggleRemoteHead
                | OrderByCommitDate
                | OrderByAuthorDate
                | OrderTopologically
                | ToggleFirstParent
                | SelectPreviousRow
                | SelectNextRow
                | GoToChild
                | GoToParent
                | GoToOtherChild
                | GoToSecondParent
                | CompareWithSelected
                | CompareWithUncommitted
                | ViewFileAtRevision
                | DiffFileWithWorking
                | MarkFileReviewed
                | MarkFileNotReviewed
                | StartReview
                | EndReview
                | ToggleReviewedAndNext
                | NextPendingFile
                | PreviousPendingFile
                | ResumeReview
                | EndReviewFrom
                | EndAllReviews
        )
    }

    /// Commands that only read: they never wait.
    fn reads(self) -> bool {
        use Command::*;
        matches!(
            self,
            CopyCommitHash
                | CopyCommitSubject
                | CopyBranchName
                | ViewIssue
                | CreatePullRequest
                | ExportRepoConfig
                | CopyTagName
                | CopyStashName
                | CopyStashHash
                | OpenFile
                | ShowFileInFolder
                | CopyFileRelativePath
                | CopyFileAbsolutePath
        )
    }
}

/// Whether a command can run now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Availability {
    Available,
    /// Nothing for it to act on: the palette leaves it out and a menu shows
    /// it disabled (or not at all).
    NotApplicable,
    /// It would apply, but has to wait: menus, palette and shortcuts say
    /// why.
    Blocked(Blocked),
}

/// Why a command waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    /// The operation in progress (PRD 01, story 35).
    Operation(OperationKind),
    /// Another action runs in the tab (story 39).
    Busy,
    /// Continue, while files are still in conflict.
    Conflicts(usize),
    /// Drop… of a commit it cannot remove cleanly (PRD 02, story 69).
    Drop(DropBlocked),
    /// A file that the revision of its menu does not have (story 41).
    NotInRevision,
    /// Open, of a file no longer in the working tree (story 41).
    NotInWorkingTree,
    /// The code reviews of the palette, with none under way in the repo
    /// (PRD 03, story 13).
    NoReviews,
    /// "Create Pull Request…" without its configuration (PRD 04, story 26).
    NoPullRequests,
    /// "Export Repository Configuration" without an integration of this
    /// repo or of its shared file (PRD 04, story 31).
    NothingToExport,
}

impl Blocked {
    /// What menus, palette and shortcuts say.
    pub fn reason(self) -> SharedString {
        match self {
            Blocked::Operation(OperationKind::Merge) => tr!("operation.blocked.merge"),
            Blocked::Operation(OperationKind::CherryPick) => tr!("operation.blocked.cherry_pick"),
            Blocked::Operation(OperationKind::Revert) => tr!("operation.blocked.revert"),
            Blocked::Operation(OperationKind::Rebase) => tr!("operation.blocked.rebase"),
            Blocked::Operation(OperationKind::Am) => tr!("operation.blocked.am"),
            Blocked::Operation(OperationKind::Squash) => tr!("operation.blocked.squash"),
            Blocked::Operation(OperationKind::CherryPickNoCommit) => {
                tr!("operation.blocked.cherry_pick")
            }
            Blocked::Busy => tr!("command.busy"),
            Blocked::Conflicts(n) => t_count!("operation.resolve_first", n).into(),
            Blocked::Drop(why) => drop_reason(why),
            Blocked::NotInRevision => tr!("file_menu.not_in_revision"),
            Blocked::NotInWorkingTree => tr!("file_menu.not_in_worktree"),
            Blocked::NoReviews => tr!("review.none"),
            Blocked::NoPullRequests => tr!("pull_requests.not_configured"),
            Blocked::NothingToExport => tr!("share.nothing_to_export"),
        }
    }
}

/// Why Drop… cannot remove a commit, as its tooltip and its dialog say.
pub fn drop_reason(why: DropBlocked) -> SharedString {
    match why {
        DropBlocked::Detached => tr!("rebase.drop_blocked.detached"),
        DropBlocked::NotInHistory => tr!("rebase.drop_blocked.not_in_history"),
        DropBlocked::Merge => tr!("rebase.drop_blocked.merge"),
        DropBlocked::MergesAfter => tr!("rebase.drop_blocked.merges_after"),
        DropBlocked::Uncommitted => tr!("rebase.drop_blocked.uncommitted"),
        DropBlocked::OnlyCommit => tr!("rebase.drop_blocked.only_commit"),
    }
}

/// What rebasing or dropping needs to know of the selected commit or
/// branch (PRD 02, stories 58 and 69), from the loaded graph. The dialogs
/// check again with git.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rewrite {
    /// HEAD is on a branch: there is a current branch to rewrite.
    pub on_branch: bool,
    /// The selection is HEAD or one of its ancestors: a rebase onto it
    /// would do nothing.
    pub in_head: bool,
    /// What the graph says against dropping the commit selected; `None`
    /// when nothing, or when it cannot tell.
    pub drop: Option<DropBlocked>,
}

/// What is selected in the active tab, as far as the commands care.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selected {
    Commit,
    Stash,
    Branch {
        /// HEAD is on it.
        current: bool,
    },
    Remote {
        /// `None` when no remote of the repo names it.
        remote: Option<RemoteFacts>,
    },
    Tag,
    /// `origin/HEAD`: only its name (PRD 02, story 19).
    RemoteHead,
    Uncommitted,
}

/// What a remote branch offers (PRD 01, stories 20-23).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RemoteFacts {
    /// A local branch has its name and is not the current one.
    pub fetch_into: bool,
    /// HEAD is detached: there is no current branch to pull into.
    pub detached: bool,
}

/// What the commands need to know of the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// There is a tab.
    pub tabs: bool,
    /// There is a tab besides the active one.
    pub other_tabs: bool,
    /// This copy of Ramal updates itself: not the one of the Store (PRD 05,
    /// story 15).
    pub updates: bool,
    /// The active tab has a repo open.
    pub repo: bool,
    pub busy: bool,
    pub operation: Option<OperationKind>,
    /// The operation can only be aborted: a sequence of `cherry-pick -n`
    /// started outside Ramal (PRD 02, story 53).
    pub abort_only: bool,
    /// The operation can go on with another message (story 51).
    pub reword: bool,
    /// Files in conflict.
    pub conflicts: usize,
    pub remotes: bool,
    /// The current branch follows an upstream.
    pub pull: bool,
    /// The current branch can go somewhere: its upstream or a remote.
    pub push: bool,
    /// Changed files that git tracks, conflicts included.
    pub tracked: usize,
    pub untracked: usize,
    pub selected: Option<Selected>,
    /// A row is selected with its detail shown, and nothing covers the
    /// graph (PRD 02, story 34).
    pub detail: bool,
    /// Rebase and Drop of the selection (stories 58 and 69).
    pub rewrite: Rewrite,
    /// A row other than the one of the menu is selected: the commit or
    /// stash of the menu compares with it (PRD 02, story 35).
    pub other_selected: bool,
    /// The uncommitted changes row shows: a commit or stash compares with
    /// it (story 37).
    pub uncommitted_row: bool,
    /// The file whose menu opened last (story 39).
    pub file: Option<FileFacts>,
    /// The code review of the detail, the comparison or the diff view
    /// shown (PRD 03).
    pub review: ReviewFacts,
    /// The code reviews under way in the repo of the active tab (PRD 03,
    /// stories 11-13).
    pub reviews: usize,
    /// The issues the name of the branch selected names (PRD 04, story 20).
    pub issue_matches: usize,
    /// "Create Pull Request…" (PRD 04, stories 25 and 26).
    pub pull_request: PullRequestFacts,
    /// The active tab has an integration of its own or from its shared
    /// file to export (PRD 04, story 31).
    pub exportable: bool,
}

/// What "Create Pull Request…" needs to know (PRD 04, stories 25 and 26).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PullRequestFacts {
    /// The repo has a configuration of pull requests.
    pub configured: bool,
    /// The remote branch selected is of its source or destination remote;
    /// without a configuration, of any remote.
    pub remote_applies: bool,
}

/// What the commands need to know of the code review shown (PRD 03).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReviewFacts {
    /// One is under way.
    pub active: bool,
    /// What is shown can be reviewed: a commit, a stash or a comparison
    /// between two of them that changes files (story 1).
    pub reviewable: bool,
    /// The diff view shows the review under way: its keys move through it
    /// (story 10).
    pub in_diff: bool,
    /// Whether the file whose menu opened last is reviewed; `None` when it
    /// is not part of the review.
    pub file_reviewed: Option<bool>,
}

/// What the menu of a file needs to know of it (PRD 02, stories 39-41).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FileFacts {
    /// Its menu opened on a commit, a stash or the new side of a
    /// comparison; not on the uncommitted changes.
    pub revision: bool,
    /// That revision has the file: it was not deleted there.
    pub in_revision: bool,
    /// The working tree has it.
    pub in_worktree: bool,
}

/// Whether `command` can run, given `facts`. What it acts on comes first,
/// then the operation in progress, then the action that runs.
pub fn availability(command: Command, facts: &Facts) -> Availability {
    use Availability::{Available, NotApplicable};
    use Command::*;
    let sel = facts.selected;
    let applies = match command {
        OpenFolder | OpenPreferences | Quit | About | OpenWebsite | OpenCommandPalette
        | ToggleGraphStyle | ToggleShortcodes | ToggleMarkdown | ToggleDimMerges
        | ToggleDimNotHead | ToggleCombineLabels | DetailInline | DetailBottom | FilesAsTree
        | FilesAsList => {
            return Available;
        }
        CheckForUpdates | InstallUpdate => facts.updates,
        CloseTab => facts.tabs,
        NextTab | PreviousTab => facts.other_tabs,
        GoToRef => facts.repo,
        Find | GoToHead => facts.repo,
        Refresh | ToggleRemotes | NextStash | PreviousStash => facts.repo,
        OpenRepoSettings => facts.repo,
        ExportRepoConfig => facts.repo,
        ToggleTags | ToggleStashes | ToggleRemoteHead | OrderByCommitDate | OrderByAuthorDate
        | OrderTopologically | ToggleFirstParent => facts.repo,
        Fetch => facts.repo && facts.remotes,
        Pull => facts.repo && facts.pull,
        Push => facts.repo && facts.push,
        AddTag | CreateBranch | CheckoutCommit | CherryPick | Revert | MergeCommit
        | ResetToCommit | CopyCommitHash | CopyCommitSubject => sel == Some(Selected::Commit),
        // Not onto the current branch nor onto what HEAD already has
        // (story 58).
        RebaseOnCommit => {
            sel == Some(Selected::Commit) && facts.rewrite.on_branch && !facts.rewrite.in_head
        }
        RebaseOnBranch => {
            matches!(
                sel,
                Some(Selected::Branch { current: false } | Selected::Remote { .. })
            ) && facts.rewrite.on_branch
                && !facts.rewrite.in_head
        }
        DropCommit => sel == Some(Selected::Commit),
        CheckoutBranch | MergeBranch => sel == Some(Selected::Branch { current: false }),
        RenameBranch | DeleteBranch => matches!(sel, Some(Selected::Branch { .. })),
        PushBranch => matches!(sel, Some(Selected::Branch { .. })) && facts.remotes,
        CopyBranchName => matches!(
            sel,
            Some(Selected::Branch { .. } | Selected::Remote { .. } | Selected::RemoteHead)
        ),
        // Only when its name matches the regex that applies (story 20).
        ViewIssue => {
            matches!(sel, Some(Selected::Branch { .. } | Selected::Remote { .. }))
                && facts.issue_matches > 0
        }
        // A local branch, or a remote one of the source or destination remote
        // (story 25).
        CreatePullRequest => match sel {
            Some(Selected::Branch { .. }) => true,
            Some(Selected::Remote { remote: Some(_) }) => facts.pull_request.remote_applies,
            _ => false,
        },
        CheckoutRemoteBranch => matches!(sel, Some(Selected::Remote { .. })),
        DeleteRemoteBranch => matches!(sel, Some(Selected::Remote { remote: Some(_) })),
        FetchIntoBranch => {
            matches!(sel, Some(Selected::Remote { remote: Some(r) }) if r.fetch_into)
        }
        PullIntoCurrent => {
            matches!(sel, Some(Selected::Remote { remote: Some(r) }) if !r.detached)
        }
        DeleteTag | CopyTagName => sel == Some(Selected::Tag),
        PushTag => sel == Some(Selected::Tag) && facts.remotes,
        ApplyStash | BranchFromStash | PopStash | DropStash | CopyStashName | CopyStashHash => {
            sel == Some(Selected::Stash)
        }
        StashChanges => sel == Some(Selected::Uncommitted) && facts.tracked + facts.untracked > 0,
        ResetChanges => sel == Some(Selected::Uncommitted) && facts.tracked > 0,
        CleanUntracked => sel == Some(Selected::Uncommitted) && facts.untracked > 0,
        SelectPreviousRow | SelectNextRow | GoToChild | GoToParent | GoToOtherChild
        | GoToSecondParent => facts.repo && facts.detail,
        // On a commit or a stash (stories 35, 37 and 38).
        CompareWithSelected => {
            matches!(sel, Some(Selected::Commit | Selected::Stash)) && facts.other_selected
        }
        CompareWithUncommitted => {
            matches!(sel, Some(Selected::Commit | Selected::Stash)) && facts.uncommitted_row
        }
        // In the uncommitted changes only Open, Show in Folder and the
        // paths (story 39).
        ViewFileAtRevision | DiffFileWithWorking | ResetFile => {
            facts.file.is_some_and(|f| f.revision)
        }
        OpenFile | ShowFileInFolder | CopyFileRelativePath | CopyFileAbsolutePath => {
            facts.file.is_some()
        }
        // Only while a review is under way, as the file is (story 8).
        MarkFileReviewed => facts.file.is_some() && facts.review.file_reviewed == Some(false),
        MarkFileNotReviewed => facts.file.is_some() && facts.review.file_reviewed == Some(true),
        // Over what is shown (stories 1, 3 and 10).
        StartReview => facts.repo && facts.review.reviewable && !facts.review.active,
        EndReview => facts.repo && facts.review.active,
        ToggleReviewedAndNext | NextPendingFile | PreviousPendingFile => {
            facts.repo && facts.review.in_diff
        }
        // From the palette with a repo; dimmed without reviews (story 13).
        ResumeReview | EndReviewFrom | EndAllReviews => facts.repo,
        ContinueOperation => facts.operation.is_some() && !facts.abort_only,
        ContinueWithMessage => facts.operation.is_some() && facts.reword,
        AbortOperation => facts.operation.is_some(),
        SkipOperation => facts.operation.is_some_and(OperationKind::can_skip) && !facts.abort_only,
    };
    if !applies {
        return NotApplicable;
    }
    if matches!(command, ResumeReview | EndReviewFrom | EndAllReviews) && facts.reviews == 0 {
        return Availability::Blocked(Blocked::NoReviews);
    }
    if command == CreatePullRequest && !facts.pull_request.configured {
        return Availability::Blocked(Blocked::NoPullRequests);
    }
    if command == ExportRepoConfig && !facts.exportable {
        return Availability::Blocked(Blocked::NothingToExport);
    }
    // What the file lacks comes before anything else (story 41).
    if let Some(f) = facts.file {
        let missing = match command {
            ViewFileAtRevision | ResetFile if !f.in_revision => Some(Blocked::NotInRevision),
            OpenFile if !f.in_worktree => Some(Blocked::NotInWorkingTree),
            _ => None,
        };
        if let Some(b) = missing {
            return Availability::Blocked(b);
        }
    }
    if command.reads() || command.views() {
        return Available;
    }
    if command.waits_for_operation()
        && let Some(kind) = facts.operation
    {
        return Availability::Blocked(Blocked::Operation(kind));
    }
    if matches!(command, ContinueOperation | ContinueWithMessage) && facts.conflicts > 0 {
        return Availability::Blocked(Blocked::Conflicts(facts.conflicts));
    }
    if command == DropCommit
        && let Some(why) = drop_blocked(facts)
    {
        return Availability::Blocked(Blocked::Drop(why));
    }
    if facts.busy {
        return Availability::Blocked(Blocked::Busy);
    }
    Available
}

/// Why Drop… cannot remove the commit selected, in the order of story 69:
/// what the graph says, with the uncommitted changes before "the only
/// commit".
fn drop_blocked(facts: &Facts) -> Option<DropBlocked> {
    let r = facts.rewrite;
    if !r.on_branch {
        return Some(DropBlocked::Detached);
    }
    match r.drop {
        Some(why @ (DropBlocked::NotInHistory | DropBlocked::Merge | DropBlocked::MergesAfter)) => {
            Some(why)
        }
        _ if facts.tracked > 0 => Some(DropBlocked::Uncommitted),
        other => other,
    }
}

/// Whether `command` runs now. A command that waits says why, as its menu
/// entry does (story 15): its action may come from a shortcut, and nothing
/// else on screen would explain why nothing happens.
pub(crate) fn may_run(command: Command, facts: &Facts, window: &mut Window, cx: &mut App) -> bool {
    match availability(command, facts) {
        Availability::Available => true,
        Availability::NotApplicable => false,
        Availability::Blocked(b) => {
            let reason = b.reason();
            let note = Notification::new()
                .with_type(NotificationType::Warning)
                .id::<BlockedNote>()
                .content(move |_, _, _| {
                    div()
                        .id("command-blocked")
                        .test_support()
                        .text_sm()
                        .child(reason.clone())
                        .into_any_element()
                });
            window.push_notification(note, cx);
            false
        }
    }
}

/// The note of a command that waits: one at a time.
struct BlockedNote;

/// An entry of the menu of a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// Disabled when it does not apply.
    Command(Command),
    /// Left out when it does not apply.
    IfApplicable(Command),
    Separator,
}

/// The menus of a row (PRD stories 41-44; PRD 01, stories 20-23, 40, 43).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowMenu {
    Commit,
    Branch,
    /// A remote branch; `known` when a remote of the repo names it.
    Remote {
        known: bool,
    },
    Tag,
    /// `origin/HEAD` (PRD 02, story 19).
    RemoteHead,
    Stash,
    Uncommitted,
    /// A file (PRD 02, story 39).
    File,
}

impl RowMenu {
    pub const ALL: [RowMenu; 9] = [
        RowMenu::Commit,
        RowMenu::Branch,
        RowMenu::Remote { known: true },
        RowMenu::Remote { known: false },
        RowMenu::Tag,
        RowMenu::RemoteHead,
        RowMenu::Stash,
        RowMenu::Uncommitted,
        RowMenu::File,
    ];

    pub fn entries(self) -> &'static [Entry] {
        use Command::*;
        use Entry::{Command as C, IfApplicable, Separator};
        match self {
            RowMenu::Commit => &[
                C(AddTag),
                C(CreateBranch),
                Separator,
                C(CheckoutCommit),
                C(CherryPick),
                C(Revert),
                Separator,
                C(MergeCommit),
                C(ResetToCommit),
                C(RebaseOnCommit),
                C(DropCommit),
                Separator,
                C(CompareWithSelected),
                C(CompareWithUncommitted),
                Separator,
                C(CopyCommitHash),
                C(CopyCommitSubject),
            ],
            RowMenu::Branch => &[
                C(CheckoutBranch),
                C(RenameBranch),
                C(DeleteBranch),
                C(MergeBranch),
                C(RebaseOnBranch),
                C(PushBranch),
                Separator,
                C(CreatePullRequest),
                IfApplicable(ViewIssue),
                C(CopyBranchName),
            ],
            RowMenu::Remote { known: true } => &[
                C(CheckoutRemoteBranch),
                C(DeleteRemoteBranch),
                IfApplicable(FetchIntoBranch),
                C(PullIntoCurrent),
                C(RebaseOnBranch),
                Separator,
                IfApplicable(CreatePullRequest),
                IfApplicable(ViewIssue),
                C(CopyBranchName),
            ],
            RowMenu::Remote { known: false } => &[
                C(CheckoutRemoteBranch),
                C(RebaseOnBranch),
                Separator,
                IfApplicable(ViewIssue),
                C(CopyBranchName),
            ],
            RowMenu::Tag => &[C(DeleteTag), C(PushTag), Separator, C(CopyTagName)],
            RowMenu::RemoteHead => &[C(CopyBranchName)],
            RowMenu::Stash => &[
                C(ApplyStash),
                C(BranchFromStash),
                C(PopStash),
                C(DropStash),
                Separator,
                C(CompareWithSelected),
                C(CompareWithUncommitted),
                Separator,
                C(CopyStashName),
                C(CopyStashHash),
            ],
            RowMenu::File => &[
                // Only during a review (PRD 03, story 8).
                IfApplicable(MarkFileReviewed),
                IfApplicable(MarkFileNotReviewed),
                Separator,
                // Left out in the uncommitted changes, where there is no
                // revision (story 39).
                IfApplicable(ViewFileAtRevision),
                IfApplicable(DiffFileWithWorking),
                Separator,
                C(OpenFile),
                C(ShowFileInFolder),
                Separator,
                IfApplicable(ResetFile),
                Separator,
                C(CopyFileRelativePath),
                C(CopyFileAbsolutePath),
            ],
            RowMenu::Uncommitted => &[
                C(StashChanges),
                C(ResetChanges),
                Separator,
                C(CleanUntracked),
            ],
        }
    }
}

/// Fills the menu of a row from the table: each entry dispatches its
/// action from `target`, the focus of the view that owns the selection.
pub(crate) fn row_menu(
    menu: PopupMenu,
    kind: RowMenu,
    facts: &Facts,
    target: FocusHandle,
) -> PopupMenu {
    row_menu_with(menu, kind, facts, target, |menu, _| (menu, false))
}

/// [`row_menu`], where `submenu` may turn an entry that can run into a
/// submenu, as "View Issue" with several issues (PRD 04, story 20): it
/// gives back the menu, and `true` if it added the entry itself.
pub(crate) fn row_menu_with(
    menu: PopupMenu,
    kind: RowMenu,
    facts: &Facts,
    target: FocusHandle,
    mut submenu: impl FnMut(PopupMenu, Command) -> (PopupMenu, bool),
) -> PopupMenu {
    let mut entry = |menu: PopupMenu, c: Command, a: Availability| match a {
        Availability::Available => match submenu(menu, c) {
            (menu, true) => menu,
            (menu, false) => menu.item(menu_item(c, a)),
        },
        a => menu.item(menu_item(c, a)),
    };
    kind.entries()
        .iter()
        .fold(menu.action_context(target), |menu, e| match *e {
            Entry::Separator => menu.separator(),
            Entry::Command(c) => entry(menu, c, availability(c, facts)),
            Entry::IfApplicable(c) => match availability(c, facts) {
                Availability::NotApplicable => menu,
                a => entry(menu, c, a),
            },
        })
}

/// The entry of `command` in a menu: disabled when it does not apply, and
/// with the reason in its tooltip when it waits.
fn menu_item(command: Command, availability: Availability) -> PopupMenuItem {
    let label = command.label();
    match availability {
        Availability::Available => PopupMenuItem::new(label).action(command.action()),
        Availability::NotApplicable => PopupMenuItem::new(label).disabled(true),
        Availability::Blocked(b) => blocked_item(label, b.reason()),
    }
}

/// A menu entry that waits: disabled, with the reason in its tooltip.
fn blocked_item(label: SharedString, reason: SharedString) -> PopupMenuItem {
    let id = SharedString::from(format!("blocked:{label}"));
    let text = label.clone();
    PopupMenuItem::element(move |_, _| {
        let reason = reason.clone();
        div()
            .id(id.clone())
            .test_support()
            .child(text.clone())
            .tooltip(move |window, cx| Tooltip::new(reason.clone()).build(window, cx))
    })
    .accessibility_label(label)
    .disabled(true)
}

/// What an entry of [`row_submenu`] does: select what it acts on, then
/// dispatch the action of the command.
pub(crate) type RunEntry = std::rc::Rc<dyn Fn(Command, &mut Window, &mut App)>;

/// Fills a submenu of a row from the table, for something other than what
/// the menu opened on, as the remote half of a combined label (PRD 02, story
/// 30): each entry that can run calls `run`.
pub(crate) fn row_submenu(
    menu: PopupMenu,
    kind: RowMenu,
    facts: &Facts,
    run: RunEntry,
    mut submenu: impl FnMut(PopupMenu, Command) -> (PopupMenu, bool),
) -> PopupMenu {
    let mut item = |menu: PopupMenu, c: Command, a: Availability| match a {
        Availability::Available => match submenu(menu, c) {
            (menu, true) => menu,
            (menu, false) => {
                let run = run.clone();
                menu.item(
                    PopupMenuItem::new(c.label()).on_click(move |_, window, cx| run(c, window, cx)),
                )
            }
        },
        a => menu.item(menu_item(c, a)),
    };
    kind.entries()
        .iter()
        .fold(menu, |menu, entry| match *entry {
            Entry::Separator => menu.separator(),
            Entry::Command(c) => item(menu, c, availability(c, facts)),
            Entry::IfApplicable(c) => match availability(c, facts) {
                Availability::NotApplicable => menu,
                a => item(menu, c, a),
            },
        })
}
