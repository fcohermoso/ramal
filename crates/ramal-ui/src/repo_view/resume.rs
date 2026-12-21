//! Several code reviews at once (PRD 03, stories 11-15): resuming one from
//! the palette, ending one or all of them, and the icon of the graph. The
//! review resumed opens from its id, so the commit needs neither be loaded
//! nor pass the filter.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::notification::{Notification, NotificationType};
use gpui_kit::component::{Icon, IconName};
use ramal_core::compare::Ends;
use ramal_core::review::{self, Review, ReviewId};
use ramal_git::{ChangedFile, ObjectId, Stash};

use super::*;
use crate::i18n::t_count;

/// What resuming a review read from git, off the main thread.
enum Resume {
    /// Its diff view: with the paths of its files (as the review names
    /// them, the new side when it started).
    Open {
        source: Resumable,
        files: Vec<String>,
    },
    /// Its commit, or an end of its comparison, is no longer in the repo.
    Gone,
}

/// The diff view of a review, but for the title of a comparison, which
/// needs the language of the window.
enum Resumable {
    Ready(DiffSource),
    Compare(Ends),
}

/// "Resume a Review…" could not read git: one note at a time.
struct ResumeFailed;

/// Reads what the diff view of `r` needs, without the graph (story 11):
/// whether its commits still exist, whether it is a stash, and its files.
fn read_resume(repo: &Repo, details: &DetailReader, r: &Review) -> Result<Resume, GitError> {
    let paths = |files: &mut dyn Iterator<Item = &ChangedFile>| -> Vec<String> {
        files.map(|f| f.path.clone()).collect()
    };
    match r.id {
        ReviewId::Commit(id) => {
            if !repo.has_commit(&id)? {
                return Ok(Resume::Gone);
            }
            // A stash goes against its base, with its untracked files; one
            // no longer in the list opens as a commit.
            let stash = repo.stashes()?.iter().position(|s| s.hash == id);
            let d = match stash {
                Some(_) => details.stash(id)?,
                None => details.commit(id)?,
            };
            let subject = d.summary.message.lines().next().unwrap_or_default();
            let source = match stash {
                Some(n) => DiffSource::Stash {
                    id,
                    base: d.summary.parents.first().copied(),
                    untracked: d.summary.parents.get(2).copied(),
                    title: format!("{}  {subject}", Stash::name(n)),
                },
                None => DiffSource::Commit {
                    id,
                    parent: d.summary.parents.first().copied(),
                    title: format!("{}  {subject}", &id.to_string()[..8]),
                },
            };
            Ok(Resume::Open {
                source: Resumable::Ready(source),
                files: paths(&mut d.files.iter().chain(&d.untracked)),
            })
        }
        ReviewId::Compare { from, to } => {
            if !repo.has_commit(&from)? || !repo.has_commit(&to)? {
                return Ok(Resume::Gone);
            }
            // As it started: its paths are those of this new side.
            let ends = Ends { from, to: Some(to) };
            let c = details.compare(ends)?;
            Ok(Resume::Open {
                source: Resumable::Compare(ends),
                files: paths(&mut c.files.iter()),
            })
        }
    }
}

/// "a1b2c3d4", or "a1b2c3d4 ↔ e5f6a7b8", as the palette lists it.
fn review_name(id: ReviewId) -> String {
    let short = |id: ObjectId| id.to_string()[..8].to_string();
    match id {
        ReviewId::Commit(id) => short(id),
        ReviewId::Compare { from, to } => format!("{} ↔ {}", short(from), short(to)),
    }
}

impl RepoView {
    /// A review changed from the palette: the detail, the comparison, the
    /// graph and the diff view open show it at once (story 15).
    fn reviews_shown(&mut self, cx: &mut Context<Self>) {
        self.reviews_changed(cx);
        if let Some(d) = &self.diff {
            d.update(cx, |_, cx| cx.notify());
        }
    }

    /// "End a Review…" (story 12): without asking.
    pub fn end_review_of(&mut self, key: &str, cx: &mut Context<Self>) {
        if self.reviews.remove(key).is_some() {
            self.reviews_shown(cx);
        }
    }

    /// "End All Reviews" (story 13), once confirmed.
    pub fn end_all_reviews(&mut self, cx: &mut Context<Self>) {
        if !self.reviews.is_empty() {
            self.reviews.clear();
            self.reviews_shown(cx);
        }
    }

    /// "End All Reviews" asks first: "n reviews of this repo will end".
    pub(super) fn ask_end_all_reviews(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.reviews.len();
        if n == 0 {
            return;
        }
        let text = SharedString::from(t_count!("review.end_all_ask", n));
        let view = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (ok, cancel) = (view.clone(), view.clone());
            alert
                .title(tr!("review.end_all"))
                .description(
                    div()
                        .id("review-end-all-ask")
                        .test_support()
                        .child(text.clone()),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            Button::new("review-end-all-cancel")
                                .label(tr!("common.cancel"))
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let _ = cancel.update(cx, |v, cx| v.focus(window, cx));
                                }),
                        )
                        .child(
                            Button::new("review-end-all-ok")
                                .primary()
                                .label(tr!("review.end_all_ok"))
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let _ = ok.update(cx, |v, cx| {
                                        v.end_all_reviews(cx);
                                        v.focus(window, cx);
                                    });
                                }),
                        ),
                )
        });
    }

    /// "Resume a Review…" (story 11): its diff view on its first pending
    /// file, from its id. If its commit is gone, a dialog offers to end it.
    pub fn resume_review(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(session), Some(r)) = (&self.session, self.reviews.get(key)) else {
            return;
        };
        let (repo, details, r) = (session.repo().clone(), session.details(), r.clone());
        let read = cx.background_spawn(async move { read_resume(&repo, &details, &r) });
        let key = key.to_string();
        self._tasks.push(cx.spawn_in(window, async move |this, cx| {
            let result = read.await;
            let _ = this.update_in(cx, |v, window, cx| match result {
                Ok(Resume::Open { source, files }) => v.resumed(&key, source, files, window, cx),
                Ok(Resume::Gone) => v.review_gone(&key, window, cx),
                Err(e) => resume_failed(e.to_string(), window, cx),
            });
        }));
    }

    /// The review of `key` read: its diff view opens on the first pending
    /// file, and that counts as activity (story 16).
    fn resumed(
        &mut self,
        key: &str,
        source: Resumable,
        files: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(r) = self.reviews.get_mut(key) else {
            return;
        };
        let id = r.id;
        r.sync_total(&files);
        r.touch(review::now());
        let first = r
            .first_pending(&files)
            .or(files.first().map(String::as_str))
            .unwrap_or_default()
            .to_string();
        let source = match source {
            Resumable::Ready(s) => s,
            Resumable::Compare(ends) => DiffSource::Compare {
                from: ends.from,
                to: ends.to,
                title: self.compare_title(ends),
            },
        };
        // Under the diff view, the detail of its commit if the graph has
        // it, so that Esc goes back there; otherwise no detail, so that
        // nothing marks another review.
        let row = match id {
            ReviewId::Commit(id) => self.history.as_ref().and_then(|h| h.find(&id)),
            ReviewId::Compare { .. } => None,
        };
        match (row, id) {
            (Some(row), ReviewId::Commit(id)) => {
                self.go_to_target(Target::Commit { row, id }, true, cx);
            }
            _ => self.close_detail(cx),
        }
        self.show_diff(source, first, window, cx);
        self.reviews_shown(cx);
    }

    /// The commit of the review is gone (story 11): say so, and offer to
    /// end it.
    fn review_gone(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(r) = self.reviews.get(key) else {
            return;
        };
        let text = tr!("review.gone", name = review_name(r.id));
        let view = cx.entity().downgrade();
        let key = key.to_string();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (end, cancel, key) = (view.clone(), view.clone(), key.clone());
            alert
                .title(tr!("review.gone_title"))
                .description(div().id("review-gone").test_support().child(text.clone()))
                .footer(
                    DialogFooter::new()
                        .child(
                            Button::new("review-gone-cancel")
                                .label(tr!("common.cancel"))
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let _ = cancel.update(cx, |v, cx| v.focus(window, cx));
                                }),
                        )
                        .child(
                            Button::new("review-gone-end")
                                .primary()
                                .label(tr!("review.gone_end"))
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let key = key.clone();
                                    let _ = end.update(cx, |v, cx| {
                                        v.end_review_of(&key, cx);
                                        v.focus(window, cx);
                                    });
                                }),
                        ),
                )
        });
    }

    fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    /// The icon of a commit or stash with a review of its own in the graph
    /// (story 14), with "Review: n of m"; comparisons have none.
    pub(super) fn render_review_icon(
        &self,
        id: ObjectId,
        row: usize,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let r = self.reviews.get(&id.to_string())?;
        r.own_commit()?;
        let (done, total) = r.saved_progress();
        let tip = tr!(
            "review.progress",
            done = format_number(done),
            total = format_number(total)
        );
        Some(
            div()
                .id(("review-icon", row))
                .test_support()
                .flex_none()
                .text_color(cx.theme().muted_foreground)
                .child(Icon::new(IconName::Eye).xsmall())
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                .into_any_element(),
        )
    }
}

fn resume_failed(text: String, window: &mut Window, cx: &mut App) {
    let note = Notification::new()
        .with_type(NotificationType::Error)
        .id::<ResumeFailed>()
        .content(move |_, _, _| {
            div()
                .id("review-resume-failed")
                .test_support()
                .text_sm()
                .child(text.clone())
                .into_any_element()
        });
    window.push_notification(note, cx);
}
