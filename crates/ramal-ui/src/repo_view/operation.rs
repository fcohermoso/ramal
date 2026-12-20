//! The operation in progress (PRD 01, stories 31-35, #59; PRD 02, stories
//! 49-53): a fixed amber strip under the tab bar, apart from the strip of
//! the action that runs, while git waits in the middle of a merge,
//! cherry-pick, revert, rebase, `git am`, squash or cherry-pick without
//! commit; the group "In conflict" of the uncommitted changes; and the
//! writes that wait until it ends. Everything comes from git's own files.

use gpui_kit::base::Disableable as _;

use ramal_core::WorktreeState;
use ramal_core::rebase_todo;
use ramal_git::{Action, ActionError, Operation, OperationKind, Reword, has_conflict_markers};

use super::actions::Ask;
use super::*;
use crate::commands::{self, Availability, Command};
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
        let n = self.op.conflicts.len();
        let kind = op.kind;
        let abort_only = op.abort_only;
        let count = if abort_only {
            // A sequence of `cherry-pick -n` started outside (PRD 02,
            // story 53): git cannot go on with it here.
            tr!("operation.finish_in_terminal").to_string()
        } else if n == 0 {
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
                // "Rebase de main sobre origin/main · 3 de 7".
                .children(op.step.map(|s| {
                    div().id("operation-step").test_support().child(format!(
                        "· {}",
                        tr!("operation.step", current = s.current, total = s.total)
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
                .when(!abort_only, |d| {
                    d.child(
                        self.command_button("operation-continue", Command::ContinueOperation, cx)
                            .primary(),
                    )
                })
                .when(op.reword.is_some(), |d| {
                    d.child(
                        self.command_button(
                            "operation-continue-message",
                            Command::ContinueWithMessage,
                            cx,
                        )
                        .outline(),
                    )
                })
                .when(kind.can_skip() && !abort_only, |d| {
                    d.child(
                        self.command_button("operation-skip", Command::SkipOperation, cx)
                            .outline(),
                    )
                })
                .child(
                    self.command_button("operation-abort", Command::AbortOperation, cx)
                        .ghost(),
                )
                .into_any_element(),
        )
    }

    /// The button of a command of the bar: off when the table says it
    /// cannot run, with the reason in its tooltip when it waits.
    fn command_button(&self, id: &'static str, command: Command, cx: &mut Context<Self>) -> Button {
        let availability = commands::availability(command, &self.command_facts());
        Button::new(id)
            .small()
            .label(command.label())
            .disabled(availability != Availability::Available)
            .when_some(
                match availability {
                    Availability::Blocked(b) => Some(b.reason()),
                    _ => None,
                },
                |b, reason| b.tooltip(reason),
            )
            .on_click(cx.listener(move |this, _, window, cx| this.command(command, window, cx)))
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

impl RepoView {
    /// "Continue with another message…" (PRD 02, story 51): reads the
    /// message git proposes, in the background, and asks for the new one.
    pub(super) fn continue_with_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(s), Some(op)) = (&self.session, self.op.operation.clone()) else {
            return;
        };
        let repo = s.repo().clone();
        let read = cx.background_spawn(async move {
            let message = repo.proposed_message(&op);
            (op, message)
        });
        self._tasks.push(cx.spawn_in(window, async move |this, cx| {
            let (operation, message) = read.await;
            let _ = this.update_in(cx, |v, window, cx| match message {
                Ok(message) => {
                    v.open_dialog(Ask::ContinueMessage { operation, message }, window, cx)
                }
                Err(e) => {
                    v.action_error = Some(ActionError {
                        command: "git log -1 --format=%B".into(),
                        output: e.to_string(),
                        cancelled: false,
                    });
                    cx.notify();
                }
            });
        }));
    }

    /// The writes that go on with `op` with `message` (story 51): the
    /// message goes to a file in the git dir, which `ramal --rebase-todo
    /// --message` copies when git asks for it. A rebase stopped by `edit`
    /// with nothing staged amends first; a sequence of picks or reverts
    /// goes on after its commit.
    pub(super) fn reword_actions(
        &self,
        op: &Operation,
        message: &str,
    ) -> Result<Vec<Action>, ActionError> {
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
            .write_message(message)
            .map_err(|e| fail("RAMAL_EDITMSG", e.to_string()))?;
        let file = file.to_string_lossy().into_owned();
        let kind = op.kind;
        Ok(match op.reword {
            Some(Reword::Amend) => vec![Action::AmendMessage { file }, Action::Continue { kind }],
            _ => {
                let exe = std::env::current_exe().map_err(|e| fail("ramal", e.to_string()))?;
                let editor = ramal_git::editor_command(
                    &exe,
                    &[rebase_todo::FLAG, rebase_todo::MESSAGE, &file],
                );
                let mut actions = vec![Action::ContinueEdited { kind, editor }];
                let sequence = matches!(kind, OperationKind::CherryPick | OperationKind::Revert)
                    && op.step.is_some();
                if sequence {
                    actions.push(Action::Continue { kind });
                }
                actions
            }
        })
    }
}

/// "Merge de origin/main en main", "Rebase de main sobre origin/main",
/// "Parado para editar «asunto»"…
fn operation_title(op: &Operation) -> SharedString {
    if let Some(subject) = &op.editing {
        return tr!("operation.editing", subject = subject);
    }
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
        (OperationKind::Rebase, Some(b), Some(o)) => tr!("operation.rebase", branch = b, onto = o),
        (OperationKind::Rebase, None, Some(o)) => tr!("operation.rebase_detached", onto = o),
        (OperationKind::Rebase, _, None) => tr!("operation.rebase_unknown"),
        (OperationKind::Am, _, _) => tr!("operation.am"),
        // The first line of the message Ramal wrote: "Squash de topic en
        // main" (story 52).
        (OperationKind::Squash, Some(s), _) => SharedString::from(s.to_string()),
        (OperationKind::Squash, None, _) => tr!("operation.squash_unknown"),
        (OperationKind::CherryPickNoCommit, Some(s), _) => {
            tr!("operation.cherry_pick_no_commit", subject = s)
        }
        (OperationKind::CherryPickNoCommit, None, _) => {
            tr!("operation.cherry_pick_no_commit_unknown")
        }
    }
}

/// What Abort discards, to confirm it.
pub(super) fn abort_question(kind: OperationKind) -> SharedString {
    match kind {
        OperationKind::Merge => tr!("operation.abort_ask.merge"),
        OperationKind::CherryPick => tr!("operation.abort_ask.cherry_pick"),
        OperationKind::Revert => tr!("operation.abort_ask.revert"),
        OperationKind::Rebase => tr!("operation.abort_ask.rebase"),
        OperationKind::Am => tr!("operation.abort_ask.am"),
        // `reset --merge` drops the whole index (research #82).
        OperationKind::Squash => tr!("operation.abort_ask.squash"),
        OperationKind::CherryPickNoCommit => tr!("operation.abort_ask.cherry_pick_no_commit"),
    }
}
