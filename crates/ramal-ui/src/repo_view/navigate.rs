//! Moving the selection from the detail (PRD 02, stories 33 and 34): the
//! next or previous row, children and parents, and a commit that is not
//! loaded yet, which loads until it shows. Also what the presentation needs
//! of the history: what HEAD reaches, to dim the rest (story 28), and the
//! tooltip of a vertex (story 29).

use std::rc::Rc;

use ramal_core::lineage::Lineage as _;
use ramal_core::message::shown_text;
use ramal_git::ObjectId;

use super::detail::{Loaded, Target};
use super::*;

/// What HEAD reaches among the loaded rows, and of which history.
pub(super) struct Ancestry {
    /// Generation, rows and HEAD's row it was worked out for.
    key: (u64, usize, Option<usize>),
    reached: Rc<Vec<bool>>,
}

impl RepoView {
    /// The detail goes in a panel under the graph (story 31).
    pub(super) fn bottom(&self) -> bool {
        self.config.presentation.detail == DetailPosition::Bottom
    }

    /// Selects `target` and shows its detail: in the list, centred if the
    /// preferences say so and `centre`; else only scrolled into view.
    pub(super) fn select_row(&mut self, target: Target, centre: bool, cx: &mut Context<Self>) {
        // Another row leaves the comparison (PRD 02, story 36).
        if self.open.as_ref().is_some_and(|o| o.target != target) {
            self.compare = None;
        }
        // The row with its detail is the one selected now.
        self.picked = None;
        // Showing the detail selects its row for the commands (PRD 02, story 10).
        if let Some(s) = self.selection_of(target) {
            self.selection = Some(s);
        }
        if self.open.as_ref().is_some_and(|o| o.target == target) {
            self.reveal(target);
            return;
        }
        let Some(reader) = self.details.clone() else {
            return;
        };
        let previous = self.open.replace(detail::OpenDetail::new(target));
        if let Some(ix) = previous.and_then(|p| self.item_of(p.target)) {
            self.list.remeasure_items(ix..ix + 1);
        }
        if let Some(ix) = self.item_of(target) {
            self.list.remeasure_items(ix..ix + 1);
            if centre && self.config.centre_detail && !self.bottom() {
                let viewport = f32::from(self.list.viewport_bounds().size.height);
                let top = centre_top(ix, ROW_HEIGHT + self.detail_px(), viewport, ROW_HEIGHT);
                self.list.scroll_to(ListOffset {
                    item_ix: top,
                    offset_in_item: px(0.),
                });
            } else {
                self.list.scroll_to_reveal_item(ix);
            }
        }
        let stash = match target {
            Target::Commit { row, .. } => self.history.as_ref().and_then(|h| h.stash(row)),
            Target::Uncommitted => None,
        };
        let read = cx.background_spawn(async move {
            match target {
                Target::Uncommitted => reader
                    .uncommitted()
                    .map(|f| Loaded::Uncommitted(Arc::new(f))),
                Target::Commit { id, .. } if stash.is_some() => {
                    reader.stash(id).map(Loaded::Commit)
                }
                Target::Commit { id, .. } => reader.commit(id).map(Loaded::Commit),
            }
        });
        self._tasks.push(cx.spawn(async move |this, cx| {
            let loaded = read
                .await
                .unwrap_or_else(|e| Loaded::Failed(error_text(&e)));
            let _ = this.update(cx, |v, cx| {
                if let Some(open) = v.open.as_mut().filter(|o| o.target == target) {
                    open.set_loaded(loaded);
                    v.build_message(cx);
                    // Opening a commit under review is activity (PRD 03).
                    v.touch_review(cx);
                    cx.notify();
                }
            });
        }));
        self.load_signature(cx);
        cx.notify();
    }

    fn reveal(&self, target: Target) {
        if let Some(ix) = self.item_of(target) {
            self.list.scroll_to_reveal_item(ix);
        }
    }

    /// The target of list item `ix`.
    fn target_of(&self, ix: usize) -> Option<Target> {
        let (offset, commits) = self.list_items;
        match ix.checked_sub(offset) {
            None => Some(Target::Uncommitted),
            Some(row) if row < commits => Some(Target::Commit {
                row,
                id: self.history.as_ref()?.hash(row),
            }),
            Some(_) => None,
        }
    }

    /// ↑ or ↓: the row above or below, with its detail (story 34).
    pub(super) fn step(&mut self, down: bool, cx: &mut Context<Self>) {
        let Some(ix) = self.open.as_ref().and_then(|o| self.item_of(o.target)) else {
            return;
        };
        let next = if down {
            ix.checked_add(1)
        } else {
            ix.checked_sub(1)
        };
        if let Some(target) = next.and_then(|ix| self.target_of(ix)) {
            self.select_row(target, false, cx);
        }
    }

    /// Ctrl+↑ (`main`) or Ctrl+Shift+↑: a child of the selected commit. Up
    /// from HEAD, the uncommitted changes are its child.
    pub(super) fn go_to_child(&mut self, main: bool, cx: &mut Context<Self>) {
        let Some(h) = &self.history else { return };
        let Some(Target::Commit { row, .. }) = self.open.as_ref().map(|o| o.target) else {
            return;
        };
        let child = if main {
            h.main_child(row)
        } else {
            h.other_child(row)
        };
        let target = match child {
            Some(c) => Target::Commit {
                row: c,
                id: h.hash(c),
            },
            None if main && h.head_row() == Some(row) && self.list_items.0 == 1 => {
                Target::Uncommitted
            }
            None => return,
        };
        self.select_row(target, false, cx);
    }

    /// Ctrl+↓ (`n` 0) or Ctrl+Shift+↓ (`n` 1): the first or second parent
    /// of the selected commit, loading until it shows. From the uncommitted
    /// changes, HEAD.
    pub(super) fn go_to_parent(&mut self, n: usize, cx: &mut Context<Self>) {
        let Some(open) = &self.open else { return };
        let Some(h) = &self.history else { return };
        let id = match open.target {
            Target::Uncommitted if n == 0 => h.refs().head,
            Target::Uncommitted => None,
            Target::Commit { row, .. } => {
                // A stash only goes to its base; in first parent mode the
                // other parents are not in the graph.
                let shown = h.parents(row).count();
                if n > 0 && (h.stash(row).is_some() || shown <= n) {
                    return;
                }
                match h.parents(row).nth(n) {
                    Some(ParentRef::Loaded(p)) => Some(h.hash(p as usize)),
                    // Its hash is in the detail, once read.
                    _ => match &open.loaded {
                        Loaded::Commit(d) => d.summary.parents.get(n).copied(),
                        _ => None,
                    },
                }
            }
        };
        if let Some(id) = id {
            self.go_to_commit(id, cx);
        }
    }

    /// Selects commit `id` with its detail; if it is not loaded yet, loads
    /// until it shows (story 33). A commit the history does not have is
    /// given up once it is all loaded.
    pub(super) fn go_to_commit(&mut self, id: ObjectId, cx: &mut Context<Self>) {
        self.seek = Some(id);
        self.continue_seek(cx);
    }

    /// After each snapshot: the commit sought, if it has come.
    pub(super) fn continue_seek(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.seek else { return };
        let Some(h) = &self.history else { return };
        if let Some(row) = h.find(&id) {
            self.seek = None;
            self.select_row(Target::Commit { row, id }, false, cx);
        } else if h.is_complete() {
            self.seek = None;
        } else if let Some(s) = &self.session {
            s.load_more();
        }
    }

    /// Works out again what HEAD reaches, if the history or HEAD changed
    /// and the preferences dim the rest.
    pub(super) fn sync_ancestry(&mut self) {
        if !self.config.presentation.dim_not_head {
            self.ancestry = None;
            return;
        }
        let Some(h) = &self.history else { return };
        let key = (h.generation(), h.len(), h.head_row());
        if self.ancestry.as_ref().is_some_and(|a| a.key == key) {
            return;
        }
        self.ancestry = Some(Ancestry {
            key,
            reached: Rc::new(h.head_ancestry()),
        });
    }

    /// Whether row `r` shows at half opacity (story 28): never the one
    /// selected nor the current match of the finder (`selected` for both);
    /// with HEAD not loaded, nothing is known to lack it.
    pub(super) fn dimmed(&self, h: &History, r: usize, selected: bool) -> bool {
        if selected {
            return false;
        }
        let p = self.config.presentation;
        let merge = p.dim_merges && h.parent_count(r) > 1;
        let unreached = p.dim_not_head
            && h.head_row().is_some()
            && self
                .ancestry
                .as_ref()
                .is_some_and(|a| !a.reached.get(r).copied().unwrap_or(true));
        merge || unreached
    }

    /// What the tooltip of the vertex of row `r` says (story 29): a commit
    /// with its subject, author, date, hash and refs; a stash with its
    /// message and its base.
    pub(super) fn vertex_text(&self, h: &History, r: usize, labels: &[RefLabel]) -> String {
        let subject = shown_text(h.subject(r), self.message_format());
        let hash = h.hash(r).to_string();
        if h.stash(r).is_some() {
            let base = match h.parents(r).next() {
                Some(ParentRef::Loaded(p)) => {
                    let p = p as usize;
                    let subject = shown_text(h.subject(p), self.message_format());
                    format!("{}  {subject}", &h.hash(p).to_string()[..8])
                }
                _ => tr!("detail.not_loaded").to_string(),
            };
            return format!("{subject}\n{}", tr!("detail.vertex_base", commit = base));
        }
        let (name, email) = h.author(r);
        let secs = match self.config.date_type {
            DateType::Author => h.author_time(r),
            DateType::Commit => h.commit_time(r),
        };
        let date = format_date(secs, &self.tz, DateFormat::DateTime, secs);
        let mut text = format!("{subject}\n{name} <{email}>\n{date}\n{}", &hash[..8]);
        if !labels.is_empty() {
            let refs: Vec<String> = labels.iter().map(RefLabel::shown).collect();
            text.push('\n');
            text.push_str(&refs.join(", "));
        }
        text
    }

    /// The panel under the graph with the detail of the selected row
    /// (story 31), and the handle on its top edge.
    pub(super) fn render_bottom(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let focused = self.resize_focused;
        let handle = div()
            .id("detail-bottom-resize")
            .test_support()
            .track_focus(&self.resize_focus)
            .flex_none()
            .w_full()
            .h(px(RESIZE_HANDLE))
            .cursor_row_resize()
            .border_t_1()
            .border_color(if focused { theme.ring } else { theme.border })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    window.focus(&this.resize_focus, cx);
                    this.drag = Some(Drag::Panel {
                        last_y: e.position.y,
                    });
                    cx.stop_propagation();
                }),
            )
            // The edge is on top: ↑ makes the panel taller.
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                if let Some(down) = super::arrow(e) {
                    this.nudge_detail(!down, cx);
                    cx.stop_propagation();
                }
            }))
            .on_action(
                cx.listener(|this, _: &crate::commands::SelectPreviousRow, _, cx| {
                    this.nudge_detail(true, cx);
                }),
            )
            .on_action(
                cx.listener(|this, _: &crate::commands::SelectNextRow, _, cx| {
                    this.nudge_detail(false, cx);
                }),
            );
        let body = if self.open.is_some() {
            self.render_detail(cx)
        } else {
            div()
                .id("detail-none")
                .test_support()
                .h(px(self.detail_px()))
                .w_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(theme.secondary)
                .text_sm()
                .text_color(theme.muted_foreground)
                .child(tr!("detail.select_commit"))
                .into_any_element()
        };
        v_flex()
            .id("detail-bottom")
            .test_support()
            .flex_none()
            .w_full()
            .child(handle)
            .child(body)
            .into_any_element()
    }
}

impl RepoView {
    /// Whether row `row` shows at half opacity now (PRD 02, story 28), as
    /// last drawn.
    pub fn row_dimmed(&self, row: usize) -> bool {
        let Some(h) = &self.history else {
            return false;
        };
        if row >= h.len() {
            return false;
        }
        let selected =
            matches!(self.selected_target(), Some(Target::Commit { row: r, .. }) if r == row);
        let (_, current) = self.finder.row_state(h, row);
        self.dimmed(h, row, selected || current)
    }
}
