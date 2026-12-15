//! What each repo shows (PRD stories 15, 22 and 23): the branch filter and
//! the remote branches box over the list, and the columns hidden from the
//! menu of the header.

mod support;
use ramal_core::settings::{Settings, SettingsFile, VisibleColumns};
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

/// Picks in the branch filter the first branch that matches `text`.
fn pick_branch(cx: &mut TestAppContext, o: &Open, text: &str) {
    act(cx, o, |w, cx| w.click("branch-filter", cx));
    act(cx, o, |w, cx| w.input(text, cx));
    act(cx, o, |w, cx| w.press("enter", cx));
}

fn branch(cx: &mut TestAppContext, o: &Open) -> Option<String> {
    view(o, cx).read_with(cx, |v, _| v.branch().map(str::to_string))
}

#[gpui_kit::test]
fn one_branch_or_all_of_them(cx: &mut TestAppContext) {
    let mut t = remote_repo();
    let o = open(cx, t.path());
    // first, topic work, main work, remote work.
    wait_rows(cx, &o, 4);
    assert_eq!(branch(cx, &o), None);

    pick_branch(cx, &o, "topic");
    wait_rows(cx, &o, 2);
    assert_eq!(branch(cx, &o).as_deref(), Some("refs/heads/topic"));

    // It stays after a refresh.
    t.checkout("topic");
    t.commit("more topic");
    act(cx, &o, |w, cx| w.click("refresh", cx));
    wait_rows(cx, &o, 3);

    pick_branch(cx, &o, "origin/feature");
    wait_rows(cx, &o, 3);
    wait_for_label(cx, &o, "remote", "origin/feature");

    pick_branch(cx, &o, "Show All");
    wait_rows(cx, &o, 5);
    assert_eq!(branch(cx, &o), None);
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
        v.read(cx).branch().is_none()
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
    let v = view(&o, cx);
    wait_until(cx, &o, "the branch", |_, cx| v.read(cx).branch().is_some());
    act(cx, &o, |w, cx| w.click("show-remotes", cx));
    wait_until(cx, &o, "all the local ones", |_, cx| {
        v.read(cx).branch().is_none() && v.read(cx).history_len() == 3
    });
}

#[gpui_kit::test]
fn a_repo_can_open_with_only_its_current_branch(cx: &mut TestAppContext) {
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
    wait_rows(cx, &o, 2);
    assert_eq!(branch(cx, &o).as_deref(), Some("refs/heads/main"));
    // It is only how it opens: a checkout does not change the filter.
    t.checkout("topic");
    act(cx, &o, |w, cx| w.click("refresh", cx));
    let v = view(&o, cx);
    wait_until(cx, &o, "the checkout", |_, cx| {
        v.read(cx).current_branch().as_deref() == Some("topic")
    });
    assert_eq!(branch(cx, &o).as_deref(), Some("refs/heads/main"));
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
