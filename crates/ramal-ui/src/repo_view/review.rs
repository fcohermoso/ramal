//! The code review in the detail of a commit or a stash and in a
//! comparison (PRD 03, stories 1-6, 8, 9 and 16; ADR 0007). The tab owns
//! the reviews of its repo; each change emits [`RepoViewEvent::Reviews`]
//! and the workspace writes them to `state.json`.

use std::collections::{BTreeMap, HashSet};

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::{Notification, NotificationType};
use ramal_core::review::{self, Review, ReviewId, review_path};
use ramal_git::ChangedFile;

use super::compare::CompareLoad;
use super::*;
use crate::commands::ReviewFacts;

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

    /// What the menu of a file needs to know of the review (story 8).
    pub(super) fn review_facts(&self) -> ReviewFacts {
        let Some(ctx) = self.review_context() else {
            return ReviewFacts::default();
        };
        let Some(r) = self.reviews.get(&ctx.key()) else {
            return ReviewFacts::default();
        };
        let file = self
            .file_target
            .as_ref()
            .and_then(|t| ctx.review_path(&t.path))
            .map(|p| r.is_reviewed(p));
        ReviewFacts {
            active: true,
            file_reviewed: file,
        }
    }

    pub(super) fn reviews_changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(RepoViewEvent::Reviews);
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
