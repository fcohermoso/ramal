//! The commands of a tab (ADR 0005): the selection they act on, what the
//! table needs to know of the view, what each one does, and the menus of
//! the rows, which select their row and then dispatch the command's action.

use gpui_kit::component::menu::PopupMenu;
use ramal_core::LogOrder;
use ramal_git::{Action, OperationKind, SyncState};

use super::actions::{Ask, MenuCommit};
use super::remote::RemoteMenu;
use super::stash::MenuStash;
use super::*;
use crate::commands::{self, Command, Facts, RemoteFacts, RowMenu, Selected};
use crate::labels::RefLabel;
use crate::palette::{self, RefChoice};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::{Notification, NotificationType};
use ramal_git::ObjectId;

/// Says that the ref `name` is not in what the tab loads.
fn ref_not_shown(name: &str, window: &mut Window, cx: &mut App) {
    let text = tr!("palette.refs.not_shown", name = name);
    let note = Notification::new()
        .with_type(NotificationType::Warning)
        .id::<RefNotShown>()
        .content(move |_, _, _| {
            div()
                .id("ref-not-shown")
                .test_support()
                .text_sm()
                .child(text.clone())
                .into_any_element()
        });
    window.push_notification(note, cx);
}

/// What the commands of a row act on. It keeps what the menu showed (the
/// hash, the name), not the row, so a refresh does not change its target.
#[derive(Clone, Debug)]
pub(super) enum Selection {
    Commit(MenuCommit),
    Stash(MenuStash),
    /// A branch, remote branch or tag; a remote branch with what its menu
    /// offers, if a remote of the repo names it.
    Ref {
        label: RefLabel,
        remote: Option<RemoteMenu>,
    },
    Uncommitted,
}

impl Selection {
    fn selected(&self) -> Selected {
        match self {
            Selection::Commit(_) => Selected::Commit,
            Selection::Stash(_) => Selected::Stash,
            Selection::Uncommitted => Selected::Uncommitted,
            Selection::Ref { label, remote } => match label.kind {
                LabelKind::Branch => Selected::Branch {
                    current: label.current,
                },
                LabelKind::Remote => Selected::Remote {
                    remote: remote.as_ref().map(|r| RemoteFacts {
                        fetch_into: r.fetch_into,
                        detached: r.detached,
                    }),
                },
                LabelKind::Tag => Selected::Tag,
                LabelKind::RemoteHead => Selected::RemoteHead,
            },
        }
    }

    fn menu(&self) -> RowMenu {
        match self {
            Selection::Commit(_) => RowMenu::Commit,
            Selection::Stash(_) => RowMenu::Stash,
            Selection::Uncommitted => RowMenu::Uncommitted,
            Selection::Ref { label, remote } => match label.kind {
                LabelKind::Branch => RowMenu::Branch,
                LabelKind::Remote => RowMenu::Remote {
                    known: remote.is_some(),
                },
                LabelKind::Tag => RowMenu::Tag,
                LabelKind::RemoteHead => RowMenu::RemoteHead,
            },
        }
    }
}

/// What the commands of the commit at row `r` need of it.
pub(super) fn menu_commit(h: &History, r: usize) -> MenuCommit {
    // In first parent mode a merge only has its first parent loaded; the
    // others are still sides to pick.
    let mut parents: Vec<_> = h.parents(r).collect();
    parents.resize(h.parent_count(r).max(parents.len()), ParentRef::NotLoaded);
    MenuCommit {
        hash: h.hash(r).to_string(),
        subject: h.subject(r).to_string(),
        sides: if parents.len() > 1 {
            parents
                .iter()
                .enumerate()
                .map(|(i, p)| match p {
                    ParentRef::Loaded(p) => {
                        let p = *p as usize;
                        format!("{}: {}", &h.hash(p).to_string()[..8], h.subject(p))
                    }
                    ParentRef::NotLoaded => tr!("dialog.parent", number = i + 1).to_string(),
                })
                .collect()
        } else {
            Vec::new()
        },
    }
}

/// A ref chosen in the palette whose commit has not loaded yet: the rows
/// that arrive are searched for it, and `found` gets its row, or `None`
/// once everything has loaded without it.
pub(super) struct Seek {
    target: ObjectId,
    found: async_channel::Sender<Option<usize>>,
}

/// The note of a ref that is not in the graph: one at a time.
struct RefNotShown;

impl RepoView {
    /// What opening the detail of `target` selects.
    pub(super) fn selection_of(&self, target: Target) -> Option<Selection> {
        match target {
            Target::Uncommitted => Some(Selection::Uncommitted),
            Target::Commit { row, .. } => {
                let h = self.history.as_ref().filter(|h| row < h.len())?;
                Some(match h.stash(row) {
                    Some(n) => Selection::Stash(MenuStash {
                        name: ramal_git::Stash::name(n),
                        hash: h.hash(row).to_string(),
                    }),
                    None => Selection::Commit(menu_commit(h, row)),
                })
            }
        }
    }

    /// The subject of the commit selected, for the palette's title of its
    /// group (PRD 02, story 10).
    pub fn selected_subject(&self) -> Option<String> {
        match &self.selection {
            Some(Selection::Commit(c)) => Some(c.subject.clone()),
            _ => None,
        }
    }

    /// The refs "Go to Branch or Tag…" offers (story 11): those the tab
    /// shows.
    pub fn ref_choices(&self) -> Vec<RefChoice> {
        let Some(h) = &self.history else {
            return Vec::new();
        };
        let loads = &self.config.history;
        palette::ref_choices(h.refs(), loads.remotes, loads.tags)
    }

    /// Selects the commit of `choice` and centres it. Until it has loaded,
    /// the rest of the history loads; if it is not in what the tab loads,
    /// a note says so.
    pub(crate) fn go_to_ref(
        &mut self,
        choice: RefChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(h) = &self.history else { return };
        if let Some(row) = h.find(&choice.target) {
            self.go_to_row(row, window, cx);
            return;
        }
        if h.is_complete() {
            ref_not_shown(&choice.name, window, cx);
            return;
        }
        let (found, wait) = async_channel::bounded(1);
        self.seeking = Some(Seek {
            target: choice.target,
            found,
        });
        if let Some(s) = &self.session {
            s.load_all();
        }
        let name = choice.name;
        self._tasks.push(cx.spawn_in(window, async move |this, cx| {
            let Ok(row) = wait.recv().await else { return };
            let _ = this.update_in(cx, |v, window, cx| match row {
                Some(row) => v.go_to_row(row, window, cx),
                None => ref_not_shown(&name, window, cx),
            });
        }));
    }

    /// New rows arrived: is the ref sought among them?
    pub(super) fn seek(&mut self) {
        let (Some(s), Some(h)) = (&self.seeking, &self.history) else {
            return;
        };
        let row = h.find(&s.target);
        if row.is_some() || h.is_complete() {
            let _ = s.found.try_send(row);
            self.seeking = None;
        }
    }

    /// Selects a commit row and centres it, with its detail if a detail
    /// was open, as Go to HEAD does (PRD 02, stories 8 and 11).
    fn go_to_row(&mut self, row: usize, _: &mut Window, cx: &mut Context<Self>) {
        let Some(h) = &self.history else { return };
        if row >= h.len() {
            return;
        }
        let target = Target::Commit {
            row,
            id: h.hash(row),
        };
        let detail = self.open.is_some();
        self.go_to_target(target, detail, cx);
    }

    /// What the table of commands needs to know of this tab.
    pub fn command_facts(&self) -> Facts {
        let sync = self.sync.as_ref();
        let branch = sync.and_then(|s| s.branch.as_ref());
        let upstream = sync.and_then(SyncState::upstream);
        Facts {
            tabs: true,
            // The workspace knows these two.
            other_tabs: false,
            updates: false,
            repo: self.session.is_some(),
            busy: self.is_busy(),
            operation: self.blocked(),
            abort_only: self.operation().is_some_and(|o| o.abort_only),
            reword: self.operation().is_some_and(|o| o.reword.is_some()),
            conflicts: self.conflicts().len(),
            remotes: !self.remotes.is_empty(),
            pull: branch.is_some() && upstream.is_some(),
            push: branch.is_some() && (upstream.is_some() || !self.remotes.is_empty()),
            tracked: self.tracked_changes(),
            untracked: self.untracked(),
            selected: self.selection.as_ref().map(Selection::selected),
            detail: self.open.is_some()
                && self.diff.is_none()
                && self.file_view.is_none()
                && self.dialog.is_none(),
            rewrite: self.rewrite_facts(),
            other_selected: self.other_selected(),
            uncommitted_row: self.uncommitted_row(),
            file: self.file_facts(),
            review: self.review_facts(),
            reviews: self.reviews.len(),
            issue_matches: self.issues_of(self.selection.as_ref()).len(),
            pull_request: self.pull_request_facts(self.selection.as_ref()),
            exportable: self.exportable().is_some(),
        }
    }

    /// A right click on a row or a label: selects it, and its menu comes
    /// from the table, each entry dispatching the action of its command.
    pub(super) fn select_for_menu(
        view: &WeakEntity<RepoView>,
        selection: Selection,
        menu: PopupMenu,
        window: &mut Window,
        cx: &mut Context<PopupMenu>,
    ) -> PopupMenu {
        let Some(view) = view.upgrade() else {
            return menu;
        };
        let kind = selection.menu();
        view.update(cx, |v, _| v.selection = Some(selection));
        let v = view.read(cx);
        let (facts, focus) = (v.command_facts(), v.focus.clone());
        let issues = v.issues_of(v.selection.as_ref());
        let submenu = issues::issue_submenu(issues, window, cx);
        commands::row_menu_with(menu, kind, &facts, focus, submenu)
    }

    /// A command of this tab, from its action or a button: it runs if the
    /// table lets it, and says why if it has to wait.
    pub(crate) fn command(
        &mut self,
        command: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !commands::may_run(command, &self.command_facts(), window, cx) {
            return;
        }
        let sel = self.selection.clone();
        let ask = |a: Ask| Some(a);
        let ask = match (command, sel) {
            // The repository.
            (Command::Refresh, _) => {
                self.refresh(cx);
                None
            }
            (Command::ViewIssue, _) => {
                self.view_issue(window, cx);
                None
            }
            (Command::CreatePullRequest, _) => {
                self.create_pull_request(window, cx);
                None
            }
            (Command::OpenRepoSettings, _) => {
                self.open_repo_settings(window, cx);
                None
            }
            (Command::ExportRepoConfig, _) => {
                self.export_repo_config(window, cx);
                None
            }
            (Command::Fetch, _) => {
                self.fetch_all(cx);
                None
            }
            (Command::Pull, _) => {
                self.pull(cx);
                None
            }
            (Command::Push, _) => {
                self.push(window, cx);
                None
            }
            (Command::ToggleRemotes, _) => {
                self.toggle_remotes(cx);
                None
            }
            // What it loads (PRD 02, stories 18-23).
            (Command::ToggleTags, _) => {
                self.toggle_tags(cx);
                None
            }
            (Command::ToggleStashes, _) => {
                self.toggle_stashes(cx);
                None
            }
            (Command::ToggleRemoteHead, _) => {
                self.toggle_remote_head(cx);
                None
            }
            (Command::OrderByCommitDate, _) => {
                self.set_order(LogOrder::Date, cx);
                None
            }
            (Command::OrderByAuthorDate, _) => {
                self.set_order(LogOrder::AuthorDate, cx);
                None
            }
            (Command::OrderTopologically, _) => {
                self.set_order(LogOrder::Topo, cx);
                None
            }
            (Command::ToggleFirstParent, _) => {
                self.toggle_first_parent(cx);
                None
            }
            // The finder and Go to HEAD (PRD 02, stories 1-8).
            (Command::Find, _) => {
                self.open_finder(window, cx);
                None
            }
            (Command::GoToHead, _) => {
                self.go_to_head(window, cx);
                None
            }
            (Command::NextStash, _) => {
                self.go_to_stash(true, window, cx);
                None
            }
            (Command::PreviousStash, _) => {
                self.go_to_stash(false, window, cx);
                None
            }
            // Moving from the detail (PRD 02, story 34).
            (Command::SelectPreviousRow, _) => {
                self.step(false, cx);
                None
            }
            (Command::SelectNextRow, _) => {
                self.step(true, cx);
                None
            }
            (Command::GoToChild, _) => {
                self.go_to_child(true, cx);
                None
            }
            (Command::GoToOtherChild, _) => {
                self.go_to_child(false, cx);
                None
            }
            (Command::GoToParent, _) => {
                self.go_to_parent(0, cx);
                None
            }
            (Command::GoToSecondParent, _) => {
                self.go_to_parent(1, cx);
                None
            }
            // The operation in progress.
            (Command::ContinueOperation | Command::SkipOperation, _) => {
                if let Some(kind) = self.blocked() {
                    // The exact message of the commit (corte 11).
                    if command == Command::ContinueOperation && kind == OperationKind::Rebase {
                        self.continue_rebase(cx);
                        return;
                    }
                    let action = if command == Command::ContinueOperation {
                        Action::Continue { kind }
                    } else {
                        Action::Skip { kind }
                    };
                    self.run(action, cx);
                }
                None
            }
            (Command::ContinueWithMessage, _) => {
                self.continue_with_message(window, cx);
                None
            }
            (Command::AbortOperation, _) => self
                .blocked()
                .and_then(|kind| ask(Ask::AbortOperation { kind })),
            // The code reviews of the repo (PRD 03, story 13).
            (Command::EndAllReviews, _) => {
                self.ask_end_all_reviews(window, cx);
                None
            }
            // Comparison (PRD 02, stories 35-37).
            (Command::CompareWithSelected, Some(Selection::Commit(MenuCommit { hash, .. })))
            | (Command::CompareWithSelected, Some(Selection::Stash(MenuStash { hash, .. }))) => {
                self.compare_with_selected(&hash, cx);
                None
            }
            (Command::CompareWithUncommitted, Some(Selection::Commit(MenuCommit { hash, .. })))
            | (Command::CompareWithUncommitted, Some(Selection::Stash(MenuStash { hash, .. }))) => {
                self.compare_with_uncommitted(&hash, cx);
                None
            }
            // The file of a menu (stories 38-42).
            (
                Command::ViewFileAtRevision
                | Command::DiffFileWithWorking
                | Command::OpenFile
                | Command::ShowFileInFolder
                | Command::ResetFile
                | Command::CopyFileRelativePath
                | Command::CopyFileAbsolutePath
                | Command::MarkFileReviewed
                | Command::MarkFileNotReviewed,
                _,
            ) => self.file_command(command, window, cx),
            // The code review shown (PRD 03, stories 1, 3 and 10).
            (
                Command::StartReview
                | Command::EndReview
                | Command::ToggleReviewedAndNext
                | Command::NextPendingFile
                | Command::PreviousPendingFile,
                _,
            ) => {
                self.review_command(command, window, cx);
                None
            }
            // The commit selected.
            (c, Some(Selection::Commit(m))) => {
                let commit = m.hash.clone();
                match c {
                    Command::AddTag => ask(Ask::AddTag { commit }),
                    Command::CreateBranch => ask(Ask::CreateBranch { commit }),
                    Command::CheckoutCommit => ask(Ask::CheckoutCommit { commit }),
                    Command::CherryPick => ask(Ask::CherryPick {
                        commit,
                        sides: m.sides,
                    }),
                    Command::Revert => ask(Ask::Revert {
                        commit,
                        sides: m.sides,
                    }),
                    Command::MergeCommit => ask(Ask::MergeCommit { commit }),
                    Command::ResetToCommit => ask(Ask::Reset { commit }),
                    Command::RebaseOnCommit => ask(Ask::Rebase {
                        name: format!("{} «{}»", &commit[..commit.len().min(8)], m.subject),
                        onto: commit,
                    }),
                    Command::DropCommit => ask(Ask::Drop {
                        commit,
                        subject: m.subject,
                    }),
                    Command::CopyCommitHash => copy(commit, cx),
                    Command::CopyCommitSubject => copy(m.subject, cx),
                    _ => None,
                }
            }
            // A stash.
            (c, Some(Selection::Stash(s))) => {
                let stash = s.name.clone();
                match c {
                    Command::ApplyStash => ask(Ask::StashApply { stash, pop: false }),
                    Command::PopStash => ask(Ask::StashApply { stash, pop: true }),
                    Command::BranchFromStash => ask(Ask::StashBranch { stash }),
                    Command::DropStash => ask(Ask::StashDrop { stash }),
                    Command::CopyStashName => copy(stash, cx),
                    Command::CopyStashHash => copy(s.hash, cx),
                    _ => None,
                }
            }
            // A branch, remote branch or tag.
            (c, Some(Selection::Ref { label, remote })) => {
                let name = label.text;
                let remote = remote.map(|r| (r.remote, r.branch));
                match (c, remote) {
                    (Command::CheckoutBranch, _) => {
                        self.run(Action::CheckoutBranch { name }, cx);
                        None
                    }
                    (Command::RenameBranch, _) => ask(Ask::Rename { from: name }),
                    (Command::DeleteBranch, _) => ask(Ask::Delete { name }),
                    (Command::MergeBranch, _) => ask(Ask::Merge { rev: name }),
                    (Command::RebaseOnBranch, _) => ask(Ask::Rebase {
                        onto: name.clone(),
                        name,
                    }),
                    (Command::PushBranch, _) => ask(Ask::PushBranch { branch: name }),
                    (Command::CheckoutRemoteBranch, _) => ask(Ask::CheckoutRemote {
                        remote_branch: name,
                    }),
                    (Command::DeleteRemoteBranch, Some((remote, branch))) => {
                        ask(Ask::DeleteRemoteBranch { remote, branch })
                    }
                    (Command::FetchIntoBranch, Some((remote, branch))) => {
                        ask(Ask::FetchInto { remote, branch })
                    }
                    (Command::PullIntoCurrent, Some((remote, branch))) => {
                        ask(Ask::PullInto { remote, branch })
                    }
                    (Command::DeleteTag, _) => ask(Ask::DeleteTag { name }),
                    (Command::PushTag, _) => ask(Ask::PushTag { name }),
                    (Command::CopyBranchName | Command::CopyTagName, _) => copy(name, cx),
                    _ => None,
                }
            }
            // The uncommitted changes.
            (Command::StashChanges, Some(Selection::Uncommitted)) => ask(Ask::StashChanges),
            (Command::ResetChanges, Some(Selection::Uncommitted)) => ask(Ask::ResetChanges),
            (Command::CleanUntracked, Some(Selection::Uncommitted)) => {
                ask(Ask::Clean { files: None })
            }
            _ => None,
        };
        if let Some(ask) = ask {
            self.open_dialog(ask, window, cx);
        }
    }
}

/// Copy …: puts `text` on the clipboard.
fn copy(text: String, cx: &mut Context<RepoView>) -> Option<Ask> {
    cx.write_to_clipboard(ClipboardItem::new_string(text));
    None
}

impl RepoView {
    /// The submenu of a combined label (PRD 02, story 30): the commands of
    /// its remote branch `name`. Each entry selects the remote branch and
    /// then dispatches its action, as any menu does (ADR 0005).
    pub(super) fn remote_submenu(
        view: &WeakEntity<RepoView>,
        name: &str,
        menu: PopupMenu,
        window: &mut Window,
        cx: &mut Context<PopupMenu>,
    ) -> PopupMenu {
        let Some(entity) = view.upgrade() else {
            return menu;
        };
        let v = entity.read(cx);
        let selection = Selection::Ref {
            label: RefLabel {
                kind: LabelKind::Remote,
                text: name.to_string(),
                current: false,
                paired: None,
            },
            remote: v.remote_menu(name),
        };
        let issues = v.issues_of(Some(&selection));
        let facts = Facts {
            selected: Some(selection.selected()),
            issue_matches: issues.len(),
            pull_request: v.pull_request_facts(Some(&selection)),
            ..v.command_facts()
        };
        let kind = selection.menu();
        let focus = v.focus.clone();
        let view = view.clone();
        let run: commands::RunEntry = std::rc::Rc::new(move |c, window, cx| {
            let selected = selection.clone();
            let _ = view.update(cx, |v, _| v.selection = Some(selected));
            focus.dispatch_action(c.action().as_ref(), window, cx);
        });
        let submenu = issues::issue_submenu(issues, window, cx);
        commands::row_submenu(menu, kind, &facts, run, submenu)
    }
}

impl RepoView {
    /// Whether the commit or stash of the menu is not the row selected, so
    /// "Compare with Selected" has two ends (story 35).
    fn other_selected(&self) -> bool {
        let hash = match &self.selection {
            Some(Selection::Commit(m)) => &m.hash,
            Some(Selection::Stash(s)) => &s.hash,
            _ => return false,
        };
        match self.selected_target() {
            Some(Target::Uncommitted) => true,
            Some(Target::Commit { id, .. }) => id.to_string() != *hash,
            None => false,
        }
    }
}
