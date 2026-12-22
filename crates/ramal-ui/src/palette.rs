//! The palette of commands (PRD 02, stories 9-14): a dialog that lists the
//! commands of the table (ADR 0005) that make sense now, filters them as
//! one types and launches the one chosen. "Go to Branch or Tag…" turns it
//! into a list of refs.
//!
//! What it lists, in which order, how it filters and which commands it
//! remembers is decided on plain data, so it is tested without a window;
//! [`PaletteView`] only draws it. It reads the table, so a command added
//! there shows here without touching this file.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::command::{
    Command as CommandList, CommandGroup, CommandItem, CommandState,
};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{Disableable as _, IndexPath, Sizable as _, WindowExt as _, h_flex};
use gpui_kit::*;
use std::collections::BTreeMap;

use ramal_core::review::{self, Review, ReviewId};
use ramal_git::{ObjectId, RefKind, Refs};

use crate::commands::{Availability, Command, Facts, Group, TABLE, availability};
use crate::i18n::tr;
use crate::workspace::Workspace;

/// How many commands "Recent" keeps.
pub const RECENT_LIMIT: usize = 5;

/// The groups of the table that the palette lists, in its order.
pub const ORDER: [Group; 5] = [
    Group::Global,
    Group::Repository,
    Group::Commit,
    Group::Operation,
    Group::Review,
];

/// The title of a group of the palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heading {
    /// The last commands launched from the palette.
    Recent,
    Group(Group),
}

/// A command the palette lists, and whether it can run now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub command: Command,
    /// Never [`Availability::NotApplicable`]: those are left out.
    pub availability: Availability,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub heading: Heading,
    pub rows: Vec<Row>,
}

/// Whether the palette lists `command` now, and how. Only the groups of
/// the palette; never the palette itself, nor "Install and Restart", which
/// belongs to the note of a newer version (PRD 05); nothing that does not
/// apply; and without a repo, only the global commands (story 14), although
/// the preferences of View would apply.
fn row(command: Command, facts: &Facts) -> Option<Row> {
    let group = command.group();
    if !group.in_palette()
        || matches!(
            command,
            Command::OpenCommandPalette | Command::InstallUpdate
        )
        || (!facts.repo && group != Group::Global)
    {
        return None;
    }
    match availability(command, facts) {
        Availability::NotApplicable => None,
        availability => Some(Row {
            command,
            availability,
        }),
    }
}

/// What the palette lists for `facts`: first the recent commands that
/// still show, then the groups in [`ORDER`], each in the order of the
/// table, without the recent ones. Empty groups are left out.
pub fn sections(facts: &Facts, recent: &[Command]) -> Vec<Section> {
    let recent: Vec<Row> = recent.iter().filter_map(|&c| row(c, facts)).collect();
    let mut out = Vec::new();
    for group in ORDER {
        let rows: Vec<Row> = TABLE
            .iter()
            .filter(|s| s.group == group && recent.iter().all(|r| r.command != s.command))
            .filter_map(|s| row(s.command, facts))
            .collect();
        if !rows.is_empty() {
            out.push(Section {
                heading: Heading::Group(group),
                rows,
            });
        }
    }
    if !recent.is_empty() {
        out.insert(
            0,
            Section {
                heading: Heading::Recent,
                rows: recent,
            },
        );
    }
    out
}

/// Lower case without accents, so "pestana" finds "pestaña".
fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// Whether every word of `query` is in one of `texts`, ignoring case and
/// accents. An empty query matches everything.
pub fn matches(query: &str, texts: &[&str]) -> bool {
    let texts: Vec<String> = texts.iter().map(|t| fold(t)).collect();
    fold(query)
        .split_whitespace()
        .all(|word| texts.iter().any(|t| t.contains(word)))
}

/// What the filter looks at for a command (story 13): its label in both
/// languages, so either finds it whatever the language of the window, and
/// its keywords, in English and as git names it.
pub fn search_texts(command: Command) -> Vec<String> {
    let spec = command.spec();
    let mut texts = vec![
        rust_i18n::t!(spec.label, locale = "en").into_owned(),
        rust_i18n::t!(spec.label, locale = "es").into_owned(),
    ];
    texts.extend(spec.keywords.iter().map(|k| k.to_string()));
    texts
}

/// The rows of `sections` that match `query`, in their groups; groups left
/// without rows go.
pub fn filter(sections: &[Section], query: &str) -> Vec<Section> {
    sections
        .iter()
        .filter_map(|s| {
            let rows: Vec<Row> = s
                .rows
                .iter()
                .filter(|r| {
                    let texts = search_texts(r.command);
                    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
                    matches(query, &texts)
                })
                .copied()
                .collect();
            (!rows.is_empty()).then_some(Section {
                heading: s.heading,
                rows,
            })
        })
        .collect()
}

/// The name a command is remembered by in `state.json`: its action's.
fn name(command: Command) -> &'static str {
    command.action().name()
}

/// `command` was launched from the palette: it goes first in `names`,
/// once, and only the last [`RECENT_LIMIT`] stay.
pub fn remember(names: &mut Vec<String>, command: Command) {
    let n = name(command);
    names.retain(|old| old != n);
    names.insert(0, n.to_string());
    names.truncate(RECENT_LIMIT);
}

/// The commands of `names`, in their order; a name that is no longer a
/// command is dropped.
pub fn recent(names: &[String]) -> Vec<Command> {
    names
        .iter()
        .filter_map(|n| TABLE.iter().find(|s| name(s.command) == n))
        .map(|s| s.command)
        .collect()
}

/// A ref that "Go to Branch or Tag…" offers (story 11).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefChoice {
    pub kind: RefKind,
    /// Its short name (`main`, `origin/main`, `v1.0`).
    pub name: String,
    pub target: ObjectId,
}

/// The refs to go to: the current branch first, then the local branches,
/// the remote ones and the tags, each in git's order. Remote branches and
/// tags only when the tab shows them; never `origin/HEAD`, which is only a
/// label.
pub fn ref_choices(refs: &Refs, remotes: bool, tags: bool) -> Vec<RefChoice> {
    let current = refs.head_branch.as_deref();
    let rank = |kind: RefKind, name: &str| match kind {
        RefKind::Branch if Some(name) == current => Some(0),
        RefKind::Branch => Some(1),
        RefKind::Remote if remotes => Some(2),
        RefKind::Tag if tags => Some(3),
        _ => None,
    };
    let mut out: Vec<(u8, RefChoice)> = refs
        .refs
        .iter()
        .filter_map(|r| {
            rank(r.kind, &r.name).map(|k| {
                (
                    k,
                    RefChoice {
                        kind: r.kind,
                        name: r.name.clone(),
                        target: r.target,
                    },
                )
            })
        })
        .collect();
    // Stable: git's order within each kind.
    out.sort_by_key(|(k, _)| *k);
    out.into_iter().map(|(_, c)| c).collect()
}

/// The refs whose name matches `query`.
pub fn filter_refs(choices: &[RefChoice], query: &str) -> Vec<RefChoice> {
    choices
        .iter()
        .filter(|c| matches(query, &[&c.name]))
        .cloned()
        .collect()
}

/// A code review that "Resume a Review…" and "End a Review…" offer (PRD 03,
/// stories 11 and 12).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewChoice {
    /// Its key in `state.json`.
    pub key: String,
    /// The short hash, or "a1b2c3d4 ↔ e5f6a7b8" for a comparison.
    pub name: String,
    /// The full hashes, so that a longer hash typed finds it too.
    pub hashes: Vec<String>,
    /// The subject, or both of a comparison.
    pub subjects: Vec<String>,
    /// "n of m", as saved.
    pub done: usize,
    pub total: usize,
    /// Seconds since the Unix epoch.
    pub last_active: u64,
}

/// The reviews of a repo for the second step, the most recent activity
/// first.
pub fn review_choices(reviews: &BTreeMap<String, Review>) -> Vec<ReviewChoice> {
    review::by_activity(reviews)
        .into_iter()
        .map(|r| {
            let ids = match r.id {
                ReviewId::Commit(id) => vec![id],
                ReviewId::Compare { from, to } => vec![from, to],
            };
            let hashes: Vec<String> = ids.iter().map(ToString::to_string).collect();
            let name = hashes
                .iter()
                .map(|h| &h[..8])
                .collect::<Vec<_>>()
                .join(" ↔ ");
            let (done, total) = r.saved_progress();
            ReviewChoice {
                key: r.key(),
                name,
                hashes,
                subjects: r.subjects.clone(),
                done,
                total,
                last_active: r.last_active,
            }
        })
        .collect()
}

/// The reviews whose hash or subject matches `query`.
pub fn filter_reviews(choices: &[ReviewChoice], query: &str) -> Vec<ReviewChoice> {
    choices
        .iter()
        .filter(|c| {
            let texts: Vec<&str> = c
                .hashes
                .iter()
                .chain(&c.subjects)
                .map(String::as_str)
                .collect();
            matches(query, &texts)
        })
        .cloned()
        .collect()
}

/// The refs grouped as the second step shows them.
fn ref_sections(choices: Vec<RefChoice>) -> Vec<(RefKind, Vec<RefChoice>)> {
    let mut out: Vec<(RefKind, Vec<RefChoice>)> = Vec::new();
    for c in choices {
        match out.last_mut() {
            Some((kind, list)) if *kind == c.kind => list.push(c),
            _ => out.push((c.kind, vec![c])),
        }
    }
    out
}

/// What the palette shows.
enum Step {
    Commands {
        all: Vec<Section>,
        /// The subject of the commit selected, for its group.
        subject: Option<String>,
    },
    /// "Go to Branch or Tag…".
    Refs(Vec<RefChoice>),
    /// "Resume a Review…", or "End a Review…" with `end` (PRD 03, stories
    /// 11 and 12).
    Reviews { all: Vec<ReviewChoice>, end: bool },
}

/// What the palette opens on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PaletteStart {
    Commands,
    Refs,
    /// The reviews of the repo, to resume one or, with `end`, to end it.
    Reviews {
        end: bool,
    },
}

/// What was chosen in the palette.
enum Chosen {
    Command(Command),
    Ref(RefChoice),
    Review { key: String, end: bool },
}

/// The palette, inside a dialog of GPUI Kit. It hands what is chosen to the
/// workspace, which runs it as a menu or a shortcut would.
pub(crate) struct PaletteView {
    workspace: WeakEntity<Workspace>,
    state: Entity<CommandState>,
    step: Step,
    query: String,
}

impl PaletteView {
    pub(crate) fn new(
        workspace: WeakEntity<Workspace>,
        sections: Vec<Section>,
        subject: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            workspace,
            state: cx.new(|cx| CommandState::new(window, cx)),
            step: Step::Commands {
                all: sections,
                subject,
            },
            query: String::new(),
        }
    }

    pub(crate) fn focus(&self, window: &mut Window, cx: &mut App) {
        let state = self.state.clone();
        state.update(cx, |s, cx| s.focus(window, cx));
    }

    /// The second step: the refs, with the query cleared.
    pub(crate) fn show_refs(
        &mut self,
        choices: Vec<RefChoice>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step = Step::Refs(choices);
        self.query.clear();
        self.state.update(cx, |s, cx| s.set_query("", window, cx));
        cx.notify();
    }

    /// The second step of the reviews, with the query cleared.
    pub(crate) fn show_reviews(
        &mut self,
        choices: Vec<ReviewChoice>,
        end: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step = Step::Reviews { all: choices, end };
        self.query.clear();
        self.state.update(cx, |s, cx| s.set_query("", window, cx));
        cx.notify();
    }

    /// What `ix` is, among what shows now.
    fn chosen(&self, ix: IndexPath) -> Option<Chosen> {
        match &self.step {
            Step::Reviews { all, end } => (ix.section == 0)
                .then(|| filter_reviews(all, &self.query).into_iter().nth(ix.row))
                .flatten()
                .map(|c| Chosen::Review {
                    key: c.key,
                    end: *end,
                }),
            Step::Commands { all, .. } => {
                let row = *filter(all, &self.query).get(ix.section)?.rows.get(ix.row)?;
                (row.availability == Availability::Available)
                    .then_some(Chosen::Command(row.command))
            }
            Step::Refs(all) => ref_sections(filter_refs(all, &self.query))
                .into_iter()
                .nth(ix.section)?
                .1
                .into_iter()
                .nth(ix.row)
                .map(Chosen::Ref),
        }
    }

    fn confirmed(this: &WeakEntity<Self>, ix: IndexPath, window: &mut Window, cx: &mut App) {
        let Ok((Some(chosen), ws)) = this.read_with(cx, |p, _| (p.chosen(ix), p.workspace.clone()))
        else {
            return;
        };
        let Some(ws) = ws.upgrade() else { return };
        match chosen {
            Chosen::Command(Command::GoToRef) => {
                ws.update(cx, |ws, _| ws.remember_command(Command::GoToRef));
                let choices = ws.read(cx).ref_choices(cx);
                let _ = this.update(cx, |p, cx| p.show_refs(choices, window, cx));
            }
            Chosen::Command(c @ (Command::ResumeReview | Command::EndReviewFrom)) => {
                ws.update(cx, |ws, _| ws.remember_command(c));
                let choices = ws.read(cx).review_choices(cx);
                let end = c == Command::EndReviewFrom;
                let _ = this.update(cx, |p, cx| p.show_reviews(choices, end, window, cx));
            }
            Chosen::Command(c) => {
                // The dialog gives the focus back first, so that what the
                // command opens keeps it.
                window.close_dialog(cx);
                ws.update(cx, |ws, cx| {
                    ws.remember_command(c);
                    ws.command(c, window, cx);
                });
            }
            Chosen::Ref(r) => {
                window.close_dialog(cx);
                ws.update(cx, |ws, cx| ws.go_to_ref(r, window, cx));
            }
            Chosen::Review { key, end } => {
                window.close_dialog(cx);
                ws.update(cx, |ws, cx| ws.review_chosen(&key, end, window, cx));
            }
        }
    }
}

/// The title of a group.
fn heading_text(heading: Heading, subject: Option<&str>) -> SharedString {
    match heading {
        Heading::Recent => tr!("palette.heading.recent"),
        Heading::Group(Group::Global) => tr!("palette.heading.global"),
        Heading::Group(Group::Repository) => tr!("palette.heading.repository"),
        Heading::Group(Group::Commit) => match subject {
            Some(s) => tr!("palette.heading.commit", subject = s),
            None => tr!("palette.heading.commit_plain"),
        },
        Heading::Group(Group::Operation) => tr!("palette.heading.operation"),
        Heading::Group(Group::Review) => tr!("palette.heading.review"),
        Heading::Group(_) => SharedString::default(),
    }
}

fn ref_heading(kind: RefKind) -> SharedString {
    match kind {
        RefKind::Branch => tr!("palette.refs.branches"),
        RefKind::Remote | RefKind::RemoteHead => tr!("palette.refs.remotes"),
        RefKind::Tag => tr!("palette.refs.tags"),
    }
}

/// A row of a command: its label and, on the right, its shortcut or, when
/// it waits, why (story 12). One that waits is disabled: it cannot run.
fn command_item(row: Row) -> CommandItem {
    let label = row.command.label();
    let text = label.clone();
    let id = SharedString::from(format!("palette:{}", row.command.action().name()));
    let blocked = match row.availability {
        Availability::Blocked(b) => Some(b.reason()),
        _ => None,
    };
    let disabled = blocked.is_some();
    CommandItem::new()
        .label(label)
        .disabled(disabled)
        .child(move |window, cx| {
            let muted = cx.theme().muted_foreground;
            let right = match &blocked {
                Some(reason) => div()
                    .flex_none()
                    .text_xs()
                    .text_color(muted)
                    .child(reason.clone())
                    .into_any_element(),
                None => {
                    match Kbd::binding_for_action(row.command.action().as_ref(), None, window) {
                        Some(k) => k.into_any_element(),
                        None => div().into_any_element(),
                    }
                }
            };
            h_flex()
                .id(id.clone())
                .test_support()
                .flex_1()
                .min_w_0()
                .gap_2()
                .items_center()
                .child(div().flex_1().min_w_0().truncate().child(text.clone()))
                .child(right)
        })
}

fn ref_item(choice: RefChoice) -> CommandItem {
    let id = SharedString::from(format!("palette-ref:{}", choice.name));
    let name = SharedString::from(choice.name);
    let text = name.clone();
    CommandItem::new().label(name).child(move |_, _| {
        div()
            .id(id.clone())
            .test_support()
            .flex_1()
            .min_w_0()
            .truncate()
            .child(text.clone())
    })
}

/// A row of a review (PRD 03, story 11): its hash or hashes, its subject or
/// subjects, and on the right "3 of 12" and the last activity.
fn review_item(choice: ReviewChoice, now: u64) -> CommandItem {
    let id = SharedString::from(format!("palette-review:{}", choice.key));
    let name = SharedString::from(choice.name);
    let subjects = SharedString::from(choice.subjects.join(" ↔ "));
    let progress = tr!(
        "review.progress_short",
        done = crate::i18n::format_number(choice.done),
        total = crate::i18n::format_number(choice.total)
    );
    let ago = SharedString::from(crate::labels::format_date(
        i64::try_from(choice.last_active).unwrap_or(i64::MAX),
        &jiff::tz::TimeZone::UTC,
        ramal_core::settings::DateFormat::Relative,
        i64::try_from(now).unwrap_or(i64::MAX),
    ));
    let text = name.clone();
    CommandItem::new().label(name).child(move |_, cx| {
        let muted = cx.theme().muted_foreground;
        h_flex()
            .id(id.clone())
            .test_support()
            .flex_1()
            .min_w_0()
            .gap_2()
            .items_center()
            .child(
                div()
                    .flex_none()
                    .font_family("monospace")
                    .text_color(muted)
                    .child(text.clone()),
            )
            .child(div().flex_1().min_w_0().truncate().child(subjects.clone()))
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(muted)
                    .child(format!("{progress} · {ago}")),
            )
    })
}

impl Render for PaletteView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let on_query = {
            let this = this.clone();
            move |q: &str, _: &mut Window, cx: &mut App| {
                let q = q.to_string();
                let _ = this.update(cx, |p, cx| {
                    p.query = q;
                    cx.notify();
                });
            }
        };
        let muted = cx.theme().muted_foreground;
        let mut list = CommandList::new(&self.state)
            .large()
            .bordered(false)
            .filterable(false)
            .max_h(px(440.))
            .on_query(on_query)
            .on_confirm(move |ix, window, cx| Self::confirmed(&this, ix, window, cx))
            .empty(move |_, _, _| {
                div()
                    .py_6()
                    .w_full()
                    .text_center()
                    .text_sm()
                    .text_color(muted)
                    .child(tr!("palette.empty"))
            });
        match &self.step {
            Step::Commands { all, subject } => {
                list = list.placeholder(tr!("palette.placeholder"));
                for s in filter(all, &self.query) {
                    list = list.group(
                        CommandGroup::new()
                            .label(heading_text(s.heading, subject.as_deref()))
                            .items(s.rows.into_iter().map(command_item)),
                    );
                }
            }
            Step::Refs(all) => {
                list = list.placeholder(tr!("palette.refs.placeholder"));
                for (kind, refs) in ref_sections(filter_refs(all, &self.query)) {
                    list = list.group(
                        CommandGroup::new()
                            .label(ref_heading(kind))
                            .items(refs.into_iter().map(ref_item)),
                    );
                }
            }
            Step::Reviews { all, end } => {
                list = list.placeholder(if *end {
                    tr!("palette.reviews.placeholder_end")
                } else {
                    tr!("palette.reviews.placeholder")
                });
                let shown = filter_reviews(all, &self.query);
                if !shown.is_empty() {
                    let now = review::now();
                    list = list.group(
                        CommandGroup::new()
                            .label(tr!("palette.reviews.heading"))
                            .items(shown.into_iter().map(|c| review_item(c, now))),
                    );
                }
            }
        }
        div()
            .id(match self.step {
                Step::Commands { .. } => "palette",
                Step::Refs(_) => "palette-refs",
                Step::Reviews { end: false, .. } => "palette-reviews",
                Step::Reviews { end: true, .. } => "palette-reviews-end",
            })
            .test_support()
            .w_full()
            .child(list)
    }
}
