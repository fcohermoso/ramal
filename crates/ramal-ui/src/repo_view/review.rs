//! The code review in the detail of a commit or a stash and in a
//! comparison (PRD 03, stories 1-6, 8, 9 and 16; ADR 0007). The tab owns
//! the reviews of its repo; each change emits [`RepoViewEvent::Reviews`]
//! and the workspace writes them to `state.json`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::{Notification, NotificationType};
use ramal_core::review::{self, Review, ReviewId, review_path};
use ramal_git::ChangedFile;

use super::compare::CompareLoad;
use super::*;
use crate::commands::{Command, ReviewFacts};
use crate::diff_view::{DiffReview, DiffSource, ReviewShown};

/// How long "Review finished" offers Undo (story 4).
const UNDO_SECS: u64 = 8;

/// What the detail or the comparison shown can review: none with the
/// uncommitted changes, alone or in a comparison (story 1).
pub(super) struct ReviewContext {
    pub id: ReviewId,
    /// Each file as it is shown, and its path in the review.
    pub files: Vec<(String, String)>,
    pub subjects: Vec<String>,
}

impl ReviewContext {
    fn key(&self) -> String {
        self.id.key()
    }

    /// The paths in the review of the files shown.
    fn paths(&self) -> Vec<String> {
        self.files.iter().map(|(_, r)| r.clone()).collect()
    }

    fn review_path(&self, shown: &str) -> Option<&str> {
        self.files
            .iter()
            .find(|(s, _)| s == shown)
            .map(|(_, r)| r.as_str())
    }
}

/// What the files of the detail show of the review: the pending ones in
/// bold, the folders with any of them too, and an eye on the last viewed
/// (stories 2 and 9). By the paths shown.
#[derive(Default)]
pub(super) struct ReviewMarks {
    pub pending: HashSet<String>,
    pub last_viewed: Option<String>,
}

impl ReviewMarks {
    pub fn folder_pending(&self, folder: &str) -> bool {
        let prefix = format!("{folder}/");
        self.pending.iter().any(|p| p.starts_with(&prefix))
    }
}

/// "Review finished": one at a time.
struct ReviewDone;

impl RepoView {
    /// The reviews of the repo, as the workspace saves them.
    pub fn reviews(&self) -> &BTreeMap<String, Review> {
        &self.reviews
    }

    /// The review of the detail or the comparison shown, if one is under
    /// way.
    pub fn current_review(&self) -> Option<&Review> {
        let ctx = self.review_context()?;
        self.reviews.get(&ctx.key())
    }

    /// "n of m" of the review shown.
    pub fn review_progress(&self) -> Option<(usize, usize)> {
        let ctx = self.review_context()?;
        Some(self.reviews.get(&ctx.key())?.progress(&ctx.paths()))
    }

    /// The files still pending in the review shown, as they are shown.
    pub fn pending_files(&self) -> Option<Vec<String>> {
        let ctx = self.review_context()?;
        let r = self.reviews.get(&ctx.key())?;
        Some(
            ctx.files
                .iter()
                .filter(|(_, p)| !r.is_reviewed(p))
                .map(|(s, _)| s.clone())
                .collect(),
        )
    }

    pub(super) fn review_context(&self) -> Option<ReviewContext> {
        let open = self.open.as_ref()?;
        if let Some(c) = &self.compare {
            let ends = self.compare_ends()?;
            let to = ends.to?;
            let CompareLoad::Loaded(l) = &c.loaded else {
                return None;
            };
            let id = ReviewId::Compare {
                from: ends.from,
                to,
            };
            // Seen the other way round from how it started, a renamed file
            // goes by its other path (ADR 0007).
            let inverted = self
                .reviews
                .get(&id.key())
                .is_some_and(|r| r.id.inverted(ends.from));
            let subjects = [ends.from, to]
                .into_iter()
                .map(|id| self.end_label(Some(id)).1)
                .collect();
            return Some(ReviewContext {
                id,
                files: shown_and_review(l.files.iter(), inverted),
                subjects,
            });
        }
        let (Target::Commit { id, .. }, Loaded::Commit(d)) = (&open.target, &open.loaded) else {
            return None;
        };
        let subject = d.summary.message.lines().next().unwrap_or_default();
        Some(ReviewContext {
            id: ReviewId::Commit(*id),
            files: shown_and_review(d.files.iter().chain(&d.untracked), false),
            subjects: vec![subject.to_string()],
        })
    }

    pub(super) fn review_marks(&self) -> Option<ReviewMarks> {
        let ctx = self.review_context()?;
        let r = self.reviews.get(&ctx.key())?;
        let pending = ctx
            .files
            .iter()
            .filter(|(_, p)| !r.is_reviewed(p))
            .map(|(s, _)| s.clone())
            .collect();
        let last_viewed = r.last_viewed.as_ref().and_then(|v| {
            ctx.files
                .iter()
                .find(|(_, p)| p == v)
                .map(|(s, _)| s.clone())
        });
        Some(ReviewMarks {
            pending,
            last_viewed,
        })
    }

    /// What the commands need to know of the review: the menu of a file
    /// (story 8), Start and End (stories 1 and 3) and the keys of the diff
    /// view (story 10).
    pub(super) fn review_facts(&self) -> ReviewFacts {
        // With the diff view open, Start and End act on what it shows
        // (stories 1 and 3).
        let shown = if self.diff.is_some() {
            self.diff_review_context()
        } else {
            self.review_context()
        };
        let reviewable = shown.as_ref().is_some_and(|c| !c.files.is_empty());
        let active = shown
            .as_ref()
            .is_some_and(|c| self.reviews.contains_key(&c.key()));
        let file_reviewed = self.review_context().and_then(|ctx| {
            let r = self.reviews.get(&ctx.key())?;
            let t = self.file_target.as_ref()?;
            Some(r.is_reviewed(ctx.review_path(&t.path)?))
        });
        ReviewFacts {
            active,
            reviewable,
            in_diff: self.diff.is_some() && active,
            file_reviewed,
        }
    }

    /// The review of the detail or the comparison, if the diff view open
    /// shows it: not with "Diff with Working File".
    pub(super) fn diff_review_context(&self) -> Option<ReviewContext> {
        let id = self.diff_review?;
        self.review_context().filter(|c| c.key() == id.key())
    }

    /// What the diff view shows of the review (stories 1, 2, 7 and 9).
    fn diff_review_shown(&self) -> DiffReview {
        let Some(ctx) = self.diff_review_context().filter(|c| !c.files.is_empty()) else {
            return DiffReview::None;
        };
        let Some(r) = self.reviews.get(&ctx.key()) else {
            return DiffReview::Startable;
        };
        let (done, total) = r.progress(&ctx.paths());
        let files: HashMap<String, bool> = ctx
            .files
            .iter()
            .map(|(s, p)| (s.clone(), r.is_reviewed(p)))
            .collect();
        let last_viewed = r.last_viewed.as_ref().and_then(|v| {
            ctx.files
                .iter()
                .find(|(_, p)| p == v)
                .map(|(s, _)| s.clone())
        });
        DiffReview::Active(ReviewShown {
            done,
            total,
            files: Arc::new(files),
            last_viewed,
        })
    }

    /// Gives the diff view open the review, after each change.
    pub(super) fn sync_diff_review(&mut self, cx: &mut Context<Self>) {
        let shown = self.diff_review_shown();
        if let Some(d) = &self.diff {
            d.update(cx, |d, cx| d.set_review(shown, cx));
        }
    }

    /// The files of the review in the order of the diff view, and the one
    /// selected: the last viewed or, before any, the one on top (story 10).
    fn review_walk(&self, cx: &App) -> Option<ReviewWalk> {
        let ctx = self.diff_review_context()?;
        let key = ctx.key();
        let r = self.reviews.get(&key)?;
        let diff = self.diff.as_ref()?.read(cx);
        let order = diff.file_paths();
        let order = if order.is_empty() {
            ctx.files.iter().map(|(s, _)| s.clone()).collect()
        } else {
            order
        };
        let (shown, paths): (Vec<String>, Vec<String>) = order
            .into_iter()
            .filter_map(|s| {
                let p = ctx.review_path(&s)?.to_string();
                Some((s, p))
            })
            .unzip();
        let current = r
            .last_viewed
            .as_ref()
            .and_then(|v| paths.iter().position(|p| p == v))
            .or_else(|| {
                let top = diff.top_file(cx)?;
                shown.iter().position(|s| *s == top)
            });
        Some(ReviewWalk {
            key,
            shown,
            paths,
            current,
        })
    }

    /// The commands of the review (stories 1, 3 and 10).
    pub(super) fn review_command(
        &mut self,
        command: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match command {
            Command::StartReview => self.start_review(cx),
            Command::EndReview => self.end_review(cx),
            Command::ToggleReviewedAndNext => self.toggle_reviewed_and_next(window, cx),
            Command::NextPendingFile => self.go_to_pending(true, cx),
            Command::PreviousPendingFile => self.go_to_pending(false, cx),
            _ => {}
        }
    }

    /// Alt+R: the file selected is reviewed and folded, and the next
    /// pending one selected; if it was reviewed, it is pending again and
    /// unfolded (story 10).
    fn toggle_reviewed_and_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(w) = self.review_walk(cx) else {
            return;
        };
        let Some(r) = self.reviews.get(&w.key) else {
            return;
        };
        let current = w.current.or_else(|| {
            let first = r.next_pending(&w.paths, None, true)?;
            w.paths.iter().position(|p| p == first)
        });
        let Some(i) = current else {
            return;
        };
        let (shown, path) = (w.shown[i].clone(), w.paths[i].as_str());
        if r.is_reviewed(path) {
            self.review_unmark(&shown, cx);
            self.diff_collapse(&shown, false, cx);
            return;
        }
        let next = r
            .next_pending(&w.paths, Some(path), true)
            .filter(|p| *p != path)
            .and_then(|p| w.paths.iter().position(|q| q == p))
            .map(|j| w.shown[j].clone());
        self.review_mark(&shown, window, cx);
        self.diff_collapse(&shown, true, cx);
        if let Some(next) = next.filter(|_| self.reviews.contains_key(&w.key)) {
            self.review_viewed(&next, cx);
            self.diff_scroll(&next, cx);
        }
    }

    /// Alt+↓ and Alt+↑: the next or previous pending file, round the end,
    /// selected without marking it (story 10).
    fn go_to_pending(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(w) = self.review_walk(cx) else {
            return;
        };
        let Some(r) = self.reviews.get(&w.key) else {
            return;
        };
        let current = w.current.map(|i| w.paths[i].as_str());
        let Some(next) = r.next_pending(&w.paths, current, forward) else {
            return;
        };
        let Some(j) = w.paths.iter().position(|p| p == next) else {
            return;
        };
        let shown = w.shown[j].clone();
        self.review_viewed(&shown, cx);
        self.diff_scroll(&shown, cx);
    }

    fn diff_collapse(&mut self, shown: &str, collapsed: bool, cx: &mut Context<Self>) {
        if let Some(d) = &self.diff {
            d.update(cx, |d, cx| d.set_collapsed(shown, collapsed, cx));
        }
    }

    fn diff_scroll(&mut self, shown: &str, cx: &mut Context<Self>) {
        if let Some(d) = &self.diff {
            d.update(cx, |d, cx| d.scroll_to(shown, cx));
        }
    }

    pub(super) fn reviews_changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(RepoViewEvent::Reviews);
        self.sync_diff_review(cx);
        cx.notify();
    }

    /// "Start Review" (stories 1 and 2): every file pending.
    pub(super) fn start_review(&mut self, cx: &mut Context<Self>) {
        let Some(ctx) = self.review_context() else {
            return;
        };
        let key = ctx.key();
        if self.reviews.contains_key(&key) {
            return;
        }
        let r = Review::start(ctx.id, &ctx.paths(), ctx.subjects, review::now());
        self.reviews.insert(key, r);
        self.reviews_changed(cx);
    }

    /// "End" (story 3), without asking.
    pub(super) fn end_review(&mut self, cx: &mut Context<Self>) {
        let Some(ctx) = self.review_context() else {
            return;
        };
        if self.reviews.remove(&ctx.key()).is_some() {
            self.reviews_changed(cx);
        }
    }

    /// A file shown was clicked, viewed, opened or marked (story 6): it is
    /// reviewed. With none left, the review ends and offers Undo (story 4).
    pub(super) fn review_mark(&mut self, shown: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ctx) = self.review_context() else {
            return;
        };
        let Some(path) = ctx.review_path(shown) else {
            return;
        };
        let key = ctx.key();
        if !self.reviews.contains_key(&key) {
            return;
        }
        let files = ctx.paths();
        let ended = review::mark_file(&mut self.reviews, &key, path, &files, review::now());
        if let Some(before) = ended {
            self.review_finished(before, files.len(), window, cx);
        }
        self.reviews_changed(cx);
    }

    /// "Mark as Not Reviewed" (story 8).
    pub(super) fn review_unmark(&mut self, shown: &str, cx: &mut Context<Self>) {
        self.review_update(shown, cx, |r, p, now| r.unmark(p, now));
    }

    /// "Diff with Working File" only makes it the last viewed (story 6).
    pub(super) fn review_viewed(&mut self, shown: &str, cx: &mut Context<Self>) {
        self.review_update(shown, cx, |r, p, now| r.viewed(p, now));
    }

    fn review_update(
        &mut self,
        shown: &str,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Review, &str, u64),
    ) {
        let Some(ctx) = self.review_context() else {
            return;
        };
        let Some(path) = ctx.review_path(shown) else {
            return;
        };
        let Some(r) = self.reviews.get_mut(&ctx.key()) else {
            return;
        };
        f(r, path, review::now());
        self.reviews_changed(cx);
    }

    /// The detail or the comparison of a review opened (story 16): that
    /// counts as activity, and the total follows the list of files.
    pub(super) fn touch_review(&mut self, cx: &mut Context<Self>) {
        let Some(ctx) = self.review_context() else {
            return;
        };
        let Some(r) = self.reviews.get_mut(&ctx.key()) else {
            return;
        };
        r.sync_total(&ctx.paths());
        r.touch(review::now());
        self.reviews_changed(cx);
    }

    /// "Review finished: n files", with Undo for a few seconds (story 4).
    fn review_finished(
        &mut self,
        before: Review,
        files: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.review_note += 1;
        let note_id = self.review_note;
        let text = SharedString::from(crate::i18n::t_count!("review.done", files));
        let view = cx.entity().downgrade();
        let note = Notification::new()
            .with_type(NotificationType::Success)
            .id::<ReviewDone>()
            .content(move |_, _, _| {
                div()
                    .id("review-done")
                    .test_support()
                    .text_sm()
                    .child(text.clone())
                    .into_any_element()
            })
            .action(move |_, _, _| {
                let (view, before) = (view.clone(), before.clone());
                Button::new("review-undo")
                    .small()
                    .label(tr!("review.undo"))
                    .on_click(move |_, window, cx| {
                        let before = before.clone();
                        let _ = view.update(cx, |v, cx| v.undo_review(before, cx));
                        window.remove_notification::<ReviewDone>(cx);
                    })
            });
        window.push_notification(note, cx);
        // With an action the Kit does not hide it: Ramal does.
        self._tasks.push(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_secs(UNDO_SECS))
                .await;
            let _ = this.update_in(cx, |v, window, cx| {
                if v.review_note == note_id {
                    window.remove_notification::<ReviewDone>(cx);
                }
            });
        }));
    }

    /// Undo: the review as it was before its last mark.
    fn undo_review(&mut self, before: Review, cx: &mut Context<Self>) {
        review::undo(&mut self.reviews, before);
        self.reviews_changed(cx);
    }

    /// "Start Review", or "Review: n of m · End", over the files of the
    /// detail or the comparison (stories 1-3).
    pub(super) fn render_review_line(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let ctx = self.review_context()?;
        if ctx.files.is_empty() {
            return None;
        }
        let theme = cx.theme().clone();
        let line = h_flex().id("review-line").test_support().pb_1().gap_2();
        let Some(r) = self.reviews.get(&ctx.key()) else {
            return Some(
                line.child(
                    Button::new("review-start")
                        .xsmall()
                        .outline()
                        .label(tr!("review.start"))
                        .on_click(cx.listener(|this, _, _, cx| this.start_review(cx))),
                )
                .into_any_element(),
            );
        };
        let (done, total) = r.progress(&ctx.paths());
        Some(
            line.child(
                div()
                    .id("review-progress")
                    .test_support()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr!(
                        "review.progress",
                        done = format_number(done),
                        total = format_number(total)
                    )),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("·"),
            )
            .child(
                Button::new("review-end")
                    .xsmall()
                    .ghost()
                    .label(tr!("review.end"))
                    .tooltip(tr!("review.end_hint"))
                    .on_click(cx.listener(|this, _, _, cx| this.end_review(cx))),
            )
            .into_any_element(),
        )
    }
}

fn shown_and_review<'a>(
    files: impl Iterator<Item = &'a ChangedFile>,
    inverted: bool,
) -> Vec<(String, String)> {
    files
        .map(|f| {
            let path = review_path(&f.path, f.old_path.as_deref(), inverted);
            (f.path.clone(), path.to_string())
        })
        .collect()
}

/// The files of a review as the diff view lists them (story 10).
struct ReviewWalk {
    key: String,
    /// Each file as shown, and its path in the review, in the same order.
    shown: Vec<String>,
    paths: Vec<String>,
    /// The one selected.
    current: Option<usize>,
}

/// The review a diff view can show: of a commit, a stash or a comparison
/// between two of them; never of the uncommitted changes (story 1).
pub(super) fn review_id_of(source: &DiffSource) -> Option<ReviewId> {
    match source {
        DiffSource::Commit { id, .. } | DiffSource::Stash { id, .. } => Some(ReviewId::Commit(*id)),
        DiffSource::Compare {
            from, to: Some(to), ..
        } => Some(ReviewId::Compare {
            from: *from,
            to: *to,
        }),
        DiffSource::Compare { to: None, .. }
        | DiffSource::Uncommitted
        | DiffSource::Working { .. } => None,
    }
}
