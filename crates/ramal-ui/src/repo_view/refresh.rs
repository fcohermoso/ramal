//! Refreshing after changes made outside Ramal (#13, PRD stories 45-48).

use ramal_core::watch::{Change, RepoWatcher};
use ramal_core::{Anchor, History, HistoryConfig, RepoSession};
use ramal_git::{ObjectId, Repo};

use super::detail::{Loaded, Target};
use super::*;
use crate::i18n::error_text;

/// What a hidden tab owes once it is shown again.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Pending {
    refs: bool,
    tree: bool,
}

pub(super) struct Reload {
    anchor: Anchor,
    /// Rows to wait for before the new history replaces the old one.
    keep: usize,
    offset_in_item: Pixels,
}

impl RepoView {
    /// Starts loading the history with `config`; the previous load, if
    /// any, is discarded.
    pub(super) fn load(&mut self, config: HistoryConfig, cx: &mut Context<Self>) {
        let Some(session) = &mut self.session else {
            return;
        };
        let (tx, rx) = async_channel::unbounded();
        self.generation = session.load_history(config, move |e| {
            let _ = tx.send_blocking(e);
        });
        self.loads += 1;
        self._tasks.push(cx.spawn(async move |this, cx| {
            while let Ok(e) = rx.recv().await {
                if this.update(cx, |v, cx| v.apply(e, cx)).is_err() {
                    break;
                }
            }
        }));
        let repo = session.repo().clone();
        let fingerprint = cx.background_spawn(async move {
            let f = repo.fingerprint().ok();
            // The counters of Pull and Push are read again with each load.
            let sync = repo.sync_state().ok();
            (f, repo.remotes().ok(), sync)
        });
        self._tasks.push(cx.spawn(async move |this, cx| {
            let (f, remotes, sync) = fingerprint.await;
            let _ = this.update(cx, |v, cx| {
                v.fingerprint = f;
                if let Some(remotes) = remotes {
                    v.forget_gone_remotes(&remotes, cx);
                    v.remotes = remotes;
                }
                v.sync = sync;
                cx.notify();
            });
        }));
    }

    pub(super) fn watch(&mut self, repo: &Repo, cx: &mut Context<Self>) {
        let (tx, rx) = async_channel::unbounded();
        // Without a watcher the Refresh button and the focus check remain.
        let Ok(w) = RepoWatcher::start(repo, move |c| {
            let _ = tx.send_blocking(c);
        }) else {
            return;
        };
        self.watcher = Some(w);
        self._tasks.push(cx.spawn(async move |this, cx| {
            while let Ok(c) = rx.recv().await {
                if this.update(cx, |v, cx| v.changed(c, cx)).is_err() {
                    break;
                }
            }
        }));
    }

    pub(super) fn changed(&mut self, change: Change, cx: &mut Context<Self>) {
        match (change, self.active) {
            (Change::Refs, true) => self.refresh(cx),
            (Change::WorkTree, true) => self.recount(cx),
            (Change::Refs, false) => {
                if !self.pending.refs {
                    self.pending.refs = true;
                    cx.emit(RepoViewEvent::Pending(true));
                }
            }
            (Change::WorkTree, false) => self.pending.tree = true,
            // The shared file is read at once, shown or not: it is small,
            // and a hidden tab still says it in its menus (PRD 04, story
            // 28). It is a file of the working tree too.
            (Change::RepoConfig, active) => {
                self.reload_shared(cx);
                if active {
                    self.recount(cx);
                } else {
                    self.pending.tree = true;
                }
            }
        }
    }

    /// Reloads the history as far as it was loaded, keeping the view on
    /// the same commits, and recounts the uncommitted changes (stories 45
    /// and 47).
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.reload(false, cx);
    }

    /// Loads again. With `selection`, what loads changed (PRD 02, story
    /// 26): the view goes back to the selected commit, or to HEAD, or to
    /// the top; otherwise to the commits it showed.
    pub(super) fn reload(&mut self, selection: bool, cx: &mut Context<Self>) {
        if self.session.is_none() {
            return;
        }
        // The watcher is silent while an action of Ramal runs, and a pull
        // may bring a new shared file (PRD 04, story 28).
        self.reload_shared(cx);
        if self.pending.refs {
            cx.emit(RepoViewEvent::Pending(false));
        }
        self.pending = Pending::default();
        let config = match &self.history {
            Some(h) => {
                let top = self.list.logical_scroll_top();
                let top_row = self.scroll_top_row();
                let rows = (f32::from(self.list.viewport_bounds().size.height) / ROW_HEIGHT).ceil()
                    as usize
                    + 1;
                let open_row = match self.selected_target() {
                    Some(Target::Commit { row, .. }) => Some(row),
                    _ => None,
                };
                // A refresh during a refresh keeps the first anchor: the
                // screen still shows the history it was taken from.
                if self.reload.is_none() {
                    self.reload = Some(Reload {
                        anchor: if selection {
                            Anchor::selection(h, top_row..top_row + rows, open_row)
                        } else {
                            Anchor::capture(h, top_row..top_row + rows, open_row)
                        },
                        keep: h.len(),
                        offset_in_item: top.offset_in_item,
                    });
                }
                self.config.history.clone().keeping(h.len())
            }
            None => {
                self.error = None;
                self.config.history.clone()
            }
        };
        self.load(config, cx);
        self.recount(cx);
    }

    /// Compares the fingerprint of the refs and refreshes if it changed:
    /// for events the watcher missed, when the window gets the focus back
    /// (story 48). The uncommitted changes are recounted anyway.
    pub fn check_for_changes(&mut self, cx: &mut Context<Self>) {
        let (Some(session), Some(before)) = (&self.session, self.fingerprint.clone()) else {
            return;
        };
        let repo = session.repo().clone();
        let now = cx.background_spawn(async move { repo.fingerprint() });
        self._tasks.push(cx.spawn(async move |this, cx| {
            let changed = now.await.map_or(true, |f| f != before);
            let _ = this.update(cx, |v, cx| {
                if changed {
                    v.refresh(cx);
                } else {
                    v.recount(cx);
                }
            });
        }));
    }

    /// Whether this is the tab on screen. A tab that comes back pays
    /// what it owes, or checks the fingerprint if it owes nothing.
    pub fn set_active(&mut self, active: bool, cx: &mut Context<Self>) {
        if self.active == active {
            return;
        }
        self.active = active;
        if !active {
            return;
        }
        match self.pending {
            Pending { refs: true, .. } => self.refresh(cx),
            Pending { tree: true, .. } => {
                self.pending.tree = false;
                self.recount(cx);
            }
            _ => self.check_for_changes(cx),
        }
    }

    /// A hidden tab with changes to show (story 48).
    pub fn is_pending(&self) -> bool {
        self.pending.refs
    }

    /// History loads started, the first one included.
    pub fn loads(&self) -> usize {
        self.loads
    }

    /// The commit row at the top of the view.
    pub fn scroll_top_row(&self) -> usize {
        self.list
            .logical_scroll_top()
            .item_ix
            .saturating_sub(self.list_items.0)
    }

    pub fn scroll_to_row(&mut self, row: usize, cx: &mut Context<Self>) {
        self.list.scroll_to(ListOffset {
            item_ix: row + self.list_items.0,
            offset_in_item: px(0.),
        });
        cx.notify();
    }

    pub fn commit_id(&self, row: usize) -> Option<ObjectId> {
        let h = self.history.as_ref()?;
        (row < h.len()).then(|| h.hash(row))
    }

    /// Counts the uncommitted changes again (story 46), reads the operation
    /// in progress and its conflicts (PRD 01, story 31), and the files of
    /// their detail if it is open.
    pub(super) fn recount(&mut self, cx: &mut Context<Self>) {
        let Some(session) = &self.session else { return };
        // The operation in progress is read even with the row hidden.
        let probe = RepoSession::new(session.repo().clone());
        let status = cx.background_spawn(async move {
            let state = probe.worktree_state()?;
            let tool = if state.conflicts.is_empty() {
                None
            } else {
                probe.repo().merge_tool().ok().flatten()
            };
            Ok::<_, ramal_git::GitError>((state, tool))
        });
        self._tasks.push(cx.spawn(async move |this, cx| {
            let read = status.await.ok();
            let _ = this.update(cx, |v, cx| {
                let n = read.as_ref().map(|(s, _)| s.uncommitted);
                if let Some((state, tool)) = read {
                    v.set_worktree(state, tool);
                }
                // Hidden from the preferences meanwhile.
                v.uncommitted = n.filter(|_| v.config.show_uncommitted);
                v.sync_list();
                cx.notify();
            });
        }));
        let open_uncommitted = self
            .open
            .as_ref()
            .is_some_and(|o| o.target == Target::Uncommitted && o.tree.is_some());
        if let (true, Some(reader)) = (open_uncommitted, self.details.clone()) {
            let read = cx.background_spawn(async move { reader.uncommitted() });
            self._tasks.push(cx.spawn(async move |this, cx| {
                let loaded = match read.await {
                    Ok(f) => Loaded::Uncommitted(Arc::new(f)),
                    Err(e) => Loaded::Failed(error_text(&e)),
                };
                let _ = this.update(cx, |v, cx| {
                    if let Some(o) = v.open.as_mut().filter(|o| o.target == Target::Uncommitted) {
                        o.set_loaded(loaded);
                        cx.notify();
                    }
                });
            }));
        }
        // A comparison with the uncommitted changes follows them (PRD 02,
        // story 37).
        self.recompare_uncommitted(cx);
    }

    /// A snapshot of a refresh: once it has as many rows as before, it
    /// replaces the old history and the view goes back to its commits.
    pub(super) fn reloaded(&mut self, h: History, cx: &mut Context<Self>) {
        let Some(r) = &self.reload else { return };
        if h.len() < r.keep && !h.is_complete() {
            return;
        }
        let Some(r) = self.reload.take() else { return };
        let place = r.anchor.resolve(&h);
        self.history = Some(h);
        let offset = usize::from(self.uncommitted_row());
        let commits = self.history_len();
        self.list.reset(offset + commits);
        self.list_items = (offset, commits);
        self.list.scroll_to(ListOffset {
            item_ix: offset + place.top_row,
            offset_in_item: r.offset_in_item,
        });
        if let Some(Target::Commit { id, .. }) = self.open.as_ref().map(|o| o.target) {
            match place.open_row {
                Some(row) => {
                    if let Some(o) = &mut self.open {
                        o.target = Target::Commit { row, id };
                    }
                }
                None => self.open = None,
            }
        }
        if self.open.is_none() {
            self.compare = None;
        }
        self.refind_compare();
        // A row selected without its detail stays, by its hash (PRD 02,
        // story 7).
        if let Some(Target::Commit { id, .. }) = self.picked {
            self.picked = self
                .history
                .as_ref()
                .and_then(|h| h.find(&id))
                .map(|row| Target::Commit { row, id });
        }
        cx.notify();
    }
}
