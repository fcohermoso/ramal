//! "Repository Settings…" in a headless window (PRD 04, stories 1-6): its
//! sections, General as the View menu, the display name and the identity
//! of this repo. Only the local file of the test repo is written; the
//! global identity is tested in `ramal-core` with a global file of its own.

mod support;
use ramal_ui::commands::Command;
use support::*;

fn settings(cx: &mut TestAppContext, o: &Open) {
    wait_for_label(cx, o, "branch", "topic");
    act(cx, o, |w, cx| {
        w.dispatch_action(Command::OpenRepoSettings.action(), cx)
    });
    wait_until(cx, o, "the settings", |w, _| {
        w.try_find("repo-settings").is_some()
    });
}

fn section(cx: &mut TestAppContext, o: &Open, id: &str) {
    let bar = format!("repo-settings-section:{id}");
    act(cx, o, |w, cx| w.click(SharedString::from(bar), cx));
    let page = format!("repo-settings-{id}");
    wait_until(cx, o, "the section", move |w, _| {
        w.try_find(SharedString::from(page.clone())).is_some()
    });
}

fn type_in(cx: &mut TestAppContext, o: &Open, target: &str, text: &str) {
    let target = SharedString::from(target.to_string());
    act(cx, o, |w, cx| {
        w.click(target, cx);
        w.press(select_all(), cx);
        if text.is_empty() {
            w.press("backspace", cx);
        } else {
            w.input(text, cx);
        }
    });
}

#[gpui_kit::test]
fn the_action_opens_six_sections_and_escape_closes_them(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    settings(cx, &o);
    act(cx, &o, |w, _| {
        for id in [
            "general",
            "user",
            "remotes",
            "issues",
            "pull-requests",
            "share",
        ] {
            let bar = format!("repo-settings-section:{id}");
            assert!(w.try_find(SharedString::from(bar)).is_some(), "{id}");
        }
        assert!(
            w.try_find("repo-settings-general").is_some(),
            "General first"
        );
    });
    section(cx, &o, "share");
    act(cx, &o, |w, cx| w.press("escape", cx));
    wait_until(cx, &o, "the settings closed", |w, _| {
        w.try_find("repo-settings").is_none()
    });
}

#[gpui_kit::test]
fn general_changes_what_the_view_menu_changes(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    // From the menu first: the panel opens with it.
    act(cx, &o, |w, cx| {
        w.dispatch_action(Command::ToggleTags.action(), cx)
    });
    let v = view(&o, cx);
    assert!(!v.read_with(cx, |v, _| v.config().history.tags));
    settings(cx, &o);

    for id in [
        "repo-settings-tags",
        "repo-settings-first-parent",
        "repo-settings-order:topo",
    ] {
        act(cx, &o, |w, cx| w.click(id, cx));
        wait_until(cx, &o, "the graph again", |w, _| {
            w.try_find(("row", 0usize)).is_some()
        });
    }
    v.read_with(cx, |v, _| {
        let h = &v.config().history;
        assert!(h.tags && h.first_parent);
        assert_eq!(h.order, ramal_core::LogOrder::Topo);
    });
    let saved = o.store.load();
    let s = saved.repo(t.path()).unwrap();
    assert!(!s.hide_tags && s.first_parent);
    assert_eq!(s.order, ramal_core::LogOrder::Topo);
}

#[gpui_kit::test]
fn the_display_name_shows_in_the_tab_and_the_title(cx: &mut TestAppContext) {
    let t = repo();
    let folder = t.path().file_name().unwrap().to_string_lossy().into_owned();
    let o = open(cx, t.path());
    settings(cx, &o);
    type_in(cx, &o, "repo-settings-display-name", "Mi repo");
    let (tab, title) =
        o.ws.read_with(cx, |w, _| (w.tab_name(0), w.title().to_string()));
    assert_eq!(tab.as_deref(), Some("Mi repo"));
    assert_eq!(title, "Mi repo — Ramal");
    let saved = o.store.load();
    assert_eq!(saved.display_name(t.path()), "Mi repo");

    // Emptied, the folder again.
    type_in(cx, &o, "repo-settings-display-name", "");
    let tab = o.ws.read_with(cx, |w, _| w.tab_name(0));
    assert_eq!(tab, Some(folder.clone()));
    assert_eq!(o.store.load().repo(t.path()).unwrap().display_name, None);
}

fn local(t: &TestRepo, key: &str) -> Option<String> {
    let all = t.git(&["config", "--local", "--list"]);
    all.lines()
        .find_map(|l| l.strip_prefix(&format!("{key}=")))
        .map(str::to_string)
}

#[gpui_kit::test]
fn the_identity_of_this_repo_is_saved_and_emptied_apart(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    settings(cx, &o);
    section(cx, &o, "user");
    wait_until(cx, &o, "the identity", |w, _| {
        w.try_find("repo-settings-applied:user.name").is_some()
    });

    type_in(cx, &o, "repo-settings-input:user.name:local", "Otro Nombre");
    act(cx, &o, |w, cx| {
        w.click("repo-settings-save:user.name:local", cx)
    });
    wait_until(cx, &o, "the new name", |_, _| {
        local(&t, "user.name").as_deref() == Some("Otro Nombre")
    });

    // Empty removes the value of this repo, and only it.
    type_in(cx, &o, "repo-settings-input:user.email:local", "");
    act(cx, &o, |w, cx| {
        w.click("repo-settings-save:user.email:local", cx)
    });
    wait_until(cx, &o, "no email in this repo", |_, _| {
        local(&t, "user.email").is_none()
    });
    assert_eq!(local(&t, "user.name").as_deref(), Some("Otro Nombre"));
    // Read again after the write.
    wait_until(cx, &o, "the identity read again", |w, _| {
        w.try_find("repo-settings-applied:user.email").is_some()
    });
}
