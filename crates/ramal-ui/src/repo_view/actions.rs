//! The dialogs of the commands (PRD stories 26, 37-40, 42-44), the ref
//! labels whose menus select them, and the indicator and errors of the
//! action that runs.

use gpui_kit::base::Disableable as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::radio::Radio;
use ramal_core::state::DialogChoices;
use ramal_core::{ActionEvent, ActionQueue};
use ramal_git::{Action, ActionError, Operation, OperationKind, ResetMode};

use super::commands::Selection;
use super::network::Running;
use super::*;
use crate::commands::Command;
use crate::i18n::tr;
use crate::labels::RefLabel;

/// The remote ticked first when a tag is pushed (story 44).
const PUSH_REMOTE: &str = "origin";

/// What a dialog asks for.
#[derive(Clone, Debug)]
pub(super) enum Ask {
    Rename {
        from: String,
    },
    Delete {
        name: String,
    },
    Merge {
        rev: String,
    },
    CheckoutRemote {
        remote_branch: String,
    },
    DeleteTag {
        name: String,
    },
    PushTag {
        name: String,
    },
    /// Push Branch… (PRD 01, story 18), from the menu of a local branch or
    /// from Push when the current one has no upstream (story 17).
    PushBranch {
        branch: String,
    },
    AddTag {
        commit: String,
    },
    CreateBranch {
        commit: String,
    },
    CheckoutCommit {
        commit: String,
    },
    /// `sides` names the parents of a merge, to pick one; empty otherwise.
    CherryPick {
        commit: String,
        sides: Vec<String>,
    },
    Revert {
        commit: String,
        sides: Vec<String>,
    },
    MergeCommit {
        commit: String,
    },
    Reset {
        commit: String,
    },
    /// Apply, or Pop if `pop`, with Reinstate Index (PRD 01, story 40).
    StashApply {
        stash: String,
        pop: bool,
    },
    StashDrop {
        stash: String,
    },
    StashBranch {
        stash: String,
    },
    /// Abort of the operation in progress (story 32).
    AbortOperation {
        kind: OperationKind,
    },
    /// "Continue with another message…" (PRD 02, story 51), with the
    /// message git proposes to edit.
    ContinueMessage {
        operation: Operation,
        message: String,
    },
    /// A file that still has conflict markers (story 34).
    MarkResolved {
        path: String,
    },
    /// Stash of the uncommitted changes, with a message and Include
    /// Untracked (PRD 01, story 43).
    StashChanges,
    /// Reset of the uncommitted changes, Mixed or Hard (story 44).
    ResetChanges,
    /// The confirmation of a Reset Hard of the uncommitted changes.
    DiscardChanges,
    /// Reset of one file to `source`, from its menu (PRD 02, story 41).
    ResetFile {
        source: String,
        path: String,
    },
    /// Clean of the untracked files, with how many go once counted
    /// (story 45).
    Clean {
        files: Option<usize>,
    },
    /// Remote branches (PRD 01, stories 20, 22 and 23): `branch` of
    /// `remote`.
    DeleteRemoteBranch {
        remote: String,
        branch: String,
    },
    FetchInto {
        remote: String,
        branch: String,
    },
    PullInto {
        remote: String,
        branch: String,
    },
    /// Rebase of the current branch onto `onto`, a branch or a hash, shown
    /// as `name` (PRD 02, stories 58-60).
    Rebase {
        onto: String,
        name: String,
    },
    /// Drop… of `commit` (story 69).
    Drop {
        commit: String,
        subject: String,
    },
}

/// The kinds of `git reset`, in the order the dialog lists them, and the keys
/// of their texts.
const RESET_MODES: [(ResetMode, &str); 3] = [
    (ResetMode::Soft, "dialog.reset.soft"),
    (ResetMode::Mixed, "dialog.reset.mixed"),
    (ResetMode::Hard, "dialog.reset.hard"),
];

/// The short hash the dialogs show.
pub(super) fn short(commit: &str) -> &str {
    &commit[..commit.len().min(8)]
}

pub(super) struct Dialog {
    pub(super) ask: Ask,
    input: Option<Entity<InputState>>,
    /// The tick box of the dialog, if it has one.
    pub(super) check: Option<bool>,
    /// Whether the name typed is valid; `None` while git checks it.
    valid: Option<bool>,
    /// The remotes a tag may go to, and whether each is ticked.
    remotes: Vec<(String, bool)>,
    /// The option picked among the dialog's radio buttons, if it has any.
    choice: Option<usize>,
    /// The message of a new tag.
    message: Option<Entity<InputState>>,
    /// The message to go on with an operation, or of a Squash, in several
    /// lines.
    textarea: Option<Entity<TextareaState>>,
    /// Delete Branch's "Also delete it on the remote" (PRD 01, story 21).
    pub(super) delete_too: Option<super::remote::DeleteToo>,
    /// What git said of a rebase or a Drop; `None` while it checks.
    pub(super) rewrite: Option<super::rebase::Rewriting>,
    /// Launch Interactive Rebase, ticked or not (PRD 02, story 60).
    pub(super) interactive: bool,
    /// Squash, No Commit and Record Origin, as ticked (PRD 02, stories
    /// 54-57). The message of a Squash goes in `textarea`.
    pub(super) options: Vec<(DialogOption, bool)>,
    focus: FocusHandle,
    _sub: Option<Subscription>,
}

/// The tick boxes of Merge, Pull into current branch and Cherry-pick
/// besides the one of `check` (PRD 02, stories 54-56).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DialogOption {
    Squash,
    NoCommit,
    RecordOrigin,
}

impl DialogOption {
    fn id(self) -> &'static str {
        match self {
            Self::Squash => "dialog-squash",
            Self::NoCommit => "dialog-no-commit",
            Self::RecordOrigin => "dialog-record-origin",
        }
    }

    fn label(self, ask: &Ask) -> SharedString {
        match (self, ask) {
            (Self::Squash, _) => tr!("dialog.squash"),
            (Self::NoCommit, Ask::CherryPick { .. }) => tr!("dialog.cherry_pick.no_commit"),
            (Self::NoCommit, _) => tr!("dialog.merge.no_commit"),
            (Self::RecordOrigin, _) => tr!("dialog.cherry_pick.record_origin"),
        }
    }
}

impl Dialog {
    /// Whether `option` is offered and ticked.
    fn ticked(&self, option: DialogOption) -> bool {
        self.options.iter().any(|(o, on)| *o == option && *on)
    }

    /// No fast-forward as Squash or No Commit force it in Merge and Pull
    /// into current branch: off with Squash, on with No Commit (stories 54
    /// and 55). `None` when the user decides.
    fn forced_no_ff(&self) -> Option<bool> {
        if self.ticked(DialogOption::Squash) {
            Some(false)
        } else if self.ticked(DialogOption::NoCommit)
            && matches!(self.ask, Ask::Merge { .. } | Ask::MergeCommit { .. })
        {
            Some(true)
        } else {
            None
        }
    }

    /// Whether the message of several lines shows: always to continue an
    /// operation, and with Squash ticked.
    fn shows_textarea(&self) -> bool {
        self.textarea.is_some()
            && (matches!(self.ask, Ask::ContinueMessage { .. })
                || self.ticked(DialogOption::Squash))
    }

    /// The message typed in the textarea, without trailing blanks.
    fn typed_message(&self, cx: &App) -> String {
        self.textarea
            .as_ref()
            .map(|t| t.read(cx).value().trim_end().to_string())
            .unwrap_or_default()
    }
}

/// What a Squash brings and how the dialog names it (PRD 02, story 54):
/// the rev merged and its name. `None` for the dialogs without Squash.
fn squash_source(ask: &Ask) -> Option<(String, String)> {
    match ask {
        Ask::Merge { rev } => Some((rev.clone(), rev.clone())),
        Ask::MergeCommit { commit } => Some((commit.clone(), short(commit).to_string())),
        Ask::PullInto { remote, branch } => {
            let name = format!("{remote}/{branch}");
            Some((name.clone(), name))
        }
        _ => None,
    }
}

/// The most commits a Squash message lists (story 54).
const SQUASH_LIST: usize = 50;

/// The message a Squash proposes: "Squash of topic into main" and a
/// `* subject` line per commit it brings, oldest first, at most
/// [`SQUASH_LIST`] and "… and N more" (PRD 02, story 54).
pub(crate) fn squash_message(source: &str, target: &str, subjects: &[String]) -> String {
    let mut m = tr!("dialog.squash_title", source = source, target = target).to_string();
    if subjects.is_empty() {
        return m;
    }
    m.push('\n');
    for s in subjects.iter().take(SQUASH_LIST) {
        m.push_str("\n* ");
        m.push_str(s);
    }
    if subjects.len() > SQUASH_LIST {
        m.push('\n');
        m.push_str(&t_count!(
            "dialog.squash_more",
            subjects.len() - SQUASH_LIST
        ));
    }
    m
}

impl RepoView {
    pub(super) fn init_actions(&mut self, repo: &Repo) {
        let mut q = ActionQueue::new(repo.clone());
        if let Some(w) = &self.watcher {
            q.mute(w.muter());
        }
        self.actions = Some(q);
    }

    /// The choices of the dialogs made in another tab.
    pub fn set_dialog_choices(&mut self, choices: DialogChoices) {
        self.dialog_choices = choices;
    }

    pub fn is_busy(&self) -> bool {
        self.running.is_some()
    }

    /// The message of several lines of the open dialog, as typed: the one
    /// to continue an operation, or the one of a Squash.
    pub fn dialog_message(&self, cx: &App) -> Option<String> {
        let t = self.dialog.as_ref()?.textarea.as_ref()?;
        Some(t.read(cx).value().to_string())
    }

    /// What git said when the last action failed (story 40).
    pub fn action_error(&self) -> Option<&ActionError> {
        self.action_error.as_ref()
    }

    /// The branch HEAD is on, as last loaded.
    pub fn current_branch(&self) -> Option<String> {
        self.history.as_ref()?.current_branch().map(str::to_string)
    }

    /// Runs `action` on the queue; refused while another one runs (story
    /// 39). When it ends the view refreshes once.
    pub(super) fn run(&mut self, action: Action, cx: &mut Context<Self>) {
        self.run_all(vec![action], cx);
    }

    /// Runs `actions` in order as one write, stopping at the first failure.
    /// Network actions report their progress and can be cancelled (PRD 01,
    /// stories 1-9); the view refreshes at the end, also after Cancel.
    pub(super) fn run_all(&mut self, actions: Vec<Action>, cx: &mut Context<Self>) {
        self.run_noting(actions, None, cx);
    }

    /// Like [`Self::run_all`]; if it fails, `note` is shown over what git
    /// said.
    fn run_noting(
        &mut self,
        actions: Vec<Action>,
        note: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        let Some(q) = &self.actions else { return };
        enum Msg {
            Event(ActionEvent),
            Done(Result<String, ActionError>),
        }
        let (tx, rx) = async_channel::unbounded();
        let events = tx.clone();
        let Ok(cancel) = q.start_tracked(
            actions.clone(),
            move |e| {
                let _ = events.send_blocking(Msg::Event(e));
            },
            move |r| {
                let _ = tx.send_blocking(Msg::Done(r));
            },
        ) else {
            return;
        };
        self.running = Some(Running::new(actions, cancel));
        self.action_error = None;
        self.action_note = None;
        self.failed = None;
        self.credentials.notice = false;
        cx.emit(RepoViewEvent::Running(true));
        self._tasks.push(cx.spawn(async move |this, cx| {
            while let Ok(msg) = rx.recv().await {
                let done = matches!(msg, Msg::Done(_));
                let alive = this.update(cx, |v, cx| match msg {
                    Msg::Event(e) => {
                        let started = matches!(e, ActionEvent::Started(_));
                        if let Some(r) = &mut v.running
                            && r.apply(e)
                        {
                            if started {
                                v.schedule_credentials_hint(cx);
                            }
                            cx.notify();
                        }
                    }
                    Msg::Done(result) => v.action_done(result, note.clone(), cx),
                });
                if done || alive.is_err() {
                    break;
                }
            }
        }));
        cx.notify();
    }

    fn action_done(
        &mut self,
        result: Result<String, ActionError>,
        note: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        let running = self.running.take();
        let remote_change = self.remote_edit.change.take();
        let by_question = self.credentials_done(cx);
        match result {
            // Cancelled from a question of git: nothing was sent (story 27).
            Err(e) if e.cancelled && by_question => self.credentials.notice = true,
            Err(e) if e.cancelled => {
                // A cancelled fetch needs nothing; a push may have arrived.
                if running.as_ref().is_some_and(Running::is_push) {
                    self.push_cancelled = true;
                }
            }
            Err(e) => {
                let actions = running.as_ref().map(|r| r.actions.clone());
                self.note_failure(actions.unwrap_or_default(), &e);
                self.action_error = Some(e);
                // The note speaks of the last action of the sequence: the
                // pull of a checkout and pull, not its checkout.
                let last = running
                    .as_ref()
                    .is_none_or(|r| r.current + 1 >= r.actions.len());
                self.action_note = note.filter(|_| last);
            }
            Ok(out) => {
                if let Some(r) = &running {
                    self.fetched(&r.actions, cx);
                }
                self.remote_changed(remote_change, &out, cx);
            }
        }
        cx.emit(RepoViewEvent::Running(false));
        self.refresh(cx);
        cx.notify();
    }

    pub(super) fn open_dialog(&mut self, ask: Ask, window: &mut Window, cx: &mut Context<Self>) {
        // Writes wait for the action that runs (story 39).
        if self.is_busy() {
            return;
        }
        // A local branch already has the name: Checkout and pull is offered
        // first, and a new branch needs another name (PRD 01, story 24).
        let existing = match &ask {
            Ask::CheckoutRemote { remote_branch } => self.existing_local(remote_branch),
            _ => None,
        };
        let (value, check) = match &ask {
            Ask::Rename { from } => (Some(from.clone()), None),
            Ask::CheckoutRemote { .. } if existing.is_some() => (Some(String::new()), None),
            Ask::CheckoutRemote { remote_branch } => (
                Some(
                    remote_branch
                        .split_once('/')
                        .map_or(remote_branch.as_str(), |(_, b)| b)
                        .to_string(),
                ),
                None,
            ),
            // Destructive: always starts unticked (PRD 01, story 47).
            Ask::Delete { .. } => (None, Some(false)),
            // Set Upstream, ticked when the branch has none.
            Ask::PushBranch { branch } => (
                None,
                Some(
                    !self
                        .sync
                        .as_ref()
                        .is_some_and(|s| s.upstreams.contains_key(branch)),
                ),
            ),
            Ask::Merge { .. } | Ask::MergeCommit { .. } => {
                (None, Some(self.dialog_choices.merge_no_ff))
            }
            Ask::StashApply { .. } => (None, Some(self.dialog_choices.reinstate_index)),
            Ask::StashChanges => (None, Some(self.dialog_choices.stash_untracked)),
            // Force Fetch is destructive (story 47); No fast-forward is
            // remembered.
            Ask::FetchInto { .. } => (None, Some(false)),
            Ask::PullInto { .. } => (None, Some(self.dialog_choices.pull_no_ff)),
            Ask::DeleteRemoteBranch { .. } => (None, None),
            // Ignore Date, as left last time in this repo (story 60).
            Ask::Rebase { .. } => (None, Some(self.ignore_date)),
            Ask::Drop { .. } => (None, None),
            Ask::StashBranch { .. } => (Some(String::new()), None),
            Ask::AddTag { .. } | Ask::CreateBranch { .. } => (Some(String::new()), None),
            Ask::DeleteTag { .. }
            | Ask::PushTag { .. }
            | Ask::CheckoutCommit { .. }
            | Ask::CherryPick { .. }
            | Ask::Revert { .. }
            | Ask::Reset { .. }
            | Ask::StashDrop { .. }
            | Ask::AbortOperation { .. }
            | Ask::ContinueMessage { .. }
            | Ask::MarkResolved { .. }
            | Ask::ResetChanges
            | Ask::DiscardChanges
            | Ask::ResetFile { .. }
            | Ask::Clean { .. } => (None, None),
        };
        // Annotated, the first parent and Mixed, as neo.
        let choice = match &ask {
            Ask::AddTag { .. } => Some(0),
            // Normal, always (story 47).
            Ask::PushBranch { .. } => Some(0),
            Ask::CherryPick { sides, .. } | Ask::Revert { sides, .. } if sides.len() > 1 => Some(0),
            Ask::Reset { .. } => RESET_MODES
                .iter()
                .position(|(m, _)| *m == ResetMode::default()),
            // Mixed every time, never what was picked last (PRD 01, story 44).
            Ask::ResetChanges => Some(0),
            // Checkout and pull (story 24).
            Ask::CheckoutRemote { .. } if existing.is_some() => Some(0),
            _ => None,
        };
        let delete_too = match &ask {
            Ask::Delete { name } => self.delete_too(name),
            _ => None,
        };
        let tag = matches!(ask, Ask::AddTag { .. });
        let stash = matches!(ask, Ask::StashChanges);
        let message = (tag || stash).then(|| cx.new(|cx| InputState::new(window, cx)));
        let squash = squash_source(&ask);
        let textarea = match (&ask, &squash) {
            (Ask::ContinueMessage { message, .. }, _) => Some(cx.new(|cx| {
                TextareaState::new(window, cx)
                    .rows(10)
                    .default_value(message.trim_end().to_string())
            })),
            // The title at once, and the commits when git lists them.
            (_, Some((_, source))) => {
                let title = squash_message(source, &self.squash_target(), &[]);
                Some(cx.new(|cx| TextareaState::new(window, cx).rows(8).default_value(title)))
            }
            _ => None,
        };
        // Squash, No Commit and Record Origin, as left last time (PRD 02,
        // story 57).
        let c = &self.dialog_choices;
        let options = match &ask {
            Ask::Merge { .. } | Ask::MergeCommit { .. } => vec![
                (DialogOption::Squash, c.merge_squash),
                (DialogOption::NoCommit, c.merge_no_commit),
            ],
            Ask::PullInto { .. } => vec![(DialogOption::Squash, c.pull_squash)],
            Ask::CherryPick { .. } => vec![
                (DialogOption::NoCommit, c.cherry_pick_no_commit),
                (DialogOption::RecordOrigin, c.cherry_pick_record_origin),
            ],
            _ => Vec::new(),
        };
        let remotes = match &ask {
            Ask::PushTag { .. } | Ask::PushBranch { .. } => {
                // A branch goes first to the remote of its upstream.
                let upstream = match &ask {
                    Ask::PushBranch { branch } => self
                        .sync
                        .as_ref()
                        .and_then(|s| s.upstreams.get(branch))
                        .map(|up| up.remote.as_str())
                        .filter(|r| self.remotes.iter().any(|x| x == r)),
                    _ => None,
                };
                let first = if let Some(r) = upstream {
                    r
                } else if self.remotes.iter().any(|r| r == PUSH_REMOTE) {
                    PUSH_REMOTE
                } else {
                    self.remotes.first().map_or("", String::as_str)
                };
                self.remotes
                    .iter()
                    .map(|r| (r.clone(), r == first))
                    .collect()
            }
            _ => Vec::new(),
        };
        let focus = cx.focus_handle();
        let (input, sub) = match value {
            Some(v) => {
                let input = cx.new(|cx| InputState::new(window, cx).default_value(v.clone()));
                let sub = cx.subscribe(&input, move |this, input, e: &InputEvent, cx| {
                    if matches!(e, InputEvent::Change) {
                        let name = input.read(cx).value().to_string();
                        this.validate(name, tag, cx);
                    }
                });
                // Hidden while Checkout and pull is picked.
                if existing.is_some() {
                    window.focus(&focus, cx);
                } else {
                    window.focus(&input.read(cx).focus_handle(cx), cx);
                }
                self.validate(v, tag, cx);
                (Some(input), Some(sub))
            }
            None => {
                // The message of a Squash takes the focus when ticked.
                let continuing = matches!(ask, Ask::ContinueMessage { .. });
                match (message.as_ref().filter(|_| stash), &textarea) {
                    (Some(m), _) => window.focus(&m.read(cx).focus_handle(cx), cx),
                    (None, Some(t)) if continuing => window.focus(&t.read(cx).focus_handle(cx), cx),
                    _ => window.focus(&focus, cx),
                }
                // Continue turns on and off as the message is typed.
                let typed = textarea
                    .as_ref()
                    .map(|t| cx.subscribe(t, |_, _, _: &InputEvent, cx| cx.notify()));
                (None, typed)
            }
        };
        let clean = matches!(ask, Ask::Clean { .. });
        let rewrite = matches!(ask, Ask::Rebase { .. } | Ask::Drop { .. });
        self.dialog = Some(Dialog {
            ask,
            input,
            check,
            valid: None,
            remotes,
            choice,
            message,
            textarea,
            delete_too,
            rewrite: None,
            interactive: self.dialog_choices.rebase_interactive,
            options,
            focus,
            _sub: sub,
        });
        if clean {
            self.count_clean(cx);
        }
        if let Some((rev, source)) = squash {
            self.list_squash(rev, source, window, cx);
        }
        if rewrite {
            self.check_rewrite(cx);
        }
        cx.notify();
    }

    /// Where a Squash goes: the current branch, or HEAD when detached.
    fn squash_target(&self) -> String {
        self.current_branch().unwrap_or_else(|| "HEAD".into())
    }

    /// Lists in the background the commits a Squash of `rev` brings and
    /// puts them in its message, unless the user has typed meanwhile (PRD
    /// 02, story 54). Pull into current branch lists what is known before
    /// its fetch.
    fn list_squash(
        &mut self,
        rev: String,
        source: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = &self.session else { return };
        let repo = s.repo().clone();
        let target = self.squash_target();
        let listed = rev.clone();
        let list = cx.background_spawn(async move { repo.subjects_to_merge(&listed) });
        self._tasks.push(cx.spawn_in(window, async move |this, cx| {
            let Ok(subjects) = list.await else { return };
            let _ = this.update_in(cx, |v, window, cx| {
                let Some(d) = &v.dialog else { return };
                let Some(t) = d.textarea.clone() else { return };
                let same = squash_source(&d.ask).is_some_and(|(r, _)| r == rev);
                let untouched =
                    t.read(cx).value().trim_end() == squash_message(&source, &target, &[]);
                if same && untouched {
                    let message = squash_message(&source, &target, &subjects);
                    t.update(cx, |t, cx| t.set_value(message, window, cx));
                    cx.notify();
                }
            });
        }));
    }

    /// Ticks or unticks `option` in the dialog. The message of a Squash
    /// takes the focus when it shows.
    fn tick(
        &mut self,
        option: DialogOption,
        on: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(d) = &mut self.dialog else { return };
        for (o, ticked) in &mut d.options {
            if *o == option {
                *ticked = on;
            }
        }
        if option == DialogOption::Squash
            && let Some(t) = d.textarea.as_ref().filter(|_| on)
        {
            window.focus(&t.read(cx).focus_handle(cx), cx);
        } else {
            window.focus(&d.focus, cx);
        }
        cx.notify();
    }

    /// Checks a branch name, or a tag name, with git in the background
    /// (story 38).
    fn validate(&mut self, name: String, tag: bool, cx: &mut Context<Self>) {
        let Some(s) = &self.session else { return };
        if let Some(d) = &mut self.dialog {
            d.valid = None;
        }
        let repo = s.repo().clone();
        let checked = name.clone();
        let check = cx.background_spawn(async move {
            if tag {
                repo.is_valid_tag_name(&checked)
            } else {
                repo.is_valid_branch_name(&checked)
            }
        });
        self._tasks.push(cx.spawn(async move |this, cx| {
            let ok = check.await.unwrap_or(false);
            let _ = this.update(cx, |v, cx| {
                let current = v
                    .dialog
                    .as_ref()
                    .and_then(|d| d.input.as_ref())
                    .map(|i| i.read(cx).value().to_string());
                if current.as_deref() == Some(name.as_str())
                    && let Some(d) = &mut v.dialog
                {
                    d.valid = Some(ok);
                    cx.notify();
                }
            });
        }));
    }

    fn can_confirm(&self, cx: &App) -> bool {
        let Some(d) = &self.dialog else { return false };
        let named = d.input.is_none() || d.valid == Some(true) && name(d, cx).is_some();
        // Checkout and pull needs no name; a new branch, one that is free
        // (PRD 01, story 24).
        let named = match (&d.ask, d.choice) {
            (Ask::CheckoutRemote { .. }, Some(0)) => true,
            (Ask::CheckoutRemote { .. }, _) => named && !self.name_taken(d, cx),
            _ => named,
        };
        let pushed = !matches!(d.ask, Ask::PushTag { .. } | Ask::PushBranch { .. })
            || d.remotes.iter().any(|(_, on)| *on);
        // Something to stash, and to clean once counted (PRD 01, story 46).
        let something = match d.ask {
            Ask::StashChanges => d.check == Some(true) || self.tracked_changes() > 0,
            Ask::Clean { files } => files.is_some_and(|n| n > 0),
            // Git has answered and nothing stands in the way.
            Ask::Rebase { .. } | Ask::Drop { .. } => Self::rewrite_ready(d),
            // Git refuses an empty message.
            Ask::ContinueMessage { .. } => d
                .textarea
                .as_ref()
                .is_some_and(|t| !t.read(cx).value().trim().is_empty()),
            // A Squash needs its message.
            _ => !d.ticked(DialogOption::Squash) || !d.typed_message(cx).trim().is_empty(),
        };
        !self.is_busy() && named && pushed && something
    }

    /// In the checkout of a remote branch whose name exists in local, the
    /// name typed has the focus while it shows (PRD 01, story 24).
    fn focus_checkout_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = &self.dialog else { return };
        if !matches!(d.ask, Ask::CheckoutRemote { .. }) || d.choice.is_none() {
            return;
        }
        match d.input.as_ref().filter(|_| d.choice == Some(1)) {
            Some(i) => window.focus(&i.read(cx).focus_handle(cx), cx),
            None => window.focus(&d.focus, cx),
        }
    }

    /// The new branch typed is already a local branch.
    fn name_taken(&self, d: &Dialog, cx: &App) -> bool {
        name(d, cx).is_some_and(|n| self.local_branch_exists(&n))
    }

    fn close_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dialog = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The main button, or Enter (story 37).
    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_confirm(cx) {
            return;
        }
        let Some(d) = self.dialog.take() else { return };
        let typed = name(&d, cx).unwrap_or_default();
        let check = d.check.unwrap_or(false);
        let choice = d.choice.unwrap_or(0);
        if let Ask::ContinueMessage { operation, .. } = &d.ask {
            let mut message = d
                .textarea
                .as_ref()
                .map(|t| t.read(cx).value().trim_end().to_string())
                .unwrap_or_default();
            message.push('\n');
            window.focus(&self.focus, cx);
            match self.reword_actions(operation, &message) {
                Ok(actions) => self.run_all(actions, cx),
                Err(e) => {
                    self.action_error = Some(e);
                    cx.notify();
                }
            }
            return;
        }
        if Self::opens_rebase_list(&d) {
            self.read_rebase_list(&d, window, cx);
            return;
        }
        if matches!(d.ask, Ask::Rebase { .. } | Ask::Drop { .. }) {
            window.focus(&self.focus, cx);
            match self.rewrite_actions(&d, cx) {
                Ok(actions) => self.run_all(actions, cx),
                Err(e) => {
                    self.action_error = Some(e);
                    cx.notify();
                }
            }
            return;
        }
        // Merge, Pull into current branch and Cherry-pick, with Squash, No
        // Commit and Record Origin (PRD 02, stories 54-57).
        if let Some(actions) = self.merge_actions(&d, check, cx) {
            window.focus(&self.focus, cx);
            self.run_all(actions, cx);
            return;
        }
        // Remote branches (PRD 01, stories 20-24).
        if let Some(actions) = Self::remote_actions(&d.ask, check) {
            window.focus(&self.focus, cx);
            self.run_all(actions, cx);
            return;
        }
        if let Ask::Delete { name } = &d.ask
            && d.delete_too.is_some()
        {
            let actions = Self::delete_branch_actions(&d, name.clone(), check);
            window.focus(&self.focus, cx);
            self.run_all(actions, cx);
            return;
        }
        if let Ask::CheckoutRemote { remote_branch } = &d.ask
            && d.choice == Some(0)
            && let Some(local) = self.existing_local(remote_branch)
        {
            // If they have diverged the checkout stays and nothing merges.
            let note = tr!(
                "remote_branch.not_pulled",
                branch = local,
                remote = remote_branch
            );
            let actions = ramal_git::SyncState::checkout_and_pull(&local, remote_branch);
            window.focus(&self.focus, cx);
            self.run_noting(actions, Some(note), cx);
            return;
        }
        if let Ask::PushTag { name } = &d.ask {
            let actions = d
                .remotes
                .iter()
                .filter(|(_, on)| *on)
                .map(|(remote, _)| Action::PushTag {
                    name: name.clone(),
                    remote: remote.clone(),
                })
                .collect();
            window.focus(&self.focus, cx);
            self.run_all(actions, cx);
            return;
        }
        if let Ask::PushBranch { branch } = &d.ask {
            let remotes: Vec<String> = d
                .remotes
                .iter()
                .filter(|(_, on)| *on)
                .map(|(r, _)| r.clone())
                .collect();
            let actions = self.push_branch_actions(branch, &remotes, check, choice);
            window.focus(&self.focus, cx);
            self.run_all(actions, cx);
            return;
        }
        if let Ask::StashApply { stash, pop } = &d.ask {
            self.remember_choice(|c| c.reinstate_index = check, cx);
            let (stash, index) = (stash.clone(), check);
            window.focus(&self.focus, cx);
            if *pop {
                // With conflicts git keeps the stash (PRD 01, story 41).
                let note = tr!("dialog.stash.not_dropped");
                self.run_noting(vec![Action::StashPop { stash, index }], Some(note), cx);
            } else {
                self.run(Action::StashApply { stash, index }, cx);
            }
            return;
        }
        // Hard asks once more before anything is discarded (PRD 01, story 44).
        if matches!(d.ask, Ask::ResetChanges)
            && super::uncommitted::RESET_CHANGES
                .get(choice)
                .map(|(m, _)| *m)
                == Some(ResetMode::Hard)
        {
            self.open_dialog(Ask::DiscardChanges, window, cx);
            return;
        }
        let action = match d.ask {
            Ask::Rename { from } => Action::RenameBranch { from, to: typed },
            Ask::CheckoutRemote { remote_branch } => Action::CheckoutRemote {
                remote_branch,
                name: typed,
            },
            Ask::Delete { name } => Action::DeleteBranch { name, force: check },
            Ask::DeleteTag { name } => Action::DeleteTag { name },
            Ask::PushTag { .. } | Ask::PushBranch { .. } => unreachable!("pushed above"),
            Ask::StashApply { .. } => unreachable!("applied above"),
            Ask::StashDrop { stash } => Action::StashDrop { stash },
            Ask::StashBranch { stash } => Action::StashBranch { name: typed, stash },
            Ask::AddTag { commit } => Action::AddTag {
                name: typed,
                commit,
                // An annotated tag may have an empty message, as in neo.
                message: (choice == 0).then(|| {
                    d.message
                        .as_ref()
                        .map(|m| m.read(cx).value().trim().to_string())
                        .unwrap_or_default()
                }),
            },
            Ask::CreateBranch { commit } => Action::CreateBranch {
                name: typed,
                commit,
            },
            Ask::CheckoutCommit { commit } => Action::CheckoutCommit { commit },
            Ask::Revert { commit, sides } => Action::Revert {
                commit,
                parent: side(&sides, choice),
            },
            Ask::Reset { commit } => Action::Reset {
                commit,
                mode: RESET_MODES[choice.min(RESET_MODES.len() - 1)].0,
            },
            Ask::AbortOperation { kind } => Action::Abort { kind },
            Ask::ContinueMessage { .. } => unreachable!("run above"),
            Ask::MarkResolved { path } => Action::MarkResolved { path },
            Ask::StashChanges => {
                self.remember_choice(|c| c.stash_untracked = check, cx);
                let message = d
                    .message
                    .as_ref()
                    .map(|m| m.read(cx).value().trim().to_string())
                    .filter(|m| !m.is_empty());
                Action::StashPush {
                    message,
                    untracked: check,
                }
            }
            Ask::ResetChanges => Action::Reset {
                commit: "HEAD".into(),
                mode: ResetMode::Mixed,
            },
            Ask::DiscardChanges => Action::Reset {
                commit: "HEAD".into(),
                mode: ResetMode::Hard,
            },
            Ask::ResetFile { source, path } => Action::RestoreFile { source, path },
            Ask::Clean { .. } => Action::Clean,
            Ask::DeleteRemoteBranch { .. }
            | Ask::FetchInto { .. }
            | Ask::PullInto { .. }
            | Ask::Merge { .. }
            | Ask::MergeCommit { .. }
            | Ask::CherryPick { .. }
            | Ask::Rebase { .. }
            | Ask::Drop { .. } => unreachable!("run above"),
        };
        window.focus(&self.focus, cx);
        self.run(action, cx);
    }

    /// The writes of Merge, Pull into current branch and Cherry-pick, with
    /// `check` their No fast-forward; `None` for the other dialogs. Squash
    /// is `merge --squash` and, without No Commit, its commit; No Commit
    /// in Merge forces `--no-ff` (PRD 02, stories 54-57). All their tick
    /// boxes are remembered.
    fn merge_actions(
        &mut self,
        d: &Dialog,
        check: bool,
        cx: &mut Context<Self>,
    ) -> Option<Vec<Action>> {
        let squash = d.ticked(DialogOption::Squash);
        let no_commit = d.ticked(DialogOption::NoCommit);
        let record_origin = d.ticked(DialogOption::RecordOrigin);
        let message = d.typed_message(cx);
        Some(match &d.ask {
            Ask::Merge { .. } | Ask::MergeCommit { .. } => {
                let (rev, _) = squash_source(&d.ask)?;
                self.remember_choice(
                    |c| {
                        c.merge_no_ff = check;
                        c.merge_squash = squash;
                        c.merge_no_commit = no_commit;
                    },
                    cx,
                );
                vec![if squash {
                    Action::Squash {
                        rev,
                        message,
                        commit: !no_commit,
                    }
                } else {
                    Action::Merge {
                        rev,
                        no_ff: check,
                        no_commit,
                    }
                }]
            }
            // Like Pull: fetch, then merge what it brought.
            Ask::PullInto { remote, branch } => {
                self.remember_choice(
                    |c| {
                        c.pull_no_ff = check;
                        c.pull_squash = squash;
                    },
                    cx,
                );
                let mut actions = ramal_git::SyncState::pull_from(remote, branch, check);
                if squash && let Some(merge) = actions.last_mut() {
                    *merge = Action::Squash {
                        rev: format!("{remote}/{branch}"),
                        message,
                        commit: true,
                    };
                }
                actions
            }
            Ask::CherryPick { commit, sides } => {
                self.remember_choice(
                    |c| {
                        c.cherry_pick_no_commit = no_commit;
                        c.cherry_pick_record_origin = record_origin;
                    },
                    cx,
                );
                vec![Action::CherryPick {
                    commit: commit.clone(),
                    parent: side(sides, d.choice.unwrap_or(0)),
                    no_commit,
                    record_origin,
                }]
            }
            _ => return None,
        })
    }

    pub(super) fn remember_choice(
        &mut self,
        f: impl FnOnce(&mut DialogChoices),
        cx: &mut Context<Self>,
    ) {
        let before = self.dialog_choices;
        f(&mut self.dialog_choices);
        if self.dialog_choices != before {
            cx.emit(RepoViewEvent::DialogChoices(self.dialog_choices));
        }
    }

    /// A double click on a label checks the branch out (story 26).
    /// It selects the label and runs its Checkout command, so it waits as
    /// the menu entry does.
    fn label_double_clicked(&mut self, l: &RefLabel, window: &mut Window, cx: &mut Context<Self>) {
        let command = match l.kind {
            LabelKind::Branch => Command::CheckoutBranch,
            LabelKind::Remote => Command::CheckoutRemoteBranch,
            LabelKind::Tag | LabelKind::RemoteHead => return,
        };
        self.selection = Some(Selection::Ref {
            label: l.clone(),
            remote: self
                .remote_menu(&l.text)
                .filter(|_| l.kind == LabelKind::Remote),
        });
        self.command(command, window, cx);
    }

    /// A ref label of a row, with its menu (stories 42-44).
    pub(super) fn render_label(&self, l: RefLabel, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let (fg, bd) = match l.kind {
            LabelKind::Branch => (theme.foreground, theme.primary),
            LabelKind::Remote | LabelKind::RemoteHead => (theme.muted_foreground, theme.border),
            LabelKind::Tag => (theme.foreground, theme.warning),
        };
        let kind = match l.kind {
            LabelKind::Branch => "branch",
            LabelKind::Remote => "remote",
            LabelKind::Tag => "tag",
            LabelKind::RemoteHead => "remote-head",
        };
        let view = cx.entity().downgrade();
        let menu_label = l.clone();
        let clicked = l.clone();
        div()
            .id(SharedString::from(format!("ref:{kind}:{}", l.text)))
            .test_support()
            .flex_none()
            .px_1()
            .rounded_sm()
            .border_1()
            .border_color(bd)
            .text_xs()
            .text_color(fg)
            .when(l.current, |d| d.font_weight(FontWeight::BOLD))
            .child(l.shown())
            .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                if e.click_count() == 2 {
                    cx.stop_propagation();
                    this.label_double_clicked(&clicked, window, cx);
                }
            }))
            .context_menu(move |menu, window, cx| {
                // What a remote branch offers (PRD 01, stories 20-23).
                let remote = (menu_label.kind == LabelKind::Remote)
                    .then(|| view.upgrade())
                    .flatten()
                    .and_then(|v| v.read(cx).remote_menu(&menu_label.text));
                let selection = Selection::Ref {
                    label: menu_label.clone(),
                    remote,
                };
                let menu = Self::select_for_menu(&view, selection, menu, window, cx);
                // A combined label: its remote branch in a submenu (PRD 02,
                // story 30).
                let Some(paired) = menu_label.paired.clone() else {
                    return menu;
                };
                let view = view.clone();
                menu.separator()
                    .submenu(paired.name.clone(), window, cx, move |sub, window, cx| {
                        Self::remote_submenu(&view, &paired.name, sub, window, cx)
                    })
            })
            .into_any_element()
    }

    pub(super) fn render_action_status(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = cx.theme().clone();
        if let Some(r) = &self.running {
            if r.action().and_then(Action::network).is_some() || r.merging() {
                return Some(self.render_network(r, cx));
            }
            let cmd = r
                .actions
                .iter()
                .map(Action::command_line)
                .collect::<Vec<_>>()
                .join(" && ");
            return Some(
                h_flex()
                    .id("action-running")
                    .test_support()
                    .w_full()
                    .px_4()
                    .py_1()
                    .gap_2()
                    .bg(theme.secondary)
                    .text_sm()
                    .child(gpui_kit::component::spinner::Spinner::new().small())
                    .child(div().font_family("monospace").child(cmd.clone()))
                    .into_any_element(),
            );
        }
        let e = self.action_error.as_ref()?;
        Some(self.render_action_error(e, cx))
    }

    pub(super) fn render_dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let d = self.dialog.as_ref()?;
        let theme = cx.theme().clone();
        let (message, check_label, ok) = match &d.ask {
            Ask::Rebase { .. } | Ask::Drop { .. } => {
                let (message, ok) = Self::rewrite_texts(d);
                (message, None, ok)
            }
            Ask::DeleteRemoteBranch { .. } | Ask::FetchInto { .. } | Ask::PullInto { .. } => {
                self.remote_dialog_texts(&d.ask).unwrap_or_default()
            }
            Ask::CheckoutRemote { remote_branch } if d.choice.is_some() => (
                tr!(
                    "remote_branch.checkout_exists",
                    local = self.existing_local(remote_branch).unwrap_or_default(),
                    name = remote_branch
                ),
                None,
                tr!("dialog.checkout_remote.ok"),
            ),
            Ask::Rename { from } => (
                tr!("dialog.rename.ask", name = from),
                None,
                tr!("dialog.rename.ok"),
            ),
            Ask::CheckoutRemote { remote_branch } => (
                tr!("dialog.checkout_remote.ask", name = remote_branch),
                None,
                tr!("dialog.checkout_remote.ok"),
            ),
            Ask::Delete { name } => (
                tr!("dialog.delete_branch.ask", name = name),
                Some(tr!("dialog.delete_branch.force")),
                tr!("dialog.delete_branch.ok"),
            ),
            Ask::Merge { rev } => (
                tr!("dialog.merge.ask", name = rev),
                Some(tr!("dialog.no_ff")),
                tr!("dialog.merge.ok"),
            ),
            Ask::DeleteTag { name } => (
                tr!("dialog.delete_tag.ask", name = name),
                None,
                tr!("dialog.delete_tag.ok"),
            ),
            Ask::PushTag { name } => (
                match d.remotes.as_slice() {
                    [(remote, _)] => tr!("dialog.push_tag.ask", name = name, remote = remote),
                    _ => tr!("dialog.push_tag.ask_remotes", name = name),
                },
                None,
                tr!("dialog.push_tag.ok"),
            ),
            Ask::PushBranch { branch } => (
                match d.remotes.as_slice() {
                    [(remote, _)] => {
                        tr!("dialog.push_branch.ask", name = branch, remote = remote)
                    }
                    _ => tr!("dialog.push_branch.ask_remotes", name = branch),
                },
                Some(tr!("dialog.push_branch.set_upstream")),
                tr!("dialog.push_branch.ok"),
            ),
            Ask::AddTag { commit } => (
                tr!("dialog.add_tag.ask", commit = short(commit)),
                None,
                tr!("dialog.add_tag.ok"),
            ),
            Ask::CreateBranch { commit } => (
                tr!("dialog.create_branch.ask", commit = short(commit)),
                None,
                tr!("dialog.create_branch.ok"),
            ),
            Ask::CheckoutCommit { commit } => (
                tr!("dialog.checkout.ask", commit = short(commit)),
                None,
                tr!("dialog.checkout.ok"),
            ),
            Ask::CherryPick { commit, .. } => (
                tr!("dialog.cherry_pick.ask", commit = short(commit)),
                None,
                tr!("dialog.cherry_pick.ok"),
            ),
            Ask::Revert { commit, .. } => (
                tr!("dialog.revert.ask", commit = short(commit)),
                None,
                tr!("dialog.revert.ok"),
            ),
            Ask::MergeCommit { commit } => (
                tr!("dialog.merge.ask_commit", commit = short(commit)),
                Some(tr!("dialog.no_ff")),
                tr!("dialog.merge.ok"),
            ),
            Ask::Reset { commit } => (
                tr!("dialog.reset.ask", commit = short(commit)),
                None,
                tr!("dialog.reset.ok"),
            ),
            Ask::StashApply { stash, pop: false } => (
                tr!("dialog.stash.apply", name = stash),
                Some(tr!("dialog.stash.reinstate_index")),
                tr!("dialog.stash.apply_ok"),
            ),
            Ask::StashApply { stash, pop: true } => (
                tr!("dialog.stash.pop", name = stash),
                Some(tr!("dialog.stash.reinstate_index")),
                tr!("dialog.stash.pop_ok"),
            ),
            Ask::StashDrop { stash } => (
                tr!("dialog.stash.drop", name = stash),
                None,
                tr!("dialog.stash.drop_ok"),
            ),
            Ask::StashBranch { stash } => (
                tr!("dialog.stash.branch", name = stash),
                None,
                tr!("dialog.stash.branch_ok"),
            ),
            Ask::AbortOperation { kind } => (
                super::operation::abort_question(*kind),
                None,
                tr!("operation.abort_ok"),
            ),
            Ask::ContinueMessage { .. } => (
                tr!("operation.message_ask"),
                None,
                tr!("operation.continue"),
            ),
            Ask::MarkResolved { path } => (
                tr!("conflicts.markers_ask", path = path),
                None,
                tr!("conflicts.markers_ok"),
            ),
            Ask::StashChanges => (
                tr!("uncommitted.stash_ask"),
                Some(tr!("uncommitted.stash_untracked")),
                tr!("uncommitted.stash_ok"),
            ),
            Ask::ResetChanges => (
                tr!("uncommitted.reset_ask"),
                None,
                tr!("uncommitted.reset_ok"),
            ),
            Ask::DiscardChanges => (
                tr!("uncommitted.hard_ask"),
                None,
                tr!("uncommitted.hard_ok"),
            ),
            Ask::ResetFile { source, path } => (
                tr!("file_menu.reset_ask", path = path, commit = short(source)),
                None,
                tr!("file_menu.reset_ok"),
            ),
            Ask::Clean { files } => (
                match files {
                    None => tr!("uncommitted.clean_counting"),
                    Some(0) => tr!("uncommitted.clean_nothing"),
                    Some(n) => t_count!("uncommitted.clean_ask", *n).into(),
                },
                None,
                tr!("uncommitted.clean_ok"),
            ),
        };
        let tag = matches!(d.ask, Ask::AddTag { .. });
        let choices: Vec<String> = match &d.ask {
            Ask::AddTag { .. } => vec![
                tr!("dialog.add_tag.annotated").into(),
                tr!("dialog.add_tag.lightweight").into(),
            ],
            Ask::CherryPick { sides, .. } | Ask::Revert { sides, .. } if sides.len() > 1 => {
                sides.clone()
            }
            Ask::Reset { .. } => RESET_MODES
                .iter()
                .map(|(_, l)| tr!(*l).to_string())
                .collect(),
            Ask::PushBranch { .. } => super::sync::PUSH_MODES
                .iter()
                .map(|l| tr!(*l).to_string())
                .collect(),
            Ask::ResetChanges => super::uncommitted::RESET_CHANGES
                .iter()
                .map(|(_, l)| tr!(*l).to_string())
                .collect(),
            Ask::CheckoutRemote { .. } if d.choice.is_some() => vec![
                tr!("remote_branch.checkout_and_pull").into(),
                tr!("remote_branch.checkout_new_name").into(),
            ],
            _ => Vec::new(),
        };
        let message_label = if tag {
            tr!("dialog.add_tag.message")
        } else {
            tr!("uncommitted.stash_message")
        };
        // Only untracked files, and Include Untracked off (PRD 01, story 46).
        let stash_nothing = matches!(d.ask, Ask::StashChanges)
            && d.check != Some(true)
            && self.tracked_changes() == 0;
        // No warning before anything is typed.
        let invalid = d.input.is_some() && d.valid == Some(false) && name(d, cx).is_some();
        // The checkout of a remote branch whose name exists in local: the
        // name goes under its choice (PRD 01, story 24).
        let checkout_remote = matches!(d.ask, Ask::CheckoutRemote { .. });
        let checkout_existing = checkout_remote && d.choice.is_some();
        let taken = checkout_remote && !invalid && self.name_taken(d, cx);
        let warning = |id: &'static str, text: SharedString| {
            div()
                .id(id)
                .test_support()
                .text_sm()
                .text_color(theme.danger)
                .child(text)
                .into_any_element()
        };
        let name_field = |show: bool| -> Vec<AnyElement> {
            let Some(i) = d.input.as_ref().filter(|_| show) else {
                return Vec::new();
            };
            let mut field = vec![Input::new(i).id("dialog-input").into_any_element()];
            if invalid {
                field.push(warning(
                    "dialog-invalid",
                    if tag {
                        tr!("dialog.invalid_tag")
                    } else {
                        tr!("dialog.invalid_branch")
                    },
                ));
            }
            if taken {
                field.push(warning("dialog-taken", tr!("remote_branch.name_taken")));
            }
            field
        };
        let can_confirm = self.can_confirm(cx);
        // The message to continue goes under the question; the one of a
        // Squash, under its tick box.
        let continuing = matches!(d.ask, Ask::ContinueMessage { .. });
        let squash_shown = !continuing && d.shows_textarea();
        Some(
            div()
                .absolute()
                .inset_0()
                // The rows under it must not get its clicks.
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(theme.overlay)
                .child(
                    v_flex()
                        .id("dialog")
                        .test_support()
                        .track_focus(&d.focus)
                        .w(px(if d.shows_textarea() { 600. } else { 460. }))
                        .p_4()
                        .gap_3()
                        .rounded_lg()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.background)
                        .capture_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                            // In a message of several lines Enter is a new
                            // line, and Ctrl+Enter confirms.
                            let lines = this.dialog.as_ref().is_some_and(Dialog::shows_textarea);
                            let m = &e.keystroke.modifiers;
                            match e.keystroke.key.as_str() {
                                "enter" if !lines || m.control || m.platform => {
                                    cx.stop_propagation();
                                    this.confirm(window, cx);
                                }
                                "escape" => {
                                    cx.stop_propagation();
                                    this.close_dialog(window, cx);
                                }
                                _ => {}
                            }
                        }))
                        .child(div().child(message))
                        .children(name_field(!checkout_existing))
                        .children(choices.into_iter().enumerate().map(|(i, label)| {
                            Radio::new(SharedString::from(format!("dialog-choice:{i}")))
                                .label(label)
                                .checked(d.choice == Some(i))
                                .on_click(cx.listener(move |this, _: &bool, window, cx| {
                                    if let Some(d) = &mut this.dialog {
                                        d.choice = Some(i);
                                        cx.notify();
                                    }
                                    this.focus_checkout_name(window, cx);
                                }))
                                .into_any_element()
                        }))
                        // Another name, under its choice (PRD 01, story 24).
                        .children(name_field(checkout_existing && d.choice == Some(1)))
                        .children(d.message.as_ref().map(|m| {
                            v_flex()
                                .gap_1()
                                .child(div().text_sm().child(message_label.clone()))
                                .child(Input::new(m).id("dialog-message"))
                                .into_any_element()
                        }))
                        .children(d.textarea.as_ref().filter(|_| continuing).map(|t| {
                            div()
                                .id("dialog-textarea")
                                .test_support()
                                .child(Textarea::new(t).w_full())
                                .into_any_element()
                        }))
                        .when(d.remotes.len() > 1, |c| {
                            c.children(d.remotes.iter().enumerate().map(|(i, (remote, on))| {
                                Checkbox::new(SharedString::from(format!("dialog-remote:{remote}")))
                                    .label(remote.clone())
                                    .checked(*on)
                                    .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                                        if let Some(d) = &mut this.dialog
                                            && let Some(r) = d.remotes.get_mut(i)
                                        {
                                            r.1 = *checked;
                                            cx.notify();
                                        }
                                    }))
                                    .into_any_element()
                            }))
                        })
                        .children(check_label.zip(d.check).map(|(label, checked)| {
                            // Squash and No Commit decide No fast-forward
                            // (PRD 02, stories 54 and 55).
                            let forced = d.forced_no_ff();
                            Checkbox::new("dialog-check")
                                .label(label)
                                .checked(forced.unwrap_or(checked))
                                .disabled(forced.is_some())
                                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                    if let Some(d) = &mut this.dialog {
                                        d.check = Some(*checked);
                                        cx.notify();
                                    }
                                }))
                                .into_any_element()
                        }))
                        .children(d.options.iter().map(|(option, on)| {
                            let option = *option;
                            Checkbox::new(option.id())
                                .label(option.label(&d.ask))
                                .checked(*on)
                                .on_click(cx.listener(move |this, on: &bool, window, cx| {
                                    this.tick(option, *on, window, cx)
                                }))
                                .into_any_element()
                        }))
                        .when(squash_shown, |c| {
                            c.children(d.textarea.as_ref().map(|t| {
                                div()
                                    .id("dialog-squash-message")
                                    .test_support()
                                    .child(Textarea::new(t).w_full())
                                    .into_any_element()
                            }))
                        })
                        .children(self.render_delete_too(d, cx))
                        .children(self.render_rewrite(d, cx))
                        .when(stash_nothing, |c| {
                            c.child(
                                div()
                                    .id("dialog-hint")
                                    .test_support()
                                    .text_sm()
                                    .text_color(theme.muted_foreground)
                                    .child(tr!("uncommitted.stash_nothing")),
                            )
                        })
                        .child(
                            h_flex()
                                .justify_end()
                                .gap_2()
                                .child(
                                    Button::new("dialog-cancel")
                                        .ghost()
                                        .label(tr!("common.cancel"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.close_dialog(window, cx)
                                        })),
                                )
                                .child(
                                    Button::new("dialog-ok")
                                        .primary()
                                        .label(ok)
                                        .disabled(!can_confirm)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.confirm(window, cx)
                                        })),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}

/// The `-m` of a cherry-pick or revert: the side picked, for a merge.
fn side(sides: &[String], choice: usize) -> Option<u32> {
    (sides.len() > 1).then(|| choice as u32 + 1)
}

/// The name typed in a dialog, trimmed; `None` when empty.
fn name(d: &Dialog, cx: &App) -> Option<String> {
    let v = d.input.as_ref()?.read(cx).value().trim().to_string();
    (!v.is_empty()).then_some(v)
}

/// What the commands of a commit row need of it.
#[derive(Clone, Debug)]
pub(super) struct MenuCommit {
    pub hash: String,
    pub subject: String,
    /// The parents of a merge, as the dialogs name them; empty otherwise.
    pub sides: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::{SQUASH_LIST, squash_message};

    #[test]
    fn a_squash_message_lists_its_commits_up_to_fifty() {
        assert_eq!(
            squash_message("topic", "main", &[]),
            "Squash of topic into main"
        );
        let two = ["one".to_string(), "two".to_string()];
        assert_eq!(
            squash_message("topic", "main", &two),
            "Squash of topic into main\n\n* one\n* two"
        );
        let many: Vec<String> = (1..=SQUASH_LIST + 3).map(|i| format!("c{i}")).collect();
        let m = squash_message("topic", "main", &many);
        let lines: Vec<&str> = m.lines().collect();
        assert_eq!(lines.len(), 2 + SQUASH_LIST + 1);
        assert_eq!(lines[2 + SQUASH_LIST - 1], "* c50");
        assert_eq!(lines.last(), Some(&"… and 3 more"));
    }
}
