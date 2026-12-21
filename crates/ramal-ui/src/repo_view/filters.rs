//! What a repo shows (PRD stories 15, 22, 23 and 49; PRD 02, stories
//! 16-26): the bar over the list, with the branch filter and the remote
//! branches box; what View hides, the order and first parent; the columns
//! that can hide, and the preferences applied to an open view.

use std::rc::Rc;

use gpui_kit::component::IndexPath;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::combobox::{Combobox, ComboboxEvent, ComboboxState};
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::searchable_list::{
    SearchableListChange, SearchableListDelegate, SearchableListItem,
};
use ramal_core::filter::{is_pattern, pattern_matches};
use ramal_core::watch::Change;
use ramal_core::{BranchFilter, FilterItem, LogOrder};
use ramal_git::{RefKind, Refs};

use super::*;
use crate::i18n::tr;
use crate::labels::filter_summary;

/// What a row of the branch filter stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Entry {
    All,
    Item(FilterItem),
    /// "Add Pattern «…»" for what is typed in the field.
    AddPattern(String),
}

type Remove = Rc<dyn Fn(&mut Window, &mut App)>;

/// A row of the branch filter.
#[derive(Clone)]
pub(super) struct BranchItem {
    entry: Entry,
    title: SharedString,
    /// The ✕ of a pattern, which deletes it from the repo.
    remove: Option<Remove>,
}

impl SearchableListItem for BranchItem {
    type Value = Entry;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn value(&self) -> &Entry {
        &self.entry
    }

    fn render(&self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        h_flex()
            .w_full()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(self.title.clone()),
            )
            .when_some(self.remove.clone(), |d, remove| {
                let id = SharedString::from(format!("remove-pattern:{}", self.title));
                d.child(
                    div()
                        .id(id)
                        .test_support()
                        .flex_none()
                        .px_1()
                        .rounded_sm()
                        .text_color(muted)
                        .hover(|s| s.text_color(cx.theme().foreground))
                        .child("✕")
                        .tooltip(|window, cx| {
                            Tooltip::new(tr!("filter.remove_pattern")).build(window, cx)
                        })
                        // Before the row sees the press: ✕ does not tick it.
                        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            cx.stop_propagation();
                            remove(window, cx);
                        }),
                )
            })
    }
}

/// The rows of the filter: All, the current branch, the patterns, the
/// local branches (the current one first) and the remote ones. Typing
/// narrows them; a pattern also offers to add it.
pub(super) struct BranchList {
    items: Vec<BranchItem>,
    matched: Vec<usize>,
    add: Option<BranchItem>,
}

impl BranchList {
    fn new(items: Vec<BranchItem>) -> Self {
        let matched = (0..items.len()).collect();
        Self {
            items,
            matched,
            add: None,
        }
    }

    fn rows(&self) -> impl Iterator<Item = &BranchItem> {
        self.add
            .iter()
            .chain(self.matched.iter().map(|&i| &self.items[i]))
    }

    fn all_item(&self) -> Option<(IndexPath, BranchItem)> {
        let i = self.items.iter().position(|i| i.entry == Entry::All)?;
        Some((IndexPath::default().row(i), self.items[i].clone()))
    }
}

impl SearchableListDelegate for BranchList {
    type Item = BranchItem;

    fn items_count(&self, _: usize) -> usize {
        self.rows().count()
    }

    fn item(&self, ix: IndexPath) -> Option<&BranchItem> {
        self.rows().nth(ix.row)
    }

    fn position<V>(&self, value: &V) -> Option<IndexPath>
    where
        BranchItem: SearchableListItem<Value = V>,
        V: PartialEq,
    {
        self.rows()
            .position(|i| i.value() == value)
            .map(|r| IndexPath::default().row(r))
    }

    fn perform_search(&mut self, query: &str, _: &mut Window, _: &mut App) -> Task<()> {
        let q = query.trim();
        let lower = q.to_lowercase();
        let glob = is_pattern(q);
        self.matched = (0..self.items.len())
            .filter(|&i| {
                let item = &self.items[i];
                q.is_empty()
                    || item.title.to_lowercase().contains(&lower)
                    || (glob
                        && matches!(item.entry, Entry::Item(FilterItem::Branch(_)))
                        && pattern_matches(q, &item.title))
            })
            .collect();
        let saved = Entry::Item(FilterItem::Pattern(q.to_string()));
        self.add = (glob && !self.items.iter().any(|i| i.entry == saved)).then(|| BranchItem {
            entry: Entry::AddPattern(q.to_string()),
            title: tr!("filter.add_pattern", pattern = q),
            remove: None,
        });
        Task::ready(())
    }

    /// Ticking a branch unticks All, ticking All unticks the rest, and with
    /// nothing ticked it is All again (story 16). "Add Pattern" ticks the
    /// new pattern.
    fn on_will_change(
        &mut self,
        selection: &mut Vec<(IndexPath, BranchItem)>,
        changes: &[SearchableListChange],
    ) {
        let all = self.all_item();
        for change in changes {
            match *change {
                SearchableListChange::Select { index } => {
                    let Some(item) = self.item(index).cloned() else {
                        continue;
                    };
                    let item = match item.entry {
                        Entry::AddPattern(p) => BranchItem {
                            entry: Entry::Item(FilterItem::Pattern(p.clone())),
                            title: p.into(),
                            remove: None,
                        },
                        _ => item,
                    };
                    if item.entry == Entry::All {
                        selection.clear();
                    } else {
                        selection.retain(|(_, s)| s.entry != Entry::All);
                    }
                    if !selection.iter().any(|(_, s)| s.entry == item.entry) {
                        selection.push((index, item));
                    }
                }
                SearchableListChange::Deselect { index } => {
                    if let Some(item) = self.item(index) {
                        let entry = item.entry.clone();
                        selection.retain(|(_, s)| s.entry != entry);
                    } else {
                        selection.retain(|(ix, _)| *ix != index);
                    }
                }
            }
        }
        if selection.is_empty()
            && let Some(all) = all
        {
            selection.push(all);
        }
    }
}

/// What the picker lists and has ticked, without the window: it is built
/// when a history loads, and the picker follows on the next frame.
#[derive(Clone, Debug, Default, PartialEq)]
struct PickerModel {
    rows: Vec<(Entry, SharedString)>,
    ticked: Vec<Entry>,
}

pub(super) struct BranchPicker {
    state: Entity<ComboboxState<BranchList>>,
    shown: PickerModel,
    loaded: PickerModel,
    /// The list is open: it is not rebuilt under the pointer.
    open: bool,
    view: WeakEntity<RepoView>,
    _sub: Subscription,
}

impl BranchPicker {
    pub(super) fn new(window: &mut Window, cx: &mut Context<RepoView>) -> Self {
        let view = cx.entity().downgrade();
        let state = cx.new(|cx| {
            ComboboxState::new(BranchList::new(Vec::new()), Vec::new(), window, cx)
                .multiple(true)
                .searchable(true)
        });
        let sub = cx.subscribe(
            &state,
            |this, _, e: &ComboboxEvent<BranchList>, cx| match e {
                ComboboxEvent::Change(_) => this.filter.open = true,
                ComboboxEvent::Confirm(ticked) => {
                    this.filter.open = false;
                    this.picked(ticked.clone(), cx);
                }
            },
        );
        Self {
            state,
            shown: PickerModel::default(),
            // Rebuilt for the first frame.
            loaded: PickerModel {
                rows: vec![(Entry::All, tr!("filter.all"))],
                ticked: vec![Entry::All],
            },
            open: false,
            view,
            _sub: sub,
        }
    }
}

/// The rows of the filter for these refs and saved patterns.
fn picker_rows(refs: &Refs, patterns: &[String]) -> Vec<(Entry, SharedString)> {
    let mut rows = vec![
        (Entry::All, tr!("filter.all")),
        (Entry::Item(FilterItem::Current), tr!("filter.current")),
    ];
    rows.extend(patterns.iter().map(|p| {
        (
            Entry::Item(FilterItem::Pattern(p.clone())),
            p.clone().into(),
        )
    }));
    let mut branches: Vec<_> = refs
        .refs
        .iter()
        .filter(|r| matches!(r.kind, RefKind::Branch | RefKind::Remote))
        .collect();
    let current = |r: &ramal_git::GitRef| {
        r.kind == RefKind::Branch && Some(&r.name) == refs.head_branch.as_ref()
    };
    branches.sort_by(|a, b| {
        (!current(a), a.kind as u8, &a.name).cmp(&(!current(b), b.kind as u8, &b.name))
    });
    rows.extend(branches.into_iter().filter_map(|r| {
        Some((
            Entry::Item(FilterItem::Branch(r.branch_name()?)),
            r.name.clone().into(),
        ))
    }));
    rows
}

fn ticked(filter: &BranchFilter) -> Vec<Entry> {
    if filter.is_all() {
        vec![Entry::All]
    } else {
        filter.items().iter().cloned().map(Entry::Item).collect()
    }
}

impl RepoView {
    /// The branch filter as it last loaded: without the branches that were
    /// gone, and all of them when nothing it named was there.
    pub fn filter(&self) -> &BranchFilter {
        &self.config.history.branch
    }

    /// The refs the history starts from by their full names (or `HEAD`);
    /// empty when it shows all of them.
    pub fn tips(&self) -> Vec<String> {
        self.history
            .as_ref()
            .map(|h| h.tips().to_vec())
            .unwrap_or_default()
    }

    /// The branch patterns saved in this repo (story 17).
    pub fn patterns(&self) -> &[String] {
        &self.patterns
    }

    /// Whether the repo has a filter of its own (story 25): until one is
    /// picked, it opens as `only_current_branch` says.
    pub fn filter_chosen(&self) -> bool {
        self.filter_chosen
    }

    /// The `origin/HEAD` labels are hidden (story 19).
    pub fn hides_remote_head(&self) -> bool {
        self.hide_remote_head
    }

    pub fn config(&self) -> &ViewConfig {
        &self.config
    }

    /// What View ticks while this tab is on screen.
    pub(crate) fn view_checks(&self) -> crate::menus::ViewChecks {
        let h = &self.config.history;
        crate::menus::ViewChecks {
            remotes: h.remotes,
            tags: h.tags,
            stashes: h.stashes,
            remote_head: !self.hide_remote_head,
            order: h.order,
            first_parent: h.first_parent,
        }
    }

    /// The list closed with these rows ticked.
    fn picked(&mut self, ticked: Vec<Entry>, cx: &mut Context<Self>) {
        let mut items = Vec::new();
        for e in ticked {
            if let Entry::Item(item) = e {
                if let FilterItem::Pattern(p) = &item
                    && !self.patterns.contains(p)
                {
                    self.patterns.push(p.clone());
                }
                items.push(item);
            }
        }
        // The new patterns get their rows.
        self.filter.loaded.rows = match &self.history {
            Some(h) => picker_rows(h.refs(), &self.patterns),
            None => self.filter.loaded.rows.clone(),
        };
        self.show_filter(BranchFilter::new(items), cx);
    }

    /// Loads with another branch filter, which the repo remembers.
    pub fn show_filter(&mut self, filter: BranchFilter, cx: &mut Context<Self>) {
        self.filter.loaded.ticked = ticked(&filter);
        self.filter_chosen = true;
        let changed = self.config.history.branch != filter;
        self.config.history.branch = filter;
        cx.emit(RepoViewEvent::Loads);
        if changed {
            self.reload(true, cx);
        }
        cx.notify();
    }

    /// The ✕ of a pattern: it goes from the repo, and from the filter.
    pub fn remove_pattern(&mut self, pattern: &str, cx: &mut Context<Self>) {
        self.patterns.retain(|p| p != pattern);
        if let Some(h) = &self.history {
            self.filter.loaded.rows = picker_rows(h.refs(), &self.patterns);
        }
        let filter = self.config.history.branch.without_pattern(pattern);
        self.show_filter(filter, cx);
    }

    pub(crate) fn toggle_remotes(&mut self, cx: &mut Context<Self>) {
        let remotes = !self.config.history.remotes;
        self.config.history.remotes = remotes;
        cx.emit(RepoViewEvent::HideRemotes(!remotes));
        self.reload(true, cx);
    }

    /// View → Tags (story 18).
    pub(crate) fn toggle_tags(&mut self, cx: &mut Context<Self>) {
        self.config.history.tags = !self.config.history.tags;
        self.loads_changed(cx);
    }

    /// View → Stashes (story 18).
    pub(crate) fn toggle_stashes(&mut self, cx: &mut Context<Self>) {
        self.config.history.stashes = !self.config.history.stashes;
        self.loads_changed(cx);
    }

    /// View → Order (story 21).
    pub(crate) fn set_order(&mut self, order: LogOrder, cx: &mut Context<Self>) {
        if self.config.history.order != order {
            self.config.history.order = order;
            self.loads_changed(cx);
        }
    }

    /// View → First Parent (story 23).
    pub(crate) fn toggle_first_parent(&mut self, cx: &mut Context<Self>) {
        self.config.history.first_parent = !self.config.history.first_parent;
        self.loads_changed(cx);
    }

    /// View → `origin/HEAD` (story 19): only the labels, without loading.
    pub(crate) fn toggle_remote_head(&mut self, cx: &mut Context<Self>) {
        self.hide_remote_head = !self.hide_remote_head;
        cx.emit(RepoViewEvent::Loads);
        cx.notify();
    }

    fn loads_changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(RepoViewEvent::Loads);
        self.reload(true, cx);
    }

    /// The filter stays on what loaded: a branch that is gone leaves it
    /// (story 25), and the repo forgets it too.
    pub(super) fn filter_loaded(&mut self, h: &History, cx: &mut Context<Self>) {
        let loaded = h.filter().clone();
        if self.config.history.branch != loaded {
            self.config.history.branch = loaded;
            if self.filter_chosen {
                cx.emit(RepoViewEvent::Loads);
            }
        }
        self.filter.loaded = PickerModel {
            rows: picker_rows(h.refs(), &self.patterns),
            ticked: ticked(&self.config.history.branch),
        };
    }

    pub(super) fn sync_branch_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let f = &mut self.filter;
        if f.shown == f.loaded || f.open {
            return;
        }
        let model = f.loaded.clone();
        let view = f.view.clone();
        let items: Vec<BranchItem> = model
            .rows
            .iter()
            .map(|(entry, title)| BranchItem {
                entry: entry.clone(),
                title: title.clone(),
                remove: match entry {
                    Entry::Item(FilterItem::Pattern(p)) => {
                        let (p, view) = (p.clone(), view.clone());
                        Some(Rc::new(move |_: &mut Window, cx: &mut App| {
                            let _ = view.update(cx, |v, cx| v.remove_pattern(&p, cx));
                        }) as Remove)
                    }
                    _ => None,
                },
            })
            .collect();
        let new_rows = f.shown.rows != model.rows;
        f.state.update(cx, |s, cx| {
            if new_rows {
                s.set_items(BranchList::new(items), window, cx);
            }
            s.set_selected_values(&model.ticked, window, cx);
        });
        f.shown = model;
    }

    pub(super) fn render_filters(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let trigger_theme = theme.clone();
        h_flex()
            .id("filters")
            .flex_none()
            .w_full()
            .px_2()
            .py_1()
            .gap_4()
            .text_sm()
            .border_b_1()
            .border_color(theme.border)
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_color(theme.muted_foreground)
                            .child(tr!("filter.branch")),
                    )
                    .child(
                        div().id("branch-filter").test_support().w(px(260.)).child(
                            Combobox::new(&self.filter.state)
                                .small()
                                .search_placeholder(tr!("filter.search"))
                                .render_trigger(move |t, _, _| {
                                    let titles: Vec<SharedString> =
                                        t.selection().iter().map(|(_, i)| i.title()).collect();
                                    let titles: Vec<&str> =
                                        titles.iter().map(SharedString::as_ref).collect();
                                    let all = tr!("filter.all");
                                    let more = |n: usize| tr!("filter.more", count = n).to_string();
                                    h_flex()
                                        .id("branch-filter-summary")
                                        .test_support()
                                        .w_full()
                                        .h(px(24.))
                                        .px_2()
                                        .gap_1()
                                        .rounded_md()
                                        .border_1()
                                        .border_color(trigger_theme.input)
                                        .bg(trigger_theme.background)
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .truncate()
                                                .child(filter_summary(&titles, &all, more)),
                                        )
                                        .child(
                                            div()
                                                .text_color(trigger_theme.muted_foreground)
                                                .child("▾"),
                                        )
                                }),
                        ),
                    ),
            )
            .child(
                Checkbox::new("show-remotes")
                    .small()
                    .label(tr!("filter.remotes"))
                    .checked(self.config.history.remotes)
                    .on_click(cx.listener(|this, _: &bool, _, cx| this.toggle_remotes(cx))),
            )
            .child(div().flex_1())
            .child(self.render_fetch(cx))
            .child(self.render_sync(cx))
            .into_any_element()
    }

    pub(super) fn columns_shown(&self) -> VisibleColumns {
        self.visible_columns.unwrap_or(self.config.columns)
    }

    pub(super) fn sync_visible_columns(&mut self) {
        self.columns.set_visible(self.columns_shown());
    }

    fn show_columns(&mut self, v: VisibleColumns, cx: &mut Context<Self>) {
        self.visible_columns = Some(v);
        self.sync_visible_columns();
        cx.emit(RepoViewEvent::VisibleColumns(v));
        cx.notify();
    }

    /// The preferences changed: what they say applies to this view at once.
    pub fn apply_settings(&mut self, s: &Settings, cx: &mut Context<Self>) {
        let old = self.config.clone();
        self.config = old.clone().with_settings(s);
        self.sync_visible_columns();
        if old.show_uncommitted != s.show_uncommitted {
            if !s.show_uncommitted {
                if self.open_detail() == Some(DetailTarget::Uncommitted) {
                    self.close_detail(cx);
                }
                self.uncommitted = None;
                self.sync_list();
            } else {
                self.recount(cx);
            }
        }
        if old.messages != s.messages {
            self.build_message(cx);
            self.load_signature(cx);
        }
        if old.issue_linking != self.config.issue_linking {
            self.linking_changed(cx);
        }
        // The detail moves between its row and the bottom (PRD 02, story 31).
        if old.presentation.detail != s.presentation.detail
            && let Some(ix) = self.open.as_ref().and_then(|o| self.item_of(o.target))
        {
            self.list.remeasure_items(ix..ix + 1);
        }
        let pages = |c: &ViewConfig| (c.history.initial, c.history.more);
        if pages(&old) != pages(&self.config) {
            self.changed(Change::Refs, cx);
        }
        cx.notify();
    }
}

type SetColumn = fn(&mut VisibleColumns, bool);

/// The menu of the header: the columns that can hide, ticked when shown.
pub(super) fn columns_menu(
    menu: PopupMenu,
    now: VisibleColumns,
    view: WeakEntity<RepoView>,
) -> PopupMenu {
    let columns: [(SharedString, bool, SetColumn); 3] = [
        (tr!("column.date"), now.date, |v, on| v.date = on),
        (tr!("column.author"), now.author, |v, on| v.author = on),
        (tr!("column.commit"), now.commit, |v, on| v.commit = on),
    ];
    columns.into_iter().fold(menu, |menu, (label, on, set)| {
        let view = view.clone();
        menu.item(
            PopupMenuItem::new(label)
                .checked(on)
                .on_click(move |_, _, cx| {
                    let _ = view.update(cx, |v, cx| {
                        let mut columns = v.columns_shown();
                        set(&mut columns, !on);
                        v.show_columns(columns, cx);
                    });
                }),
        )
    })
}
