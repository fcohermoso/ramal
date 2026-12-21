//! Issue linking in a headless window (PRD 04, stories 15-21): the links of
//! the detail, "View Issue" on the menu of a branch, the Issues section of
//! the repository settings and the global one in Preferences. The browser
//! is gpui's test platform, which only remembers the URL it was given.

mod support;
use support::*;

use ramal_core::integrations::{IssueLinking, Source};
use ramal_ui::commands::Command;

fn linking(regex: &str, url: &str) -> IssueLinking {
    IssueLinking {
        regex: regex.to_string(),
        url: url.to_string(),
    }
}

/// Sets the global issue linking, as Preferences does.
fn global(o: &Open, cx: &mut TestAppContext, l: Option<IssueLinking>) {
    let ws = o.ws.clone();
    cx.update_window(o.window.into(), |_, window, cx| {
        ws.update(cx, |w, cx| {
            let mut s = w.settings().clone();
            s.integrations.issue_linking = l;
            w.set_settings(s, window, cx);
        });
    })
    .unwrap();
    cx.run_until_parked();
}

fn links(o: &Open, cx: &mut TestAppContext) -> Vec<String> {
    view(o, cx).read_with(cx, |v, _| v.message_links())
}

#[gpui_kit::test]
fn the_global_linking_alone_links_the_issues_of_the_detail(cx: &mut TestAppContext) {
    let mut t = TestRepo::new();
    t.commit("Fix #12 and see https://e.com/#3");
    let o = open(cx, t.path());
    wait_until(cx, &o, "the row", |w, _| {
        w.try_find(("row", 0usize)).is_some()
    });
    global(&o, cx, Some(linking(r"#(\d+)", "https://x.org/i/$1")));
    act(cx, &o, |w, cx| w.click(("row", 0usize), cx));
    wait_view(cx, &o, "the message", |w, v| {
        v.detail_loaded() && w.try_find("detail-message-text").is_some()
    });
    assert_eq!(
        links(&o, cx),
        ["https://x.org/i/12", "https://e.com/#3"],
        "a URL is never an issue"
    );

    // This repo's own linking goes over the global one, and is saved.
    let v = view(&o, cx);
    v.update(cx, |v, cx| {
        v.set_issue_linking(Some(linking(r"#(\d+)", "https://mine.org/$1")), cx)
    });
    cx.run_until_parked();
    assert_eq!(links(&o, cx), ["https://mine.org/12", "https://e.com/#3"]);
    let saved = o.store.load();
    let state = saved.repo(&dunce::canonicalize(t.path()).unwrap()).unwrap();
    assert_eq!(
        state.issue_linking,
        Some(linking(r"#(\d+)", "https://mine.org/$1"))
    );

    // Without any, no issue links.
    v.update(cx, |v, cx| v.set_issue_linking(None, cx));
    global(&o, cx, None);
    assert_eq!(links(&o, cx), ["https://e.com/#3"]);
}

/// `main` and the branches `names`.
fn with_branches(names: &[&str]) -> TestRepo {
    let mut t = TestRepo::new();
    t.commit("first");
    for n in names {
        t.branch(n);
    }
    t
}

#[gpui_kit::test]
fn view_issue_opens_the_issue_a_branch_names(cx: &mut TestAppContext) {
    let t = with_branches(&["feat/42-x"]);
    let o = open(cx, t.path());
    global(&o, cx, Some(linking(r"(\d+)", "https://x.org/i/$1")));
    wait_for_label(cx, &o, "branch", "feat/42-x");
    let found = menu_labels(cx, &o, label("branch", "main"), &["View Issue"]);
    assert!(found.is_empty(), "no match, no entry");
    pick(cx, &o, label("branch", "feat/42-x"), "View Issue");
    cx.run_until_parked();
    assert_eq!(cx.opened_url().as_deref(), Some("https://x.org/i/42"));
}

#[gpui_kit::test]
fn view_issue_with_several_issues_is_a_submenu(cx: &mut TestAppContext) {
    let t = with_branches(&["12-and-34"]);
    let o = open(cx, t.path());
    global(&o, cx, Some(linking(r"(\d+)", "https://x.org/i/$1")));
    wait_for_label(cx, &o, "branch", "12-and-34");
    settle(cx, &o);
    act(cx, &o, |w, cx| {
        w.right_click(label("branch", "12-and-34"), cx)
    });
    wait_for_menu(cx, &o);
    act(cx, &o, |w, cx| {
        let at = w
            .within("popup-menu")
            .find_by_label("View Issue")
            .bounds()
            .center();
        click_point(w, at, cx);
    });
    wait_until(cx, &o, "the submenu", |w, _| {
        let menu = w.within("submenu");
        menu.try_find_by_label("34").is_some() && menu.try_find_by_label("12").is_some()
    });
    act(cx, &o, |w, cx| {
        let at = w.within("submenu").find_by_label("34").bounds().center();
        click_point(w, at, cx);
    });
    cx.run_until_parked();
    assert_eq!(cx.opened_url().as_deref(), Some("https://x.org/i/34"));
}

fn settings(cx: &mut TestAppContext, o: &Open) {
    act(cx, o, |w, cx| {
        w.dispatch_action(Command::OpenRepoSettings.action(), cx)
    });
    wait_until(cx, o, "the settings", |w, _| {
        w.try_find("repo-settings").is_some()
    });
    act(cx, o, |w, cx| w.click("repo-settings-section:issues", cx));
    wait_until(cx, o, "the section", |w, _| {
        w.try_find("repo-settings-issues").is_some()
    });
}

fn type_in(cx: &mut TestAppContext, o: &Open, target: &'static str, text: &str) {
    act(cx, o, |w, cx| {
        w.click(target, cx);
        w.press(select_all(), cx);
        w.press("backspace", cx);
        if !text.is_empty() {
            w.input(text, cx);
        }
    });
}

/// Waits for the tab to say `done`.
fn wait_view(
    cx: &mut TestAppContext,
    o: &Open,
    what: &str,
    mut done: impl FnMut(&mut Window, &RepoView) -> bool,
) {
    let v = view(o, cx);
    wait_until(cx, o, what, move |w, cx| done(w, v.read(cx)));
}

#[gpui_kit::test]
fn the_issues_section_proposes_validates_and_inherits(cx: &mut TestAppContext) {
    let mut t = TestRepo::new();
    t.git(&["remote", "add", "origin", "git@github.com:owner/repo.git"]);
    for s in ["Fix #1", "Add #2", "Tidy"] {
        t.commit(s);
    }
    let o = open(cx, t.path());
    wait_until(cx, &o, "the rows", |w, _| {
        w.try_find(("row", 2usize)).is_some()
    });
    settings(cx, &o);
    let v = view(&o, cx);
    let source = |v: &Entity<RepoView>, cx: &mut TestAppContext| {
        v.read_with(cx, |v, _| v.applied_issue_linking().1)
    };
    assert_eq!(source(&v, cx), Source::None);
    wait_until(cx, &o, "the proposal", |w, _| {
        w.try_find("repo-settings-issues-proposal").is_some()
    });
    act(cx, &o, |w, cx| {
        w.click("repo-settings-issues-use-proposal", cx)
    });
    wait_view(cx, &o, "the proposal saved", |_, v| {
        v.local_issue_linking()
            == Some(&linking(
                r"#(\d+)",
                "https://github.com/owner/repo/issues/$1",
            ))
    });
    assert_eq!(source(&v, cx), Source::Local);

    // An invalid URL says why under it and changes nothing.
    type_in(cx, &o, "repo-settings-issues-url", "C:/x/evil.exe?$1");
    wait_until(cx, &o, "the error", |w, _| {
        w.try_find("repo-settings-issues-url-error").is_some()
    });
    type_in(cx, &o, "repo-settings-issues-url", "https://x.org/$2");
    wait_until(cx, &o, "the group error", |w, _| {
        w.try_find("repo-settings-issues-url-error").is_some()
    });
    assert_eq!(
        v.read_with(cx, |v, _| v.local_issue_linking().cloned())
            .unwrap()
            .url,
        "https://github.com/owner/repo/issues/$1"
    );
    // A valid one is saved at once.
    type_in(cx, &o, "repo-settings-issues-url", "https://x.org/$1");
    wait_view(cx, &o, "the new URL", |w, v| {
        w.try_find("repo-settings-issues-url-error").is_none()
            && v.local_issue_linking().map(|l| l.url.as_str()) == Some("https://x.org/$1")
    });

    // "Use Inherited" goes back to the global one, which fills the fields.
    global(&o, cx, Some(linking(r"G-(\d+)", "https://g.org/$1")));
    act(cx, &o, |w, cx| w.click("repo-settings-issues-inherit", cx));
    wait_view(cx, &o, "the global one", |w, v| {
        v.local_issue_linking().is_none() && w.try_find("repo-settings-issues-inherit").is_none()
    });
    assert_eq!(source(&v, cx), Source::Global);
    // The fields show it: typing its URL again saves nothing.
    type_in(cx, &o, "repo-settings-issues-url", "https://g.org/$1");
    cx.run_until_parked();
    assert_eq!(
        v.read_with(cx, |v, _| v.local_issue_linking().cloned()),
        None
    );
}
