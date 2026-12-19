//! What a repo shows (PRD stories 15, 22, 23 and 49): the bar over the
//! list, with the branch filter and the remote branches box, the columns
//! that can hide, and the preferences applied to an open view.

use gpui_kit::component::IndexPath;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectState};
use ramal_core::BranchFilter;
use ramal_core::watch::Change;
use ramal_git::{RefKind, Refs};

use super::*;
use crate::i18n::tr;

/// A branch of the filter; without a name, all of them.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct BranchItem {
    /// Its full name (`refs/heads/main`), empty for all.
    name: SharedString,
    title: SharedString,
}

impl BranchItem {
    fn all() -> Self {
        Self {
            name: SharedString::default(),
            title: tr!("filter.all"),
        }
    }
}

impl SearchableListItem for BranchItem {
    type Value = SharedString;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn value(&self) -> &SharedString {
        &self.name
    }
}

/// The current branch first, then the other local ones and the remote ones.
fn branch_items(refs: &Refs) -> Vec<BranchItem> {
    let mut branches: Vec<_> = refs
        .refs
        .iter()
        .filter(|r| r.kind != RefKind::Tag)
        .collect();
    let current = |r: &ramal_git::GitRef| {
        r.kind == RefKind::Branch && Some(&r.name) == refs.head_branch.as_ref()
    };
    branches.sort_by(|a, b| {
        (!current(a), a.kind as u8, &a.name).cmp(&(!current(b), b.kind as u8, &b.name))
    });
    std::iter::once(BranchItem::all())
        .chain(branches.into_iter().filter_map(|r| {
            Some(BranchItem {
                name: r.branch_name()?.into(),
                title: r.name.clone().into(),
            })
        }))
        .collect()
}

pub(super) struct BranchPicker {
    state: Entity<SelectState<SearchableVec<BranchItem>>>,
    /// What `state` lists and has picked.
    shown: (Vec<BranchItem>, SharedString),
    /// What the last history loaded says; `state` follows on the next
    /// frame, since it needs the window.
    loaded: (Vec<BranchItem>, SharedString),
    _sub: Subscription,
}

impl BranchPicker {
    pub(super) fn new(window: &mut Window, cx: &mut Context<RepoView>) -> Self {
        let items = vec![BranchItem::all()];
        let state = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(items.clone()),
                Some(IndexPath::default()),
                window,
                cx,
            )
            .searchable(true)
        });
        let sub = cx.subscribe(
            &state,
            |this, _, e: &SelectEvent<SearchableVec<BranchItem>>, cx| {
                let SelectEvent::Confirm(Some(name)) = e else {
                    return;
                };
                // Until it loads, the picker stays on what was picked.
                this.filter.shown.1 = name.clone();
                this.filter.loaded.1 = name.clone();
                this.show_branch(
                    if name.is_empty() {
                        BranchFilter::All
                    } else {
                        BranchFilter::One(name.to_string())
                    },
                    cx,
                );
            },
        );
        let start = (items, SharedString::default());
        Self {
            state,
            shown: start.clone(),
            loaded: start,
            _sub: sub,
        }
    }
}

impl RepoView {
    /// The only branch shown, by its full name; `None` when all are.
    pub fn branch(&self) -> Option<&str> {
        self.history.as_ref()?.branch()
    }

    pub fn config(&self) -> &ViewConfig {
        &self.config
    }

    fn show_branch(&mut self, branch: BranchFilter, cx: &mut Context<Self>) {
        if self.config.history.branch == branch {
            return;
        }
        self.config.history.branch = branch;
        self.refresh(cx);
    }

    pub(crate) fn toggle_remotes(&mut self, cx: &mut Context<Self>) {
        let remotes = !self.config.history.remotes;
        self.config.history.remotes = remotes;
        cx.emit(RepoViewEvent::HideRemotes(!remotes));
        self.refresh(cx);
    }

    /// The branch that was asked for may be gone, and "the current one"
    /// is the one at the time of opening: the filter stays on what loaded.
    pub(super) fn filter_loaded(&mut self, h: &History) {
        self.config.history.branch = match h.branch() {
            Some(b) => BranchFilter::One(b.to_string()),
            None => BranchFilter::All,
        };
        self.filter.loaded = (
            branch_items(h.refs()),
            h.branch().unwrap_or_default().to_string().into(),
        );
    }

    pub(super) fn sync_branch_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let f = &mut self.filter;
        if f.shown == f.loaded {
            return;
        }
        let (items, picked) = f.loaded.clone();
        let new_items = f.shown.0 != items;
        f.state.update(cx, |s, cx| {
            if new_items {
                s.set_items(SearchableVec::new(items), window, cx);
            }
            s.set_selected_value(&picked, window, cx);
        });
        f.shown = f.loaded.clone();
    }

    pub(super) fn render_filters(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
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
                            Select::new(&self.filter.state)
                                .small()
                                .accessibility_label(tr!("filter.branch"))
                                .search_placeholder(tr!("filter.search")),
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
