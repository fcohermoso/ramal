//! Remote branches (PRD 01, stories 20-24): Delete Remote Branch, Fetch
//! into local branch and Pull into current branch in the menu of a remote
//! branch, "Also delete it on the remote" in Delete Branch, and Checkout of
//! a remote branch whose name exists in local.
//!
//! Deleting on the remote and Force Fetch always start unticked and are
//! not remembered (story 47); No fast-forward of the pull is.

use std::rc::Rc;

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use ramal_git::{Action, OperationKind, SyncState, split_remote_branch};

use super::actions::{Ask, Dialog};
use super::*;
use crate::i18n::tr;

/// What the menu of a remote branch offers besides Checkout and Copy.
#[derive(Clone, Debug)]
pub(super) struct RemoteMenu {
    pub remote: String,
    pub branch: String,
    /// A local branch has its name and is not the current one (story 22).
    pub fetch_into: bool,
    /// HEAD is detached: there is no current branch to pull into.
    pub detached: bool,
}

/// Delete Branch's tick box for the upstream: the remote, the branch on it,
/// and whether it is ticked.
#[derive(Clone, Debug)]
pub(super) struct DeleteToo {
    pub remote: String,
    pub branch: String,
    pub on: bool,
}

impl DeleteToo {
    /// `origin/x`, as the graph names it.
    fn name(&self) -> String {
        format!("{}/{}", self.remote, self.branch)
    }
}

type MenuAction = Rc<dyn Fn(&mut RepoView, &mut Window, &mut Context<RepoView>)>;

impl RepoView {
    /// What the menu of the remote branch `name` (`origin/x`) offers;
    /// `None` when no remote of the repo names it.
    pub(super) fn remote_menu(&self, name: &str) -> Option<RemoteMenu> {
        let (remote, branch) = split_remote_branch(name, &self.remotes)?;
        let sync = self.sync.as_ref();
        let current = sync.and_then(|s| s.branch.as_deref());
        Some(RemoteMenu {
            remote: remote.to_string(),
            branch: branch.to_string(),
            fetch_into: sync.is_some_and(|s| s.branches.contains(branch))
                && current != Some(branch),
            detached: current.is_none(),
        })
    }

    /// The upstream that Delete Branch may delete too (story 21): only a
    /// remote one that Ramal still sees.
    pub(super) fn delete_too(&self, branch: &str) -> Option<DeleteToo> {
        let sync = self.sync.as_ref()?;
        let up = sync.upstreams.get(branch).filter(|up| !up.is_local())?;
        sync.remote_heads
            .contains_key(up.name())
            .then(|| DeleteToo {
                remote: up.remote.clone(),
                branch: up.branch.clone(),
                // Destructive: always unticked (story 47).
                on: false,
            })
    }

    /// The local branch with the name of the remote branch `remote_branch`,
    /// if there is one: its checkout offers Checkout and pull (story 24).
    pub(super) fn existing_local(&self, remote_branch: &str) -> Option<String> {
        let (_, branch) = split_remote_branch(remote_branch, &self.remotes)?;
        self.local_branch_exists(branch).then(|| branch.to_string())
    }

    pub(super) fn local_branch_exists(&self, name: &str) -> bool {
        self.sync
            .as_ref()
            .is_some_and(|s| s.branches.contains(name))
    }

    /// The writes a remote-branch dialog confirms, with `check` its tick
    /// box; `None` for the other dialogs.
    pub(super) fn remote_actions(
        &mut self,
        ask: &Ask,
        check: bool,
        cx: &mut Context<Self>,
    ) -> Option<Vec<Action>> {
        Some(match ask {
            Ask::DeleteRemoteBranch { remote, branch } => vec![Action::DeleteRemoteBranch {
                remote: remote.clone(),
                branch: branch.clone(),
            }],
            Ask::FetchInto { remote, branch } => vec![Action::FetchInto {
                remote: remote.clone(),
                branch: branch.clone(),
                local: branch.clone(),
                force: check,
            }],
            Ask::PullInto { remote, branch } => {
                self.remember_choice(|c| c.pull_no_ff = check, cx);
                SyncState::pull_from(remote, branch, check)
            }
            _ => return None,
        })
    }

    /// The message, the tick box and the main button of a remote-branch
    /// dialog; `None` for the other dialogs.
    pub(super) fn remote_dialog_texts(
        &self,
        ask: &Ask,
    ) -> Option<(SharedString, Option<SharedString>, SharedString)> {
        let full = |remote: &str, branch: &str| format!("{remote}/{branch}");
        Some(match ask {
            Ask::DeleteRemoteBranch { remote, branch } => (
                tr!(
                    "remote_branch.delete_ask",
                    name = full(remote, branch),
                    remote = remote
                ),
                None,
                tr!("remote_branch.delete_ok"),
            ),
            Ask::FetchInto { remote, branch } => (
                tr!(
                    "remote_branch.fetch_into_ask",
                    name = full(remote, branch),
                    local = branch
                ),
                Some(tr!("remote_branch.force_fetch")),
                tr!("remote_branch.fetch_into_ok"),
            ),
            Ask::PullInto { remote, branch } => (
                tr!(
                    "remote_branch.pull_into_ask",
                    name = full(remote, branch),
                    branch = self.current_branch().unwrap_or_default()
                ),
                Some(tr!("dialog.no_ff")),
                tr!("remote_branch.pull_into_ok"),
            ),
            _ => return None,
        })
    }

    /// The items of the menu of a remote branch after Checkout (stories
    /// 20, 22 and 23). Pull waits for the operation in progress (story
    /// 35); deleting it and fetching into a branch that is not the current
    /// one do not.
    pub(super) fn remote_menu_items(
        menu: PopupMenu,
        r: &RemoteMenu,
        busy: bool,
        blocked: Option<OperationKind>,
        view: WeakEntity<RepoView>,
    ) -> PopupMenu {
        let item = |label: SharedString, disabled: bool, ask: Ask| {
            let view = view.clone();
            let f: MenuAction = Rc::new(move |v, w, cx| v.open_dialog(ask.clone(), w, cx));
            PopupMenuItem::new(label)
                .disabled(busy || disabled)
                .on_click(move |_, window, cx| {
                    let f = f.clone();
                    let _ = view.update(cx, |v, cx| f(v, window, cx));
                })
        };
        let (remote, branch) = (r.remote.clone(), r.branch.clone());
        let menu = menu.item(item(
            tr!("remote_branch.delete"),
            false,
            Ask::DeleteRemoteBranch {
                remote: remote.clone(),
                branch: branch.clone(),
            },
        ));
        let menu = if r.fetch_into {
            menu.item(item(
                tr!("remote_branch.fetch_into"),
                false,
                Ask::FetchInto {
                    remote: remote.clone(),
                    branch: branch.clone(),
                },
            ))
        } else {
            menu
        };
        let pull = Ask::PullInto { remote, branch };
        menu.item(match blocked {
            Some(kind) => super::operation::blocked_item(tr!("remote_branch.pull_into"), kind),
            None => item(tr!("remote_branch.pull_into"), r.detached, pull),
        })
    }

    /// "Also delete origin/x on the remote" in Delete Branch (story 21).
    pub(super) fn render_delete_too(
        &self,
        d: &Dialog,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let too = d.delete_too.as_ref()?;
        Some(
            Checkbox::new("dialog-check-remote")
                .label(tr!("remote_branch.delete_too", name = too.name()))
                .checked(too.on)
                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                    if let Some(too) = this.dialog.as_mut().and_then(|d| d.delete_too.as_mut()) {
                        too.on = *checked;
                        cx.notify();
                    }
                }))
                .into_any_element(),
        )
    }

    /// The writes of Delete Branch: the local branch and then, if ticked,
    /// its upstream on the remote. If the first fails, the remote keeps it.
    pub(super) fn delete_branch_actions(d: &Dialog, name: String, force: bool) -> Vec<Action> {
        let mut actions = vec![Action::DeleteBranch { name, force }];
        if let Some(too) = d.delete_too.as_ref().filter(|t| t.on) {
            actions.push(Action::DeleteRemoteBranch {
                remote: too.remote.clone(),
                branch: too.branch.clone(),
            });
        }
        actions
    }
}
