//! Menus and dialogs of branches and tags (PRD stories 26, 37-40, 42-44),
//! and the indicator and errors of the action that runs.

use gpui_kit::base::Disableable as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::radio::Radio;
use ramal_core::state::DialogChoices;
use ramal_core::{ActionEvent, ActionQueue};
use ramal_git::{Action, ActionError, OperationKind, ResetMode};

use std::rc::Rc;

use super::network::Running;
use super::*;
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
}

/// The kinds of `git reset`, in the order the dialog lists them, and the keys
/// of their texts.
const RESET_MODES: [(ResetMode, &str); 3] = [
    (ResetMode::Soft, "dialog.reset.soft"),
    (ResetMode::Mixed, "dialog.reset.mixed"),
    (ResetMode::Hard, "dialog.reset.hard"),
];

/// The short hash the dialogs show.
fn short(commit: &str) -> &str {
    &commit[..commit.len().min(8)]
}

pub(super) struct Dialog {
    pub(super) ask: Ask,
    input: Option<Entity<InputState>>,
    /// The tick box of the dialog, if it has one.
    check: Option<bool>,
    /// Whether the name typed is valid; `None` while git checks it.
    valid: Option<bool>,
    /// The remotes a tag may go to, and whether each is ticked.
    remotes: Vec<(String, bool)>,
    /// The option picked among the dialog's radio buttons, if it has any.
    choice: Option<usize>,
    /// The message of a new tag.
    message: Option<Entity<InputState>>,
    /// Delete Branch's "Also delete it on the remote" (PRD 01, story 21).
    pub(super) delete_too: Option<super::remote::DeleteToo>,
    focus: FocusHandle,
    _sub: Option<Subscription>,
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
        match result {
            Err(e) if e.cancelled => {
                // A cancelled fetch needs nothing; a push may have arrived.
                if running.as_ref().is_some_and(Running::is_push) {
                    self.push_cancelled = true;
                }
            }
            Err(e) => {
                self.action_error = Some(e);
                // The note speaks of the last action of the sequence: the
                // pull of a checkout and pull, not its checkout.
                let last = running
                    .as_ref()
                    .is_none_or(|r| r.current + 1 >= r.actions.len());
                self.action_note = note.filter(|_| last);
            }
            Ok(_) => {
                if let Some(r) = &running {
                    self.fetched(&r.actions, cx);
                }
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
            | Ask::MarkResolved { .. }
            | Ask::ResetChanges
            | Ask::DiscardChanges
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
                match message.as_ref().filter(|_| stash) {
                    Some(m) => window.focus(&m.read(cx).focus_handle(cx), cx),
                    None => window.focus(&focus, cx),
                }
                (None, None)
            }
        };
        let clean = matches!(ask, Ask::Clean { .. });
        self.dialog = Some(Dialog {
            ask,
            input,
            check,
            valid: None,
            remotes,
            choice,
            message,
            delete_too,
            focus,
            _sub: sub,
        });
        if clean {
            self.count_clean(cx);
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
            _ => true,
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
        // Remote branches (PRD 01, stories 20-24).
        if let Some(actions) = self.remote_actions(&d.ask, check, cx) {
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
            Ask::Merge { rev } => {
                self.remember_choice(|c| c.merge_no_ff = check, cx);
                Action::Merge { rev, no_ff: check }
            }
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
            Ask::CherryPick { commit, sides } => Action::CherryPick {
                commit,
                parent: side(&sides, choice),
            },
            Ask::Revert { commit, sides } => Action::Revert {
                commit,
                parent: side(&sides, choice),
            },
            Ask::MergeCommit { commit } => {
                self.remember_choice(|c| c.merge_no_ff = check, cx);
                Action::Merge {
                    rev: commit,
                    no_ff: check,
                }
            }
            Ask::Reset { commit } => Action::Reset {
                commit,
                mode: RESET_MODES[choice.min(RESET_MODES.len() - 1)].0,
            },
            Ask::AbortOperation { kind } => Action::Abort { kind },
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
            Ask::Clean { .. } => Action::Clean,
            Ask::DeleteRemoteBranch { .. } | Ask::FetchInto { .. } | Ask::PullInto { .. } => {
                unreachable!("run above")
            }
        };
        window.focus(&self.focus, cx);
        self.run(action, cx);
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
    fn label_double_clicked(&mut self, l: &RefLabel, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy() || self.blocked().is_some() {
            return;
        }
        match l.kind {
            LabelKind::Branch if !l.current => self.run(
                Action::CheckoutBranch {
                    name: l.text.clone(),
                },
                cx,
            ),
            LabelKind::Remote => self.open_dialog(
                Ask::CheckoutRemote {
                    remote_branch: l.text.clone(),
                },
                window,
                cx,
            ),
            _ => {}
        }
    }

    /// A ref label of a row, with its menu (stories 42-44).
    pub(super) fn render_label(&self, l: RefLabel, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let (fg, bd) = match l.kind {
            LabelKind::Branch => (theme.foreground, theme.primary),
            LabelKind::Remote => (theme.muted_foreground, theme.border),
            LabelKind::Tag => (theme.foreground, theme.warning),
        };
        let kind = match l.kind {
            LabelKind::Branch => "branch",
            LabelKind::Remote => "remote",
            LabelKind::Tag => "tag",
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
            .child(l.text.clone())
            .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                if e.click_count() == 2 {
                    cx.stop_propagation();
                    this.label_double_clicked(&clicked, window, cx);
                }
            }))
            .context_menu(move |menu, _, cx| {
                let (busy, no_remotes, blocked) = view.upgrade().map_or((false, true, None), |v| {
                    let v = v.read(cx);
                    (v.is_busy(), v.remotes.is_empty(), v.blocked())
                });
                // What a remote branch offers (PRD 01, stories 20-23).
                let remote = (menu_label.kind == LabelKind::Remote)
                    .then(|| view.upgrade())
                    .flatten()
                    .and_then(|v| v.read(cx).remote_menu(&menu_label.text));
                let state = MenuState {
                    busy,
                    no_remotes,
                    blocked,
                    remote,
                };
                label_menu(menu, &menu_label, state, view.clone())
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
        Some(
            v_flex()
                .id("action-error")
                .test_support()
                .w_full()
                .max_h(px(240.))
                .px_4()
                .py_2()
                .gap_1()
                .bg(theme.danger.opacity(0.12))
                .border_b_1()
                .border_color(theme.danger)
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .font_family("monospace")
                                .text_color(theme.danger)
                                .child(e.command.clone()),
                        )
                        .child(
                            Button::new("action-error-close")
                                .xsmall()
                                .ghost()
                                .label("×")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.action_error = None;
                                    this.action_note = None;
                                    cx.notify();
                                })),
                        ),
                )
                .children(
                    self.action_note
                        .clone()
                        .map(|note| div().id("action-note").test_support().text_sm().child(note)),
                )
                .child(
                    div()
                        .id("action-error-output")
                        .overflow_y_scroll()
                        .font_family("monospace")
                        .text_xs()
                        .whitespace_normal()
                        .child(e.output.clone()),
                )
                .into_any_element(),
        )
    }

    pub(super) fn render_dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let d = self.dialog.as_ref()?;
        let theme = cx.theme().clone();
        let (message, check_label, ok) = match &d.ask {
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
                        .w(px(460.))
                        .p_4()
                        .gap_3()
                        .rounded_lg()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.background)
                        .capture_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                            match e.keystroke.key.as_str() {
                                "enter" => {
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
                            Checkbox::new("dialog-check")
                                .label(label)
                                .checked(checked)
                                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                    if let Some(d) = &mut this.dialog {
                                        d.check = Some(*checked);
                                        cx.notify();
                                    }
                                }))
                                .into_any_element()
                        }))
                        .children(self.render_delete_too(d, cx))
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

/// What a menu item does to the view.
type MenuAction = Rc<dyn Fn(&mut RepoView, &mut Window, &mut Context<RepoView>)>;

/// What the menu of a label needs to know of the view.
#[derive(Clone)]
struct MenuState {
    busy: bool,
    no_remotes: bool,
    /// The operation in progress, which keeps some writes waiting.
    blocked: Option<OperationKind>,
    /// The menu of a remote branch whose remote is known.
    remote: Option<super::remote::RemoteMenu>,
}

fn label_menu(
    menu: PopupMenu,
    l: &RefLabel,
    state: MenuState,
    view: WeakEntity<RepoView>,
) -> PopupMenu {
    let MenuState {
        busy,
        no_remotes,
        blocked,
        remote,
    } = state;
    let item = |label: SharedString, disabled: bool, f: MenuAction| {
        let view = view.clone();
        PopupMenuItem::new(label)
            .disabled(disabled)
            .on_click(move |_, window, cx| {
                let f = f.clone();
                let _ = view.update(cx, |v, cx| f(v, window, cx));
            })
    };
    // Writes that wait for the operation in progress (story 35).
    let guarded = |label: SharedString, disabled: bool, f: MenuAction| match blocked {
        Some(kind) => super::operation::blocked_item(label, kind),
        None => item(label, disabled, f),
    };
    let name = l.text.clone();
    let copy = {
        let name = name.clone();
        move |label: SharedString| {
            let name = name.clone();
            item(
                label,
                false,
                Rc::new(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(name.clone()))
                }),
            )
        }
    };
    match l.kind {
        LabelKind::Branch => {
            let (n1, n2, n3, n4, n5) = (
                name.clone(),
                name.clone(),
                name.clone(),
                name.clone(),
                name.clone(),
            );
            menu.item(guarded(
                tr!("menu.branch.checkout"),
                busy || l.current,
                Rc::new(move |v, _, cx| v.run(Action::CheckoutBranch { name: n1.clone() }, cx)),
            ))
            .item(item(
                tr!("menu.branch.rename"),
                busy,
                Rc::new(move |v, w, cx| v.open_dialog(Ask::Rename { from: n2.clone() }, w, cx)),
            ))
            .item(item(
                tr!("menu.branch.delete"),
                busy,
                Rc::new(move |v, w, cx| v.open_dialog(Ask::Delete { name: n3.clone() }, w, cx)),
            ))
            .item(guarded(
                tr!("menu.branch.merge"),
                busy || l.current,
                Rc::new(move |v, w, cx| v.open_dialog(Ask::Merge { rev: n4.clone() }, w, cx)),
            ))
            // Not a write of the working tree: allowed during an operation.
            .item(item(
                tr!("menu.branch.push"),
                busy || no_remotes,
                Rc::new(move |v, w, cx| {
                    v.open_dialog(Ask::PushBranch { branch: n5.clone() }, w, cx)
                }),
            ))
            .separator()
            .item(copy(tr!("menu.branch.copy")))
        }
        LabelKind::Remote => {
            let n1 = name.clone();
            let menu = menu.item(guarded(
                tr!("menu.branch.checkout_remote"),
                busy,
                Rc::new(move |v, w, cx| {
                    v.open_dialog(
                        Ask::CheckoutRemote {
                            remote_branch: n1.clone(),
                        },
                        w,
                        cx,
                    )
                }),
            ));
            let menu = match &remote {
                Some(r) => RepoView::remote_menu_items(menu, r, busy, blocked, view.clone()),
                None => menu,
            };
            menu.separator().item(copy(tr!("menu.branch.copy")))
        }
        LabelKind::Tag => {
            let (n1, n2) = (name.clone(), name.clone());
            menu.item(item(
                tr!("menu.tag.delete"),
                busy,
                Rc::new(move |v, w, cx| v.open_dialog(Ask::DeleteTag { name: n1.clone() }, w, cx)),
            ))
            .item(item(
                tr!("menu.tag.push"),
                busy || no_remotes,
                Rc::new(move |v, w, cx| v.open_dialog(Ask::PushTag { name: n2.clone() }, w, cx)),
            ))
            .separator()
            .item(copy(tr!("menu.tag.copy")))
        }
    }
}

/// What the commit menu needs of a row.
#[derive(Clone)]
pub(super) struct MenuCommit {
    pub hash: String,
    pub subject: String,
    /// The parents of a merge, as the dialogs name them; empty otherwise.
    pub sides: Vec<String>,
}

impl RepoView {
    /// The menu of a commit row (story 41).
    pub(super) fn commit_menu(
        menu: PopupMenu,
        c: &MenuCommit,
        busy: bool,
        blocked: Option<OperationKind>,
        view: WeakEntity<RepoView>,
    ) -> PopupMenu {
        let item = |label: SharedString, disabled: bool, f: MenuAction| {
            let view = view.clone();
            PopupMenuItem::new(label)
                .disabled(disabled)
                .on_click(move |_, window, cx| {
                    let f = f.clone();
                    let _ = view.update(cx, |v, cx| f(v, window, cx));
                })
        };
        let ask = |label: SharedString, make: fn(&MenuCommit) -> Ask| {
            let c = c.clone();
            item(
                label,
                busy,
                Rc::new(move |v, w, cx| v.open_dialog(make(&c), w, cx)),
            )
        };
        // Writes that wait for the operation in progress (story 35).
        let guarded = |label: SharedString, make: fn(&MenuCommit) -> Ask| match blocked {
            Some(kind) => super::operation::blocked_item(label, kind),
            None => ask(label, make),
        };
        let copy = |label: SharedString, text: String| {
            item(
                label,
                false,
                Rc::new(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))
                }),
            )
        };
        menu.item(ask(tr!("menu.commit.add_tag"), |c| Ask::AddTag {
            commit: c.hash.clone(),
        }))
        .item(ask(tr!("menu.commit.create_branch"), |c| {
            Ask::CreateBranch {
                commit: c.hash.clone(),
            }
        }))
        .separator()
        .item(guarded(tr!("menu.commit.checkout"), |c| {
            Ask::CheckoutCommit {
                commit: c.hash.clone(),
            }
        }))
        .item(guarded(tr!("menu.commit.cherry_pick"), |c| {
            Ask::CherryPick {
                commit: c.hash.clone(),
                sides: c.sides.clone(),
            }
        }))
        .item(guarded(tr!("menu.commit.revert"), |c| Ask::Revert {
            commit: c.hash.clone(),
            sides: c.sides.clone(),
        }))
        .separator()
        .item(guarded(tr!("menu.commit.merge"), |c| Ask::MergeCommit {
            commit: c.hash.clone(),
        }))
        .item(guarded(tr!("menu.commit.reset"), |c| Ask::Reset {
            commit: c.hash.clone(),
        }))
        .separator()
        .item(copy(tr!("menu.commit.copy_hash"), c.hash.clone()))
        .item(copy(tr!("menu.commit.copy_subject"), c.subject.clone()))
    }
}
