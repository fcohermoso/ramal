//! Rebase and Drop (PRD 02, stories 58-60 and 69). The menus decide on the
//! loaded graph ([`RepoView::rewrite_facts`]); the dialog asks git again
//! before it lets anything run, and the rewrite goes through
//! `ramal --rebase-todo` (ADR 0006).

use gpui_kit::base::Disableable as _;
use gpui_kit::component::checkbox::Checkbox;
use ramal_core::lineage::{self, Lineage as _};
use ramal_core::rebase_todo;
use ramal_git::{Action, ActionError, DropBlocked, DropPlan, ObjectId, RebaseCheck, RefKind};

use super::actions::{Ask, Dialog};
use super::commands::Selection;
use super::*;
use crate::commands::{Rewrite, drop_reason};
use crate::i18n::{t_count, tr};

/// The program git runs as its sequence editor when it is not Ramal
/// itself ([`crate::use_rebase_todo_program`]).
pub(crate) struct RebaseTodoProgram(pub(crate) std::path::PathBuf);

impl Global for RebaseTodoProgram {}

/// What git said of a rebase or a Drop, before it runs.
#[derive(Clone, Debug)]
pub(super) enum Rewriting {
    Rebase(RebaseCheck),
    Drop(Result<DropPlan, DropBlocked>),
    /// Git could not tell: what it said.
    Failed(String),
}

impl RepoView {
    /// What the table needs to know to offer Rebase and Drop on the
    /// selection, from the rows loaded.
    pub(super) fn rewrite_facts(&self) -> Rewrite {
        let Some(h) = &self.history else {
            return Rewrite::default();
        };
        let on_branch = h.current_branch().is_some();
        let target = match &self.selection {
            Some(Selection::Commit(m)) => ObjectId::from_hex(m.hash.as_bytes()),
            Some(Selection::Ref { label, .. }) => {
                let kind = match label.kind {
                    LabelKind::Branch => RefKind::Branch,
                    LabelKind::Remote => RefKind::Remote,
                    LabelKind::Tag | LabelKind::RemoteHead => return Rewrite::default(),
                };
                h.refs()
                    .refs
                    .iter()
                    .find(|r| r.kind == kind && r.name == label.text)
                    .map(|r| r.target)
            }
            _ => None,
        };
        // Not loaded: the dialog asks git.
        let Some(row) = target.and_then(|t| h.find(&t)) else {
            return Rewrite {
                on_branch,
                ..Rewrite::default()
            };
        };
        let parents = |r| h.loaded_parents(r);
        let head = h.head_row();
        let commit = matches!(self.selection, Some(Selection::Commit(_)));
        Rewrite {
            on_branch,
            in_head: lineage::reaches(head, row, parents),
            drop: commit
                .then(|| {
                    lineage::drop_blocked(
                        head,
                        row,
                        parents,
                        |r| h.parent_count(r),
                        !self.config.history.first_parent,
                    )
                })
                .flatten(),
        }
    }

    /// Asks git, in the background, what stands in the way of the rebase
    /// or the Drop of the dialog.
    pub(super) fn check_rewrite(&mut self, cx: &mut Context<Self>) {
        let (Some(s), Some(d)) = (&self.session, &self.dialog) else {
            return;
        };
        let asked = d.ask.clone();
        let repo = s.repo().clone();
        let ask = asked.clone();
        let check = cx.background_spawn(async move {
            let r = match &ask {
                Ask::Rebase { onto, .. } => repo.rebase_check(onto).map(Rewriting::Rebase),
                Ask::Drop { commit, .. } => repo.drop_plan(commit).map(Rewriting::Drop),
                _ => return None,
            };
            Some(r.unwrap_or_else(|e| Rewriting::Failed(e.to_string())))
        });
        self._tasks.push(cx.spawn(async move |this, cx| {
            let Some(result) = check.await else { return };
            let _ = this.update(cx, |v, cx| {
                if let Some(d) = &mut v.dialog
                    && same_target(&d.ask, &asked)
                {
                    d.rewrite = Some(result);
                    cx.notify();
                }
            });
        }));
    }

    /// Whether the rebase or the Drop of `d` may run: git has answered and
    /// nothing stands in the way.
    pub(super) fn rewrite_ready(d: &Dialog) -> bool {
        match &d.rewrite {
            Some(Rewriting::Rebase(c)) => c.branch.is_some() && !c.contained && !c.uncommitted,
            Some(Rewriting::Drop(plan)) => plan.is_ok(),
            Some(Rewriting::Failed(_)) | None => false,
        }
    }

    /// The question of the dialog and its main button.
    pub(super) fn rewrite_texts(d: &Dialog) -> (SharedString, SharedString) {
        match &d.ask {
            Ask::Rebase { name, .. } => {
                let branch = match &d.rewrite {
                    Some(Rewriting::Rebase(RebaseCheck {
                        branch: Some(b), ..
                    })) => b.clone(),
                    _ => "HEAD".to_string(),
                };
                (
                    tr!("rebase.ask", branch = branch, onto = name),
                    tr!("rebase.ok"),
                )
            }
            Ask::Drop { subject, .. } => {
                let text = match &d.rewrite {
                    None => tr!("rebase.checking"),
                    Some(Rewriting::Drop(Ok(p))) => t_count!(
                        "rebase.drop_ask",
                        p.rewritten,
                        subject = subject,
                        branch = p.branch
                    )
                    .into(),
                    Some(Rewriting::Drop(Err(why))) => drop_reason(*why),
                    Some(Rewriting::Failed(e)) => e.clone().into(),
                    Some(Rewriting::Rebase(_)) => SharedString::default(),
                };
                (text, tr!("rebase.drop_ok"))
            }
            _ => Default::default(),
        }
    }

    /// The options and warnings of the rebase dialog (stories 59 and 60).
    pub(super) fn render_rewrite(&self, d: &Dialog, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Ask::Rebase { name, .. } = &d.ask else {
            return Vec::new();
        };
        let theme = cx.theme().clone();
        let note = |id: &'static str, text: SharedString, warn: bool| {
            div()
                .id(id)
                .test_support()
                .text_sm()
                .text_color(if warn {
                    theme.danger
                } else {
                    theme.muted_foreground
                })
                .child(text)
                .into_any_element()
        };
        let check = d.rewrite.as_ref().and_then(|r| match r {
            Rewriting::Rebase(c) => Some(c),
            _ => None,
        });
        let mut out = vec![
            v_flex()
                .gap_1()
                .child(
                    Checkbox::new("rebase-ignore-date")
                        .label(tr!("rebase.ignore_date"))
                        .checked(d.check == Some(true))
                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                            if let Some(d) = &mut this.dialog {
                                d.check = Some(*checked);
                                cx.notify();
                            }
                        })),
                )
                .child(note(
                    "rebase-ignore-date-note",
                    tr!("rebase.ignore_date_note"),
                    false,
                ))
                .into_any_element(),
            // Remembered, but it waits for the editor of the list (corte 11).
            v_flex()
                .gap_1()
                .child(
                    Checkbox::new("rebase-interactive")
                        .label(tr!("rebase.interactive"))
                        // Off with merges in the range (story 60).
                        .checked(
                            self.dialog_choices.rebase_interactive
                                && !check.is_some_and(|c| c.merge.is_some()),
                        )
                        .disabled(true),
                )
                .child(note(
                    "rebase-interactive-note",
                    tr!("rebase.interactive_later"),
                    false,
                ))
                .into_any_element(),
        ];
        match (&d.rewrite, check) {
            (None, _) => out.push(note("rebase-checking", tr!("rebase.checking"), false)),
            (Some(Rewriting::Failed(e)), _) => {
                out.push(note("rebase-failed", e.clone().into(), true));
            }
            (_, Some(c)) => {
                if let Some(m) = &c.merge {
                    out.push(note(
                        "rebase-merges",
                        tr!(
                            "rebase.merges",
                            commit = super::actions::short(&m.hash),
                            subject = m.subject
                        ),
                        true,
                    ));
                }
                match &c.branch {
                    None => out.push(note("rebase-detached", tr!("rebase.detached"), true)),
                    Some(b) if c.contained => out.push(note(
                        "rebase-contained",
                        tr!("rebase.contained", branch = b, onto = name),
                        true,
                    )),
                    Some(_) => {}
                }
                if c.uncommitted {
                    out.push(note("rebase-uncommitted", tr!("rebase.uncommitted"), true));
                }
            }
            _ => {}
        }
        out
    }

    /// What the rebase or the Drop of `d` runs. Ignore Date is remembered
    /// for the repo.
    pub(super) fn rewrite_actions(
        &mut self,
        d: &Dialog,
        cx: &mut Context<Self>,
    ) -> Result<Vec<Action>, ActionError> {
        match (&d.ask, &d.rewrite) {
            (Ask::Rebase { onto, .. }, _) => {
                let ignore_date = d.check == Some(true);
                if ignore_date != self.ignore_date {
                    self.ignore_date = ignore_date;
                    cx.emit(RepoViewEvent::IgnoreDate(ignore_date));
                }
                Ok(vec![Action::Rebase {
                    onto: onto.clone(),
                    ignore_date,
                }])
            }
            (Ask::Drop { .. }, Some(Rewriting::Drop(Ok(plan)))) => {
                let fail = |command: &str, output: String| ActionError {
                    command: command.to_string(),
                    output,
                    cancelled: false,
                };
                let Some(s) = &self.session else {
                    return Ok(Vec::new());
                };
                let file = s
                    .repo()
                    .write_todo(&plan.todo)
                    .map_err(|e| fail("RAMAL_TODO", e.to_string()))?;
                let exe = match cx.try_global::<RebaseTodoProgram>() {
                    Some(p) => p.0.clone(),
                    None => std::env::current_exe().map_err(|e| fail("ramal", e.to_string()))?,
                };
                let editor =
                    ramal_git::editor_command(&exe, &[rebase_todo::FLAG, &file.to_string_lossy()]);
                // Drop never ignores the date (PRD 02, "Rebase y Drop").
                Ok(vec![Action::RebaseInteractive {
                    base: plan.base.clone(),
                    ignore_date: false,
                    editor,
                }])
            }
            _ => Ok(Vec::new()),
        }
    }
}

/// Whether two questions are about the same rebase or Drop.
fn same_target(a: &Ask, b: &Ask) -> bool {
    match (a, b) {
        (Ask::Rebase { onto: x, .. }, Ask::Rebase { onto: y, .. }) => x == y,
        (Ask::Drop { commit: x, .. }, Ask::Drop { commit: y, .. }) => x == y,
        _ => false,
    }
}
