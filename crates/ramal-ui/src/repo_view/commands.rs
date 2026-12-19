//! The commands of a tab (ADR 0005): the selection they act on, what the
//! table needs to know of the view, what each one does, and the menus of
//! the rows, which select their row and then dispatch the command's action.

use gpui_kit::component::menu::PopupMenu;
use ramal_core::LogOrder;
use ramal_git::{Action, SyncState};

use super::actions::{Ask, MenuCommit};
use super::remote::RemoteMenu;
use super::stash::MenuStash;
use super::*;
use crate::commands::{self, Command, Facts, RemoteFacts, RowMenu, Selected};
use crate::labels::RefLabel;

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

impl RepoView {
    /// What the table of commands needs to know of this tab.
    pub fn command_facts(&self) -> Facts {
        let sync = self.sync.as_ref();
        let branch = sync.and_then(|s| s.branch.as_ref());
        let upstream = sync.and_then(SyncState::upstream);
        Facts {
            tabs: true,
            repo: self.session.is_some(),
            busy: self.is_busy(),
            operation: self.blocked(),
            conflicts: self.conflicts().len(),
            remotes: !self.remotes.is_empty(),
            pull: branch.is_some() && upstream.is_some(),
            push: branch.is_some() && (upstream.is_some() || !self.remotes.is_empty()),
            tracked: self.tracked_changes(),
            untracked: self.untracked(),
            selected: self.selection.as_ref().map(Selection::selected),
            detail: self.open.is_some() && self.diff.is_none() && self.dialog.is_none(),
        }
    }

    /// A right click on a row or a label: selects it, and its menu comes
    /// from the table, each entry dispatching the action of its command.
    pub(super) fn select_for_menu(
        view: &WeakEntity<RepoView>,
        selection: Selection,
        menu: PopupMenu,
        cx: &mut App,
    ) -> PopupMenu {
        let Some(view) = view.upgrade() else {
            return menu;
        };
        let kind = selection.menu();
        view.update(cx, |v, _| v.selection = Some(selection));
        let v = view.read(cx);
        commands::row_menu(menu, kind, &v.command_facts(), v.focus.clone())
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
                    let action = if command == Command::ContinueOperation {
                        Action::Continue { kind }
                    } else {
                        Action::Skip { kind }
                    };
                    self.run(action, cx);
                }
                None
            }
            (Command::AbortOperation, _) => self
                .blocked()
                .and_then(|kind| ask(Ask::AbortOperation { kind })),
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
        cx: &mut App,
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
        let facts = Facts {
            selected: Some(selection.selected()),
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
        commands::row_submenu(menu, kind, &facts, run)
    }
}
