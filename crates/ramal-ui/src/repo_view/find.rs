//! The finder and Go to HEAD (PRD 02, stories 1-8): the bar under the
//! filters, the search over the loaded rows as one types, the jumps from
//! match to match, and a row selected without its detail.
//!
//! Which rows match, and where Enter goes, is decided in
//! [`ramal_core::search`]; this module keeps the state of the bar and
//! scans the rows in the background as they load.

use std::ops::Range;

use gpui_kit::base::Selectable as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::notification::{Notification, NotificationType};
use ramal_core::search::{self, Pattern, Query, Step};
use ramal_core::state::FindChoices;
use ramal_git::ObjectId;

use super::detail::Target;
use super::*;

/// How long typing waits before it searches (story 2).
const DEBOUNCE: Duration = Duration::from_millis(150);

/// What the bar says beside the counter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Note {
    /// Enter went back to the first match, or Shift+Enter to the last.
    Wrapped { forward: bool },
    /// No more matches in what is loaded (story 5).
    End,
    /// "Search the whole history" is loading the rest.
    Searching,
}

/// What to do once the rows are scanned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Then {
    Nothing,
    /// The query changed: to the first match from the selection.
    First,
    /// "Search the whole history": on to the next match as soon as one
    /// loads.
    Next,
}

pub(super) struct Finder {
    input: Entity<InputState>,
    open: bool,
    choices: FindChoices,
    pattern: Option<Arc<Pattern>>,
    /// The query is a regex that does not compile (story 3).
    invalid: bool,
    /// Rows that match, top first.
    matches: Vec<usize>,
    /// The history scanned so far: its generation and rows.
    scanned: Option<(u64, usize)>,
    scanning: Option<Task<()>>,
    typing: Option<Task<()>>,
    /// The current match, by its hash, so a refresh keeps it (story 7).
    current: Option<ObjectId>,
    note: Option<Note>,
    then: Then,
    _input: Subscription,
}

impl Finder {
    pub(super) fn new(window: &mut Window, cx: &mut Context<RepoView>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(tr!("find.placeholder")));
        let sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut RepoView, _, e: &InputEvent, window, cx| match e {
                InputEvent::Change => this.typed(window, cx),
                InputEvent::PressEnter { shift, .. } => this.find_step(!*shift, cx),
                _ => {}
            },
        );
        Self {
            input,
            open: false,
            choices: FindChoices::default(),
            pattern: None,
            invalid: false,
            matches: Vec::new(),
            scanned: None,
            scanning: None,
            typing: None,
            current: None,
            note: None,
            then: Then::Nothing,
            _input: sub,
        }
    }

    pub(super) fn set_choices(&mut self, c: FindChoices) {
        self.choices = c;
    }

    /// The pattern rows are marked with, while the bar is open.
    pub(super) fn marking(&self) -> Option<&Pattern> {
        self.pattern.as_deref().filter(|_| self.open)
    }

    /// Whether row `r` matches, and whether it is the current match.
    pub(super) fn row_state(&self, h: &History, r: usize) -> (bool, bool) {
        if self.marking().is_none() {
            return (false, false);
        }
        let current = self.current.is_some_and(|c| h.hash(r) == c);
        (self.matches.binary_search(&r).is_ok(), current)
    }
}

impl RepoView {
    /// Ctrl+F (story 1): opens the bar, or focuses it and selects its text.
    pub(super) fn open_finder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let first = !self.finder.open;
        self.finder.open = true;
        self.finder.input.update(cx, |i, cx| {
            i.focus(window, cx);
            i.select_all(window, cx);
        });
        if first {
            self.apply_query(cx);
        }
        cx.notify();
    }

    /// ✕ or Esc in the bar: the marks go, the selection stays.
    pub(super) fn close_finder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let f = &mut self.finder;
        f.open = false;
        f.scanning = None;
        f.typing = None;
        f.scanned = None;
        f.matches.clear();
        f.note = None;
        f.then = Then::Nothing;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The text changed: it searches after a short wait (story 2).
    fn typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finder.typing = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            let _ = this.update(cx, |v, cx| {
                v.finder.typing = None;
                v.apply_query(cx);
            });
        }));
    }

    /// Reads the query and starts the search over again.
    fn apply_query(&mut self, cx: &mut Context<Self>) {
        let f = &mut self.finder;
        let query = Query {
            text: f.input.read(cx).value().to_string(),
            match_case: f.choices.match_case,
            regex: f.choices.regex,
        };
        f.scanning = None;
        f.scanned = None;
        f.matches.clear();
        f.note = None;
        match Pattern::new(&query) {
            Ok(p) => {
                f.invalid = false;
                f.then = if p.is_some() {
                    Then::First
                } else {
                    Then::Nothing
                };
                f.pattern = p.map(Arc::new);
            }
            Err(_) => {
                f.invalid = true;
                f.pattern = None;
                f.then = Then::Nothing;
            }
        }
        if f.pattern.is_none() {
            f.current = None;
        }
        self.find_more(cx);
        cx.notify();
    }

    /// Scans the rows not scanned yet, in the background; a new history
    /// (a refresh, another filter) is scanned again from the top.
    pub(super) fn find_more(&mut self, cx: &mut Context<Self>) {
        let date = self.date_of();
        let f = &mut self.finder;
        let (Some(p), Some(h)) = (f.pattern.clone(), self.history.clone()) else {
            return;
        };
        if !f.open || f.scanning.is_some() {
            return;
        }
        let from = match f.scanned {
            Some((g, n)) if g == h.generation() => n,
            _ => {
                f.matches.clear();
                0
            }
        };
        if from >= h.len() {
            f.scanned = Some((h.generation(), h.len()));
            self.scanned(cx);
            return;
        }
        let rows: Range<usize> = from..h.len();
        let generation = h.generation();
        let end = rows.end;
        let scan = cx.background_spawn(async move { search::scan(&h, rows, &p, |r| date(&h, r)) });
        f.scanning = Some(cx.spawn(async move |this, cx| {
            let found = scan.await;
            let _ = this.update(cx, |v, cx| {
                let f = &mut v.finder;
                f.scanning = None;
                if from == 0 {
                    f.matches = found;
                } else {
                    f.matches.extend(found);
                }
                f.scanned = Some((generation, end));
                v.scanned(cx);
                // More rows may have come meanwhile.
                v.find_more(cx);
                cx.notify();
            });
        }));
    }

    /// The date a row shows, as the finder reads it (story 2).
    fn date_of(&self) -> impl Fn(&History, usize) -> String + Send + 'static {
        let tz = self.tz.clone();
        let format = self.config.date_format;
        let kind = self.config.date_type;
        let now = Timestamp::now().as_second();
        move |h, r| {
            let secs = match kind {
                DateType::Author => h.author_time(r),
                DateType::Commit => h.commit_time(r),
            };
            format_date(secs, &tz, format, now)
        }
    }

    /// The rows are scanned: goes where the search was heading.
    fn scanned(&mut self, cx: &mut Context<Self>) {
        let Some(h) = &self.history else { return };
        let complete = h.is_complete();
        let then = std::mem::replace(&mut self.finder.then, Then::Nothing);
        match then {
            Then::Nothing => {}
            Then::First => {
                let from = match self.selected_target() {
                    Some(Target::Commit { row, .. }) => row,
                    _ => 0,
                };
                match search::first_from(&self.finder.matches, from) {
                    Some(row) => self.go_to_match(row, None, cx),
                    None if !complete => self.finder.note = Some(Note::End),
                    None => {}
                }
            }
            Then::Next => {
                let from = self.current_row();
                match search::step(&self.finder.matches, from, true, complete) {
                    Step::To(row) => self.go_to_match(row, None, cx),
                    Step::Wrapped(row) => {
                        self.go_to_match(row, Some(Note::Wrapped { forward: true }), cx);
                    }
                    // Still loading: it waits for the next rows.
                    Step::End => self.finder.then = Then::Next,
                    Step::Nothing => self.finder.note = None,
                }
            }
        }
    }

    /// Row of the current match, if it is loaded.
    fn current_row(&self) -> Option<usize> {
        self.history.as_ref()?.find(&self.finder.current?)
    }

    /// Enter (`forward`, older) or Shift+Enter (story 4).
    pub(super) fn find_step(&mut self, forward: bool, cx: &mut Context<Self>) {
        // Still typing: search what is typed first.
        if self.finder.typing.take().is_some() {
            self.apply_query(cx);
            return;
        }
        let Some(h) = &self.history else { return };
        if self.finder.pattern.is_none() || self.finder.scanning.is_some() {
            return;
        }
        let complete = h.is_complete();
        let from = self.current_row();
        match search::step(&self.finder.matches, from, forward, complete) {
            Step::To(row) => self.go_to_match(row, None, cx),
            Step::Wrapped(row) => self.go_to_match(row, Some(Note::Wrapped { forward }), cx),
            Step::End => self.finder.note = Some(Note::End),
            Step::Nothing => {}
        }
        cx.notify();
    }

    /// "Search the whole history" (story 5): loads the rest and goes on to
    /// the next match.
    fn search_all(&mut self, cx: &mut Context<Self>) {
        let Some(s) = &self.session else { return };
        s.load_all();
        self.finder.note = Some(Note::Searching);
        self.finder.then = Then::Next;
        cx.notify();
    }

    /// Selects match `row` and centres it, with its detail if "Open
    /// Detail" is ticked (story 6).
    fn go_to_match(&mut self, row: usize, note: Option<Note>, cx: &mut Context<Self>) {
        let Some(h) = &self.history else { return };
        if row >= h.len() {
            return;
        }
        let id = h.hash(row);
        self.finder.current = Some(id);
        self.finder.note = note;
        let detail = self.finder.choices.open_detail;
        self.go_to_target(Target::Commit { row, id }, detail, cx);
    }

    /// Selects `target` and centres it. With `detail` (or at the bottom,
    /// where the detail follows the selection) it opens its detail; else
    /// the row is selected without one, and an open detail closes.
    pub(super) fn go_to_target(&mut self, target: Target, detail: bool, cx: &mut Context<Self>) {
        if detail || self.bottom() {
            self.select_row(target, false, cx);
        } else {
            if self.open.is_some() {
                self.close_detail(cx);
            }
            self.picked = Some(target);
            if let Some(s) = self.selection_of(target) {
                self.selection = Some(s);
            }
        }
        if let Some(ix) = self.item_of(target) {
            let open = self.open.as_ref().is_some_and(|o| o.target == target) && !self.bottom();
            let height = ROW_HEIGHT + if open { self.detail_px() } else { 0.0 };
            let viewport = f32::from(self.list.viewport_bounds().size.height);
            self.list.scroll_to(ListOffset {
                item_ix: centre_top(ix, height, viewport, ROW_HEIGHT),
                offset_in_item: px(0.),
            });
        }
        cx.notify();
    }

    /// Ctrl+H (story 8): selects HEAD and centres it, with its detail if a
    /// detail was open. Until it loads, the history loads by pages; if it
    /// is not in what the tab loads, a note says so.
    pub(super) fn go_to_head(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The graph takes the keys (Esc, the arrows), unless one is typing
        // in the finder.
        if !self
            .finder
            .input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
        {
            window.focus(&self.focus, cx);
        }
        let Some(h) = &self.history else { return };
        let Some(head) = h.refs().head else { return };
        if let Some(row) = h.find(&head) {
            let detail = self.open.is_some();
            self.go_to_target(Target::Commit { row, id: head }, detail, cx);
            return;
        }
        if h.is_complete() {
            head_not_shown(window, cx);
            return;
        }
        let detail = self.open.is_some();
        let (found, wait) = async_channel::bounded(1);
        self.seeking_head = Some(found);
        if let Some(s) = &self.session {
            s.load_more();
        }
        self._tasks.push(cx.spawn_in(window, async move |this, cx| {
            let Ok(row) = wait.recv().await else { return };
            let _ = this.update_in(cx, |v, window, cx| match (row, &v.history) {
                (Some(row), Some(h)) if row < h.len() => {
                    let id = h.hash(row);
                    v.go_to_target(Target::Commit { row, id }, detail, cx);
                }
                _ => head_not_shown(window, cx),
            });
        }));
    }

    /// After each snapshot: HEAD, if it was sought and has come; else the
    /// next page (PRD 02, decisions: "carga por bloques").
    pub(super) fn continue_head(&mut self) {
        let (Some(found), Some(h)) = (&self.seeking_head, &self.history) else {
            return;
        };
        let row = h.refs().head.and_then(|head| h.find(&head));
        if row.is_some() || h.is_complete() || h.refs().head.is_none() {
            let _ = found.try_send(row);
            self.seeking_head = None;
        } else if let Some(s) = &self.session {
            s.load_more();
        }
    }

    /// The row selected: the one whose detail is open, or one picked
    /// without it.
    pub(super) fn selected_target(&self) -> Option<Target> {
        self.open.as_ref().map(|o| o.target).or(self.picked)
    }

    /// The finder's options changed: remembered for all repos.
    fn set_find_choice(&mut self, change: impl FnOnce(&mut FindChoices), cx: &mut Context<Self>) {
        change(&mut self.finder.choices);
        cx.emit(RepoViewEvent::Find(self.finder.choices));
        self.apply_query(cx);
    }

    /// The bar of the finder, while it is open (story 1).
    pub(super) fn render_finder(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let f = &self.finder;
        if !f.open {
            return None;
        }
        let theme = cx.theme().clone();
        let invalid = f.invalid;
        let status: SharedString = if invalid {
            tr!("find.invalid")
        } else if f.pattern.is_none() {
            SharedString::default()
        } else if f.matches.is_empty() && f.scanning.is_none() {
            tr!("find.none")
        } else {
            let n = search::position(&f.matches, self.current_row()).unwrap_or(0);
            tr!(
                "find.count",
                n = format_number(n),
                m = format_number(f.matches.len())
            )
        };
        let complete = self.history.as_ref().is_some_and(History::is_complete);
        let note: Option<SharedString> = match f.note {
            Some(Note::Wrapped { forward: true }) => Some(tr!("find.wrapped_top")),
            Some(Note::Wrapped { forward: false }) => Some(tr!("find.wrapped_bottom")),
            Some(Note::End) => Some(tr!("find.end")),
            Some(Note::Searching) if !complete => Some(tr!("find.searching")),
            Some(Note::Searching) => None,
            None => None,
        };
        let offer = f.note == Some(Note::End) && !complete;
        let toggle = |id: &'static str, label: &'static str, tip: SharedString, on: bool| {
            Button::new(id)
                .xsmall()
                .ghost()
                .label(label)
                .selected(on)
                .tooltip(tip)
        };
        let choices = f.choices;
        let field = Input::new(&f.input)
            .id("find-input")
            .small()
            .when(invalid, |i| {
                i.focus_bordered(false)
                    .border_color(theme.danger)
                    .text_color(theme.danger)
            });
        Some(
            h_flex()
                .id("find-bar")
                .test_support()
                .flex_none()
                .w_full()
                .px_2()
                .py_1()
                .gap_2()
                .text_sm()
                .border_b_1()
                .border_color(theme.border)
                // Esc with the focus in the bar closes it (story 7).
                .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                    if e.keystroke.key == "escape" {
                        this.close_finder(window, cx);
                        cx.stop_propagation();
                    }
                }))
                .child(div().w(px(320.)).child(field))
                .child(
                    div()
                        .id("find-count")
                        .test_support()
                        .flex_none()
                        .min_w(px(70.))
                        .when(invalid, |d| d.text_color(theme.danger))
                        .when(!invalid, |d| d.text_color(theme.muted_foreground))
                        .child(status),
                )
                .child(
                    Button::new("find-previous")
                        .xsmall()
                        .ghost()
                        .label("↑")
                        .tooltip(tr!("find.previous"))
                        .on_click(cx.listener(|this, _, _, cx| this.find_step(false, cx))),
                )
                .child(
                    Button::new("find-next")
                        .xsmall()
                        .ghost()
                        .label("↓")
                        .tooltip(tr!("find.next"))
                        .on_click(cx.listener(|this, _, _, cx| this.find_step(true, cx))),
                )
                .child(
                    toggle(
                        "find-case",
                        "Aa",
                        tr!("find.match_case"),
                        choices.match_case,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.set_find_choice(|c| c.match_case = !c.match_case, cx);
                    })),
                )
                .child(
                    toggle("find-regex", ".*", tr!("find.regex"), choices.regex).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.set_find_choice(|c| c.regex = !c.regex, cx);
                        }),
                    ),
                )
                .child(
                    Checkbox::new("find-open-detail")
                        .label(tr!("find.open_detail"))
                        .checked(choices.open_detail)
                        .on_click(cx.listener(|this, on: &bool, _, cx| {
                            let on = *on;
                            this.finder.choices.open_detail = on;
                            cx.emit(RepoViewEvent::Find(this.finder.choices));
                            cx.notify();
                        })),
                )
                .children(note.map(|n| {
                    div()
                        .id("find-note")
                        .test_support()
                        .flex_none()
                        .text_color(theme.muted_foreground)
                        .child(n)
                }))
                .when(offer, |d| {
                    d.child(
                        Button::new("find-search-all")
                            .xsmall()
                            .label(tr!("find.search_all"))
                            .on_click(cx.listener(|this, _, _, cx| this.search_all(cx))),
                    )
                })
                .child(div().flex_1())
                .child(
                    Button::new("find-close")
                        .xsmall()
                        .ghost()
                        .label("✕")
                        .tooltip(tr!("find.close"))
                        .on_click(cx.listener(|this, _, window, cx| this.close_finder(window, cx))),
                )
                .into_any_element(),
        )
    }

    /// Ranges of `text` the finder marks on row `r`, if it matches.
    pub(super) fn found_in(&self, matched: bool, text: &str) -> Vec<Range<usize>> {
        match self.finder.marking() {
            Some(p) if matched => p.ranges(text),
            _ => Vec::new(),
        }
    }

    /// How many characters of the short hash `shown` the finder marks.
    pub(super) fn found_in_hash(&self, matched: bool, hash: &str, shown: usize) -> usize {
        match self.finder.marking() {
            Some(p) if matched => p.hash_marked(hash).min(shown),
            _ => 0,
        }
    }

    /// Whether the finder is open, and what it found (for tests).
    pub fn finder_matches(&self) -> Option<Vec<usize>> {
        self.finder.open.then(|| self.finder.matches.clone())
    }

    /// Whether the query is a regex that does not compile (for tests).
    pub fn finder_invalid(&self) -> bool {
        self.finder.invalid
    }

    /// The row of the current match, if any (for tests).
    pub fn finder_current(&self) -> Option<usize> {
        self.current_row()
    }

    /// The row selected, with or without its detail.
    pub fn selected_row(&self) -> Option<DetailTarget> {
        self.selected_target().map(|t| match t {
            Target::Uncommitted => DetailTarget::Uncommitted,
            Target::Commit { row, .. } => DetailTarget::Commit(row),
        })
    }

    /// The finder's options from another tab, or from the last session.
    pub fn set_find_choices(&mut self, c: FindChoices) {
        self.finder.set_choices(c);
    }
}

/// Says that HEAD is not in what the tab loads (story 8).
fn head_not_shown(window: &mut Window, cx: &mut App) {
    let text = tr!("find.head_not_shown");
    let note = Notification::new()
        .with_type(NotificationType::Warning)
        .id::<HeadNotShown>()
        .content(move |_, _, _| {
            div()
                .id("head-not-shown")
                .test_support()
                .text_sm()
                .child(text.clone())
                .into_any_element()
        });
    window.push_notification(note, cx);
}

/// The note of HEAD outside the filter: one at a time.
struct HeadNotShown;
