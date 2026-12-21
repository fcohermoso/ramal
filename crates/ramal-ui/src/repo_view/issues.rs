//! Issue linking in a tab (PRD 04, stories 15-21): the linking of this
//! repo over its shared file and the global one, the links of the detail and "View Issue" on
//! the menu of a branch.

use std::rc::Rc;

use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use ramal_core::integrations::{IssueLink, IssueLinking, Layers, Source};

use super::commands::Selection;
use super::*;
use crate::commands::Command;
use crate::issue_linking::open_url;

impl RepoView {
    /// The issue linking that applies, and where it comes from (story 15).
    pub fn applied_issue_linking(&self) -> (Option<&IssueLinking>, Source) {
        Layers {
            local: self.issue_linking.as_ref(),
            shared: self
                .shared
                .as_ref()
                .and_then(ramal_core::shared_config::SharedConfig::issue_linking),
            global: self.config.issue_linking.as_ref(),
        }
        .issue_linking()
    }

    /// The issue linking of this repo, if it has one.
    pub fn local_issue_linking(&self) -> Option<&IssueLinking> {
        self.issue_linking.as_ref()
    }

    /// A new issue linking for this repo, or `None` to inherit (story 15).
    /// The workspace saves it; the detail shows it at once.
    pub fn set_issue_linking(&mut self, linking: Option<IssueLinking>, cx: &mut Context<Self>) {
        if linking == self.issue_linking {
            return;
        }
        self.issue_linking = linking;
        self.linking_changed(cx);
        cx.emit(RepoViewEvent::IssueLinking);
    }

    /// What applies may have changed: the detail shows it.
    pub(super) fn linking_changed(&mut self, cx: &mut Context<Self>) {
        if self.sync_linker() {
            self.build_message(cx);
            cx.notify();
        }
    }

    /// Compiles what applies, if it changed. Whether it did.
    pub(super) fn sync_linker(&mut self) -> bool {
        let applied = self.applied_issue_linking().0;
        if self.linker.as_ref().map(|l| l.linking()) == applied {
            return false;
        }
        // What is saved was checked, but a file edited by hand may not be.
        self.linker = applied.and_then(|l| l.compile().ok()).map(Rc::new);
        true
    }

    /// The subjects of the commits loaded, for the proposal (story 17).
    pub(crate) fn loaded_subjects(&self) -> Vec<String> {
        self.history.as_ref().map_or_else(Vec::new, |h| {
            (0..h.len())
                .filter(|r| h.stash(*r).is_none())
                .map(|r| h.subject(r).to_string())
                .collect()
        })
    }

    /// The issues a branch of a menu names (story 20): a local branch by
    /// its name, a remote one by its name on the remote.
    pub(super) fn issues_of(&self, selection: Option<&Selection>) -> Vec<IssueLink> {
        let (Some(linker), Some(Selection::Ref { label, remote })) = (&self.linker, selection)
        else {
            return Vec::new();
        };
        let name = match label.kind {
            LabelKind::Branch => &label.text,
            LabelKind::Remote => remote.as_ref().map_or(&label.text, |r| &r.branch),
            LabelKind::Tag | LabelKind::RemoteHead => return Vec::new(),
        };
        linker.matches(name)
    }

    /// "View Issue": the first issue of the branch selected; the menu
    /// offers the others in a submenu.
    pub(super) fn view_issue(&self, window: &mut Window, cx: &mut App) {
        if let Some(issue) = self.issues_of(self.selection.as_ref()).first() {
            open_url(&issue.url, window, cx);
        }
    }
}

/// "View Issue" with several issues (story 20): a submenu with the text of
/// each, which opens it. With one, the entry stays as it is.
pub(super) fn issue_submenu(
    issues: Vec<IssueLink>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> impl FnMut(PopupMenu, Command) -> (PopupMenu, bool) {
    let mut issues = Some(issues);
    move |menu, command| {
        if command != Command::ViewIssue || issues.as_ref().is_none_or(|i| i.len() < 2) {
            return (menu, false);
        }
        let issues = issues.take().expect("checked");
        let menu = menu.submenu(command.label(), window, cx, move |sub, _, _| {
            issues.iter().fold(sub, |sub, issue| {
                let url = issue.url.clone();
                sub.item(
                    PopupMenuItem::new(issue.text.clone())
                        .on_click(move |_, window, cx| open_url(&url, window, cx)),
                )
            })
        });
        (menu, true)
    }
}
