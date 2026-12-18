//! The operation in progress (PRD 01, stories 31-35, #59): a fixed amber
//! strip under the tab bar, apart from the strip of the action that runs,
//! while git waits in the middle of a merge, cherry-pick or revert; the
//! group "In conflict" of the uncommitted changes; and the writes that
//! wait until it ends. Everything comes from git's own files, so it serves
//! as it is for the rebase of Phase 2.

use gpui_kit::base::Disableable as _;
use gpui_kit::component::menu::PopupMenuItem;
use ramal_core::WorktreeState;
use ramal_git::{Action, ActionError, Operation, OperationKind, has_conflict_markers};

use super::actions::Ask;
use super::*;
use crate::i18n::tr;

/// What the view knows of the working tree besides its count.
#[derive(Debug, Default)]
pub(super) struct OperationState {
    operation: Option<Operation>,
    conflicts: Vec<String>,
    /// `merge.tool`, read while there are conflicts.
    merge_tool: Option<String>,
    /// Untracked files among the uncommitted ones (PRD 01, story 46).
    untracked: usize,
}

impl RepoView {
    /// The operation in progress, as last read.
    pub fn operation(&self) -> Option<&Operation> {
        self.op.operation.as_ref()
    }

    /// The files in conflict, as last read.
    pub fn conflicts(&self) -> &[String] {
        &self.op.conflicts
    }

    /// The untracked files among the uncommitted ones, as last read.
    pub fn untracked(&self) -> usize {
        self.op.untracked
    }

    /// The operation that keeps checkout, merge, cherry-pick, revert,
    /// reset, pull, stash and apply or pop from starting (story 35).
    pub(crate) fn blocked(&self) -> Option<OperationKind> {
        self.op.operation.as_ref().map(|o| o.kind)
    }

    /// A new reading of the working tree. When an action stopped on its
    /// conflicts the bar says it all, so git's output goes away.
    pub(super) fn set_worktree(&mut self, state: WorktreeState, merge_tool: Option<String>) {
        if state.operation.is_some()
            && !state.conflicts.is_empty()
            && self
                .action_error
                .as_ref()
                .is_some_and(|e| e.output.contains("CONFLICT"))
        {
            self.action_error = None;
        }
        self.op = OperationState {
            operation: state.operation,
            conflicts: state.conflicts,
            merge_tool,
            untracked: state.untracked,
        };
    }

    pub(super) fn render_operation(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let op = self.op.operation.as_ref()?;
        let theme = cx.theme().clone();
        let busy = self.is_busy();
        let n = self.op.conflicts.len();
        let kind = op.kind;
        let count = if n == 0 {
            tr!("operation.no_conflicts").to_string()
        } else {
            t_count!("operation.conflicts", n)
        };
        Some(
            h_flex()
                .id("operation-bar")
                .test_support()
                .w_full()
                .px_4()
                .py_1()
                .gap_3()
                .text_sm()
                .bg(theme.warning.opacity(0.18))
                .border_b_1()
                .border_color(theme.warning)
                .child(
                    div()
                        .id("operation-title")
                        .test_support()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(operation_title(op)),
                )
                .children(op.step.map(|s| {
                    div().id("operation-step").test_support().child(tr!(
                        "operation.step",
                        current = s.current,
                        total = s.total
                    ))
                }))
                .child(
                    div()
                        .id("operation-conflicts")
                        .test_support()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(theme.muted_foreground)
                        .child(count),
                )
                .child(
                    Button::new("operation-continue")
                        .small()
                        .primary()
                        .label(tr!("operation.continue"))
                        .disabled(busy || n > 0)
                        .when(n > 0, |b| b.tooltip(t_count!("operation.resolve_first", n)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.run(Action::Continue { kind }, cx)
                        })),
                )
                .when(kind.can_skip(), |d| {
                    d.child(
                        Button::new("operation-skip")
                            .small()
                            .outline()
                            .label(tr!("operation.skip"))
                            .disabled(busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.run(Action::Skip { kind }, cx)
                            })),
                    )
                })
                .child(
                    Button::new("operation-abort")
                        .small()
                        .ghost()
                        .label(tr!("operation.abort"))
                        .disabled(busy)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_dialog(Ask::AbortOperation { kind }, window, cx)
                        })),
                )
                .into_any_element(),
        )
    }

    /// The group "In conflict", first in the detail of the uncommitted
    /// changes (story 33).
    pub(super) fn render_conflicts(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.op.conflicts.is_empty() {
            return None;
        }
        let theme = cx.theme().clone();
        let busy = self.is_busy();
        let tool = self.op.merge_tool.is_some();
        Some(
            v_flex()
                .id("conflicts")
                .test_support()
                .pb_2()
                .mb_1()
                .border_b_1()
                .border_color(theme.border)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.warning)
                        .child(tr!("conflicts.title")),
                )
                .children(self.op.conflicts.iter().map(|path| {
                    let (p1, p2, p3) = (path.clone(), path.clone(), path.clone());
                    h_flex()
                        .id(SharedString::from(format!("conflict:{path}")))
                        .test_support()
                        .h(px(26.))
                        .gap_1()
                        .child(div().flex_1().min_w_0().truncate().child(path.clone()))
                        .child(
                            Button::new(SharedString::from(format!("conflict-open:{path}")))
                                .xsmall()
                                .ghost()
                                .label(tr!("conflicts.open"))
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.open_conflict(&p1, cx)),
                                ),
                        )
                        .when(tool, |d| {
                            d.child(
                                Button::new(SharedString::from(format!(
                                    "conflict-mergetool:{path}"
                                )))
                                .xsmall()
                                .ghost()
                                .label(tr!("conflicts.mergetool"))
                                .disabled(busy)
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.open_mergetool(&p2, cx)),
                                ),
                            )
                        })
                        .child(
                            Button::new(SharedString::from(format!("conflict-resolve:{path}")))
                                .xsmall()
                                .outline()
                                .label(tr!("conflicts.resolve"))
                                .disabled(busy)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.mark_resolved(p3.clone(), window, cx)
                                })),
                        )
                        .into_any_element()
                }))
                .into_any_element(),
        )
    }

    /// Opens a file in conflict with the system's app for it.
    fn open_conflict(&self, path: &str, cx: &mut Context<Self>) {
        if let Some(s) = &self.session {
            cx.open_with_system(&s.repo().root().join(path));
        }
    }

    /// `git mergetool --no-prompt` on one file. It has its own window and
    /// git marks the file resolved when the tool says so; the watcher sees
    /// it.
    fn open_mergetool(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(s) = &self.session else { return };
        let repo = s.repo();
        let cmd = ramal_git::mergetool_command(repo.git(), repo.root(), path);
        if let Err(e) = repo.git().spawn(cmd) {
            self.action_error = Some(ActionError {
                command: format!("git mergetool --no-prompt -- {path}"),
                output: e.to_string(),
                cancelled: false,
            });
            cx.notify();
        }
    }

    /// `git add`, after asking if the file still has conflict markers
    /// (story 34).
    fn mark_resolved(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = &self.session else { return };
        let markers = std::fs::read(s.repo().root().join(&path))
            .is_ok_and(|bytes| has_conflict_markers(&bytes));
        if markers {
            self.open_dialog(Ask::MarkResolved { path }, window, cx);
        } else {
            self.run(Action::MarkResolved { path }, cx);
        }
    }
}

/// "Merge de origin/main en main", "Cherry-pick de a1b2c3d"…
fn operation_title(op: &Operation) -> SharedString {
    let subject = op.subject.as_deref();
    match (op.kind, subject, op.target.as_deref()) {
        (OperationKind::Merge, Some(s), Some(t)) => {
            tr!("operation.merge", source = s, target = t)
        }
        (OperationKind::Merge, Some(s), None) => tr!("operation.merge_source", source = s),
        (OperationKind::Merge, None, _) => tr!("operation.merge_unknown"),
        (OperationKind::CherryPick, Some(c), _) => tr!("operation.cherry_pick", commit = c),
        (OperationKind::CherryPick, None, _) => tr!("operation.cherry_pick_unknown"),
        (OperationKind::Revert, Some(c), _) => tr!("operation.revert", commit = c),
        (OperationKind::Revert, None, _) => tr!("operation.revert_unknown"),
    }
}

/// "Hay un merge en curso": why a write waits (story 35).
pub(super) fn blocked_reason(kind: OperationKind) -> SharedString {
    match kind {
        OperationKind::Merge => tr!("operation.blocked.merge"),
        OperationKind::CherryPick => tr!("operation.blocked.cherry_pick"),
        OperationKind::Revert => tr!("operation.blocked.revert"),
    }
}

/// What Abort discards, to confirm it.
pub(super) fn abort_question(kind: OperationKind) -> SharedString {
    match kind {
        OperationKind::Merge => tr!("operation.abort_ask.merge"),
        OperationKind::CherryPick => tr!("operation.abort_ask.cherry_pick"),
        OperationKind::Revert => tr!("operation.abort_ask.revert"),
    }
}

/// A menu entry that waits for the operation in progress: disabled, with
/// the reason in its tooltip.
pub(super) fn blocked_item(label: SharedString, kind: OperationKind) -> PopupMenuItem {
    let reason = blocked_reason(kind);
    let id = SharedString::from(format!("blocked:{label}"));
    let text = label.clone();
    PopupMenuItem::element(move |_, _| {
        let reason = reason.clone();
        div()
            .id(id.clone())
            .child(text.clone())
            .tooltip(move |window, cx| Tooltip::new(reason.clone()).build(window, cx))
    })
    .accessibility_label(label)
    .disabled(true)
}
