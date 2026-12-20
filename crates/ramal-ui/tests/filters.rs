//! What each repo shows (PRD stories 15, 22 and 23; PRD 02, stories
//! 16-26): the branch filter and the remote branches box over the list,
//! what View hides, the order and first parent, and the columns hidden
//! from the menu of the header.

mod support;
use ramal_core::settings::{Settings, SettingsFile, VisibleColumns};
use ramal_core::{BranchFilter, FilterItem, LogOrder};
use support::*;

/// `main` (HEAD), `topic` and a commit that only `origin/feature` has.
fn remote_repo() -> TestRepo {
    let mut t = repo();
    t.git(&["checkout", "-q", "-b", "tmp"]);
    let c = t.commit("remote work");
    t.remote_branch("feature", &c);
    t.checkout("main");
    t.git(&["branch", "-q", "-D", "tmp"]);
    t
}

fn wait_rows(cx: &mut TestAppContext, o: &Open, rows: usize) {
    let v = view(o, cx);
    wait_until(cx, o, &format!("{rows} rows"), |_, cx| {
        v.read(cx).history_len() == rows
    });
}

/// Ticks or unticks in the branch filter the first row that matches
/// `text`, and closes the list.
fn pick_branch(cx: &mut TestAppContext, o: &Open, text: &str) {
    act(cx, o, |w, cx| w.click("branch-filter", cx));
    act(cx, o, |w, cx| w.input(text, cx));
    act(cx, o, |w, cx| w.press("enter", cx));
    act(cx, o, |w, cx| w.press("escape", cx));
}

fn filter(cx: &mut TestAppContext, o: &Open) -> BranchFilter {
    view(o, cx).read_with(cx, |v, _| v.filter().clone())
}

fn branch(name: &str) -> FilterItem {
    FilterItem::Branch(name.to_string())
}

fn wait_filter(cx: &mut TestAppContext, o: &Open, f: BranchFilter, rows: usize) {
    let v = view(o, cx);
    wait_until(cx, o, &format!("{f:?} with {rows} rows"), |_, cx| {
        let v = v.read(cx);
        v.filter() == &f && v.history_len() == rows
    });
}

/// Runs a command of the menus on the window.
fn dispatch(cx: &mut TestAppContext, o: &Open, action: impl gpui_kit::Action) {
    act(cx, o, |w, cx| w.dispatch_action(Box::new(action), cx));
}

#[gpui_kit::test]
fn one_branch_several_or_all_of_them(cx: &mut TestAppContext) {
    let mut t = remote_repo();
    let o = open(cx, t.path());
    // first, topic work, main work, remote work.
    wait_rows(cx, &o, 4);
    assert!(filter(cx, &o).is_all());

    pick_branch(cx, &o, "topic");
    wait_filter(cx, &o, BranchFilter::branch("refs/heads/topic"), 2);

    // It stays after a refresh.
    t.checkout("topic");
    t.commit("more topic");
    act(cx, &o, |w, cx| w.click("refresh", cx));
    wait_rows(cx, &o, 3);

    // A second branch adds its commits.
    pick_branch(cx, &o, "origin/feature");
    wait_filter(
        cx,
        &o,
        BranchFilter::new([
            branch("refs/heads/topic"),
            branch("refs/remotes/origin/feature"),
        ]),
        5,
    );
    wait_for_label(cx, &o, "remote", "origin/feature");

    // Unticking one leaves the other.
    pick_branch(cx, &o, "topic");
    wait_filter(
        cx,
        &o,
        BranchFilter::branch("refs/remotes/origin/feature"),
        3,
    );

    // All unticks the rest.
    pick_branch(cx, &o, "Show All");
    wait_filter(cx, &o, BranchFilter::all(), 5);
    // The repo remembers what was picked.
    let saved = o.store.load().repo(t.path()).unwrap().filter.clone();
    assert_eq!(saved, Some(BranchFilter::all()));
}

#[gpui_kit::test]
fn a_pattern_is_added_from_the_field_and_removed_with_its_cross(cx: &mut TestAppContext) {
    let mut t = remote_repo();
    t.branch("release/1");
    let o = open(cx, t.path());
    wait_rows(cx, &o, 4);

    pick_branch(cx, &o, "release/*");
    let pattern = FilterItem::Pattern("release/*".into());
    wait_filter(cx, &o, BranchFilter::new([pattern.clone()]), 2);
    let state = o.store.load().repo(t.path()).cloned().unwrap();
    assert_eq!(state.patterns, ["release/*"]);
    assert_eq!(state.filter, Some(BranchFilter::new([pattern.clone()])));

    // A new branch that matches shows on the next load.
    t.checkout("topic");
    t.git(&["checkout", "-q", "-b", "release/2"]);
    t.commit("release 2 work");
    t.checkout("main");
    act(cx, &o, |w, cx| w.click("refresh", cx));
    wait_rows(cx, &o, 4);
    let v = view(&o, cx);
    let tips = v.read_with(cx, |v, _| v.tips());
    assert_eq!(tips, ["refs/heads/release/1", "refs/heads/release/2"]);

    // ✕ deletes it, and the filter goes back to all of them.
    act(cx, &o, |w, cx| w.click("branch-filter", cx));
    let cross = id("remove-pattern:release/*");
    wait_until(cx, &o, "the cross", |w, _| {
        w.try_find(cross.clone()).is_some()
    });
    act(cx, &o, |w, cx| w.click(cross.clone(), cx));
    act(cx, &o, |w, cx| w.press("escape", cx));
    wait_filter(cx, &o, BranchFilter::all(), 5);
    assert!(o.store.load().repo(t.path()).unwrap().patterns.is_empty());
}

#[gpui_kit::test]
fn the_filter_goes_back_to_all_when_its_branch_is_deleted(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    wait_rows(cx, &o, 3);
    pick_branch(cx, &o, "topic");
    wait_rows(cx, &o, 2);
    t.git(&["branch", "-D", "topic"]);
    act(cx, &o, |w, cx| w.click("refresh", cx));
    let v = view(&o, cx);
    wait_until(cx, &o, "all the branches", |_, cx| {
        v.read(cx).filter().is_all()
    });
    // And the repo forgets it.
    let o2 = o.store.clone();
    wait_until(cx, &o, "saved", |_, _| {
        o2.load().repo(t.path()).unwrap().filter == Some(BranchFilter::all())
    });
}

#[gpui_kit::test]
fn remote_branches_show_until_hidden_and_the_repo_remembers(cx: &mut TestAppContext) {
    let t = remote_repo();
    let o = open(cx, t.path());
    wait_rows(cx, &o, 4);
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("show-remotes").checked(), Some(true));
        w.click("show-remotes", cx);
    });
    wait_rows(cx, &o, 3);
    assert!(o.store.load().repo(t.path()).unwrap().hide_remotes);

    // As after restarting Ramal.
    let (store, dir) = (o.store.clone(), o._state);
    let o = open_with(cx, t.path(), store, dir);
    wait_rows(cx, &o, 3);
    act(cx, &o, |w, cx| {
        assert_eq!(w.find("show-remotes").checked(), Some(false));
        w.click("show-remotes", cx);
    });
    wait_rows(cx, &o, 4);
}

#[gpui_kit::test]
fn hiding_the_remotes_leaves_a_remote_branch(cx: &mut TestAppContext) {
    let t = remote_repo();
    let o = open(cx, t.path());
    wait_rows(cx, &o, 4);
    pick_branch(cx, &o, "origin/feature");
    wait_filter(
        cx,
        &o,
        BranchFilter::branch("refs/remotes/origin/feature"),
        3,
    );
    act(cx, &o, |w, cx| w.click("show-remotes", cx));
    wait_filter(cx, &o, BranchFilter::all(), 3);
}

#[gpui_kit::test]
fn a_repo_can_open_with_only_its_current_branch_which_follows_head(cx: &mut TestAppContext) {
    let t = repo();
    let dir = tempfile::tempdir().unwrap();
    let store = StateFile::at(dir.path().join("state.json"));
    SettingsFile::at(dir.path().join("settings.toml"))
        .save(&Settings {
            only_current_branch: true,
            ..Settings::default()
        })
        .unwrap();
    let o = open_with(cx, t.path(), store, dir);
    wait_filter(cx, &o, BranchFilter::current(), 2);
    let v = view(&o, cx);
    assert_eq!(v.read_with(cx, |v, _| v.tips()), ["refs/heads/main"]);
    // Rama actual follows a checkout (PRD 02, story 16).
    t.checkout("topic");
    act(cx, &o, |w, cx| w.click("refresh", cx));
    wait_until(cx, &o, "the checkout", |_, cx| {
        v.read(cx).tips() == ["refs/heads/topic"]
    });
    assert_eq!(filter(cx, &o), BranchFilter::current());
    // Only for a repo without a filter of its own.
    assert_eq!(
        o.store.load().repo(t.path()).and_then(|r| r.filter.clone()),
        None
    );
}

#[gpui_kit::test]
fn view_hides_tags_and_stashes_orders_and_follows_first_parents_and_the_repo_remembers(
    cx: &mut TestAppContext,
) {
    let mut t = repo();
    // A tag only it reaches, a stash, a merge and origin/HEAD.
    t.git(&["checkout", "-q", "-b", "tmp"]);
    t.commit("tagged");
    t.tag("v1");
    t.checkout("main");
    t.git(&["branch", "-q", "-D", "tmp"]);
    t.merge(&["topic"], "merge topic");
    t.git(&["branch", "-q", "-D", "topic"]);
    t.write("a.txt", "a\n");
    t.git(&["add", "a.txt"]);
    t.stash("work", false);
    t.remote_branch("main", "main");
    t.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    ]);
    // stash, merge, tagged, main work, topic work, first.
    let o = open(cx, t.path());
    wait_rows(cx, &o, 6);
    wait_for_label(cx, &o, "remote-head", "origin/HEAD");
    let v = view(&o, cx);

    dispatch(cx, &o, ramal_ui::ToggleTags);
    wait_rows(cx, &o, 5);
    dispatch(cx, &o, ramal_ui::ToggleStashes);
    wait_rows(cx, &o, 4);
    dispatch(cx, &o, ramal_ui::ToggleFirstParent);
    // merge, main work, first.
    wait_rows(cx, &o, 3);
    dispatch(cx, &o, ramal_ui::OrderTopologically);
    wait_until(cx, &o, "the order", |_, cx| {
        v.read(cx).config().history.order == LogOrder::Topo
    });

    // origin/HEAD goes without loading again.
    let loads = v.read_with(cx, |v, _| v.loads());
    dispatch(cx, &o, ramal_ui::ToggleRemoteHead);
    act(cx, &o, |w, _| {
        assert!(w.try_find(label("remote-head", "origin/HEAD")).is_none());
        assert!(w.try_find(label("remote", "origin/main")).is_some());
    });
    assert_eq!(v.read_with(cx, |v, _| v.loads()), loads);

    let s = o.store.load().repo(t.path()).cloned().unwrap();
    assert!(s.hide_tags && s.hide_stashes && s.hide_remote_head && s.first_parent);
    assert_eq!(s.order, LogOrder::Topo);

    // As after restarting Ramal.
    let (store, dir) = (o.store.clone(), o._state);
    let o = open_with(cx, t.path(), store, dir);
    wait_rows(cx, &o, 3);
    let v = view(&o, cx);
    let h = v.read_with(cx, |v, _| v.config().history.clone());
    assert!(!h.tags && !h.stashes && h.first_parent);
    assert_eq!(h.order, LogOrder::Topo);
    act(cx, &o, |w, _| {
        assert!(w.try_find(label("remote-head", "origin/HEAD")).is_none());
    });
}

#[gpui_kit::test]
fn a_change_of_what_loads_keeps_the_open_commit(cx: &mut TestAppContext) {
    let t = remote_repo();
    let o = open(cx, t.path());
    wait_rows(cx, &o, 4);
    let v = view(&o, cx);
    // Open "topic work".
    let topic = t.rev_parse("topic");
    let hash = |v: &ramal_ui::RepoView, r| v.commit_id(r).map(|c| c.to_string());
    let row = (0..4)
        .find(|r| v.read_with(cx, |v, _| hash(v, *r)).as_ref() == Some(&topic))
        .unwrap();
    act(cx, &o, |w, cx| w.click(("row", row), cx));
    pick_branch(cx, &o, "topic");
    wait_filter(cx, &o, BranchFilter::branch("refs/heads/topic"), 2);
    let open = v.read_with(cx, |v, _| v.open_detail());
    assert_eq!(open, Some(ramal_ui::DetailTarget::Commit(0)));
    assert_eq!(v.read_with(cx, |v, _| hash(v, 0)), Some(topic));
}

#[gpui_kit::test]
fn columns_are_hidden_from_the_header_and_the_repo_remembers(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    wait_rows(cx, &o, 3);
    act(cx, &o, |w, cx| w.right_click("col-description", cx));
    wait_until(cx, &o, "the menu", |w, _| {
        w.try_find("popup-menu").is_some()
    });
    act(cx, &o, |w, cx| {
        let at = w.within("popup-menu").find_by_label("Author").bounds();
        click_point(w, at.center(), cx);
    });
    act(cx, &o, |w, _| {
        assert!(w.try_find("col-author").is_none());
        assert!(w.try_find("col-date").is_some() && w.try_find("col-commit").is_some());
    });
    let saved = o.store.load().repo(t.path()).unwrap().visible_columns;
    assert_eq!(
        saved,
        Some(VisibleColumns {
            author: false,
            ..VisibleColumns::default()
        })
    );

    let (store, dir) = (o.store.clone(), o._state);
    let o = open_with(cx, t.path(), store, dir);
    wait_rows(cx, &o, 3);
    act(cx, &o, |w, _| assert!(w.try_find("col-author").is_none()));
}
