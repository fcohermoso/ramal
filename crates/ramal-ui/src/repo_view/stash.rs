//! Stashes in the graph (PRD 01, stories 36-42): their label, their menu,
//! the summary of their detail and the shortcuts that go from one to the
//! next.

use std::rc::Rc;

use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use ramal_core::CommitDetail;
use ramal_git::{OperationKind, Stash};

use super::actions::Ask;
use super::detail::Target;
use super::*;
use crate::i18n::tr;

/// What the stash menu needs of a row.
#[derive(Clone)]
pub(super) struct MenuStash {
    /// `stash@{n}`.
    pub name: String,
    pub hash: String,
}

type MenuAction = Rc<dyn Fn(&mut RepoView, &mut Window, &mut Context<RepoView>)>;

impl RepoView {
    /// The menu of a stash row (story 40). Apply, Pop and the new branch
    /// wait for the operation in progress (story 35); Drop doesn't.
    pub(super) fn stash_menu(
        menu: PopupMenu,
        s: &MenuStash,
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
        let ask = |label: SharedString, make: fn(String) -> Ask| {
            let name = s.name.clone();
            item(
                label,
                busy,
                Rc::new(move |v, w, cx| v.open_dialog(make(name.clone()), w, cx)),
            )
        };
        let guarded = |label: SharedString, make: fn(String) -> Ask| match blocked {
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
        menu.item(guarded(tr!("menu.stash.apply"), |stash| Ask::StashApply {
            stash,
            pop: false,
        }))
        .item(guarded(tr!("menu.stash.create_branch"), |stash| {
            Ask::StashBranch { stash }
        }))
        .item(guarded(tr!("menu.stash.pop"), |stash| Ask::StashApply {
            stash,
            pop: true,
        }))
        .item(ask(tr!("menu.stash.drop"), |stash| Ask::StashDrop {
            stash,
        }))
        .separator()
        .item(copy(tr!("menu.stash.copy_name"), s.name.clone()))
        .item(copy(tr!("menu.stash.copy_hash"), s.hash.clone()))
    }

    /// The `stash@{n}` label of a stash row.
    pub(super) fn render_stash_label(&self, n: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let name = Stash::name(n);
        div()
            .id(SharedString::from(format!("stash:{name}")))
            .test_support()
            .flex_none()
            .px_1()
            .rounded_sm()
            .border_1()
            .border_color(theme.info)
            .text_xs()
            .child(name)
            .into_any_element()
    }

    /// Selects the next stash below the open detail (or the first one),
    /// or the previous one above it (or the last one), among the loaded
    /// rows, and scrolls to it (story 42).
    pub fn go_to_stash(&mut self, next: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(h) = &self.history else { return };
        let rows: Vec<usize> = h.stash_rows().collect();
        let current = match self.open.as_ref().map(|o| o.target) {
            Some(Target::Commit { row, .. }) => Some(row),
            _ => None,
        };
        let row = if next {
            let after = current.and_then(|c| rows.iter().find(|&&r| r > c));
            after.or(rows.first())
        } else {
            let before = current.and_then(|c| rows.iter().rev().find(|&&r| r < c));
            before.or(rows.last())
        };
        let Some(&row) = row else { return };
        let target = Target::Commit {
            row,
            id: h.hash(row),
        };
        if self.open.as_ref().is_none_or(|o| o.target != target) {
            self.toggle_detail(target, window, cx);
        }
        if !self.config.centre_detail
            && let Some(ix) = self.item_of(target)
        {
            self.list.scroll_to_reveal_item(ix);
        }
        cx.notify();
    }

    /// The `n` of the stash whose detail is open, if it is one.
    pub(super) fn open_stash(&self) -> Option<usize> {
        match self.open.as_ref()?.target {
            Target::Commit { row, .. } => self.history.as_ref()?.stash(row),
            Target::Uncommitted => None,
        }
    }

    /// The summary of a stash (story 39): its name, message, date and a
    /// link to its base.
    pub(super) fn render_stash_summary(
        &self,
        d: &CommitDetail,
        n: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let s = &d.summary;
        let field = |label: SharedString, value: AnyElement| {
            h_flex()
                .gap_2()
                .items_start()
                .child(
                    div()
                        .flex_none()
                        .w(px(80.))
                        .text_color(theme.muted_foreground)
                        .child(label),
                )
                .child(div().min_w_0().child(value))
        };
        let base = s.parents.first().copied();
        let base_row = base.and_then(|b| self.history.as_ref()?.find(&b));
        let base_text = match (base, base_row) {
            (Some(b), Some(row)) => {
                let subject = self
                    .history
                    .as_ref()
                    .map(|h| h.subject(row).to_string())
                    .unwrap_or_default();
                format!("{}  {subject}", &b.to_string()[..10])
            }
            (Some(b), None) => format!("{} ({})", &b.to_string()[..10], tr!("detail.not_loaded")),
            (None, _) => String::new(),
        };
        let base_link = div()
            .id("detail-stash-base")
            .test_support()
            .child(base_text)
            .when_some(base.zip(base_row), |d, (id, row)| {
                d.cursor_pointer()
                    .text_color(theme.link)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let target = Target::Commit { row, id };
                        this.toggle_detail(target, window, cx);
                        if let Some(ix) = this.item_of(target) {
                            this.list.scroll_to_reveal_item(ix);
                        }
                    }))
            });
        v_flex()
            .gap_1()
            .child(field(
                tr!("detail.stash"),
                div().child(Stash::name(n)).into_any_element(),
            ))
            .child(field(
                tr!("detail.commit"),
                gpui_kit::base::SelectableText::new("detail-hash", s.hash.to_string())
                    .into_any_element(),
            ))
            .child(field(tr!("detail.base"), base_link.into_any_element()))
            .child(field(
                tr!("detail.date"),
                div()
                    .child(crate::labels::format_date(
                        s.author_time,
                        &self.tz,
                        DateFormat::DateTime,
                        s.author_time,
                    ))
                    .into_any_element(),
            ))
            .child(
                div()
                    .id("detail-message")
                    .test_support()
                    .pt_2()
                    .mt_1()
                    .border_t_1()
                    .border_color(theme.border)
                    .child(gpui_kit::base::SelectableText::new(
                        "detail-message-text",
                        s.message.clone(),
                    )),
            )
            .into_any_element()
    }
}
