//! Pull request creation in a headless window (PRD 04, stories 11 and
//! 22-26): the section Pull requests and its form, "Create Pull Request…"
//! on the menu of a branch, and the configuration following a remote that
//! is renamed or removed. The browser is gpui's test platform, which only
//! remembers the URL it was given.

mod support;
use support::*;

use ramal_core::integrations::{Provider, PullRequestConfig, Source};
use ramal_ui::commands::Command;

fn config(dest_remote: Option<&str>) -> PullRequestConfig {
    PullRequestConfig {
        provider: Provider::GitHub,
        source_remote: "origin".to_string(),
        dest_remote: dest_remote.map(str::to_string),
        host: "https://github.com".to_string(),
        source_owner: "me".to_string(),
        source_repo: "fork".to_string(),
        dest_owner: "them".to_string(),
        dest_repo: "repo".to_string(),
        dest_project_id: String::new(),
        dest_branch: "main".to_string(),
    }
}

/// `main`, `topic` and the local branch `feat/x#1`, with `origin` (a fork
/// on GitHub over SSH) and `upstream`, each with remote branches.
fn forked() -> TestRepo {
    let t = repo();
    t.git(&["branch", "feat/x#1"]);
    t.git(&["remote", "add", "origin", "git@github.com:me/fork.git"]);
    t.git(&[
        "remote",
        "add",
        "upstream",
        "https://github.com/them/repo.git",
    ]);
    t.git(&["remote", "add", "other", "https://example.org/o/r.git"]);
    let main = t.rev_parse("main");
    for r in ["origin/feat", "upstream/dev", "upstream/main", "other/side"] {
        t.git(&["update-ref", &format!("refs/remotes/{r}"), &main]);
    }
    t
}

fn set(o: &Open, cx: &mut TestAppContext, c: Option<PullRequestConfig>) {
    let v = view(o, cx);
    v.update(cx, |v, cx| v.set_pull_requests(c, cx));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn without_a_configuration_create_pull_request_is_dimmed_and_says_why(cx: &mut TestAppContext) {
    let t = forked();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    settle(cx, &o);
    act(cx, &o, |w, cx| w.right_click(label("branch", "topic"), cx));
    wait_for_menu(cx, &o);
    act(cx, &o, |w, cx| {
        let entry = w.within("popup-menu").find_by_label("Create Pull Request…");
        assert_eq!(entry.disabled(), Some(true));
        assert!(w.try_find("blocked:Create Pull Request…").is_some());
        w.within("popup-menu").press("escape", cx);
    });
    // Its action, all the same, says the same.
    act(cx, &o, |w, cx| {
        w.dispatch_action(Command::CreatePullRequest.action(), cx)
    });
    wait_until(cx, &o, "the note", |w, _| {
        w.try_find("command-blocked").is_some()
    });
    assert_eq!(cx.opened_url(), None);
}

#[gpui_kit::test]
fn create_pull_request_opens_the_page_with_the_branch_encoded(cx: &mut TestAppContext) {
    let t = forked();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "feat/x#1");
    set(&o, cx, Some(config(Some("upstream"))));

    pick(cx, &o, label("branch", "feat/x#1"), "Create Pull Request…");
    cx.run_until_parked();
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://github.com/them/repo/compare/main...me:feat/x%231")
    );

    // A branch of the source remote, by its name there.
    pick(
        cx,
        &o,
        label("remote", "origin/feat"),
        "Create Pull Request…",
    );
    cx.run_until_parked();
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://github.com/them/repo/compare/main...me:feat")
    );
    // One of the destination remote: within that repo.
    pick(
        cx,
        &o,
        label("remote", "upstream/dev"),
        "Create Pull Request…",
    );
    cx.run_until_parked();
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://github.com/them/repo/compare/main...them:dev")
    );
    // Another remote: no entry.
    let found = menu_labels(
        cx,
        &o,
        label("remote", "other/side"),
        &["Create Pull Request…"],
    );
    assert!(found.is_empty());
}

#[gpui_kit::test]
fn a_template_that_gives_no_web_url_opens_nothing(cx: &mut TestAppContext) {
    let t = forked();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    let mut c = config(Some("upstream"));
    c.provider = Provider::Custom {
        name: "Evil".to_string(),
        template: "C:/x/evil.exe?$4".to_string(),
    };
    set(&o, cx, Some(c));
    pick(cx, &o, label("branch", "topic"), "Create Pull Request…");
    wait_until(cx, &o, "the note", |w, _| {
        w.try_find("url-not-openable").is_some()
    });
    assert_eq!(cx.opened_url(), None);
}

fn section(cx: &mut TestAppContext, o: &Open) {
    act(cx, o, |w, cx| {
        w.dispatch_action(Command::OpenRepoSettings.action(), cx)
    });
    wait_until(cx, o, "the settings", |w, _| {
        w.try_find("repo-settings").is_some()
    });
    act(cx, o, |w, cx| {
        w.click("repo-settings-section:pull-requests", cx)
    });
    wait_until(cx, o, "the section", |w, _| {
        w.try_find("repo-settings-pull-requests").is_some()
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

#[gpui_kit::test]
fn the_form_fills_from_the_remotes_and_saves_in_this_repo(cx: &mut TestAppContext) {
    let t = forked();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    section(cx, &o);
    let v = view(&o, cx);
    assert_eq!(
        v.read_with(cx, |v, _| v.applied_pull_requests().1),
        Source::None
    );
    wait_until(cx, &o, "the remotes read", |w, _| {
        w.find("repo-settings-pr-configure").disabled() != Some(true)
    });
    act(cx, &o, |w, cx| w.click("repo-settings-pr-configure", cx));
    // `origin` and `upstream`; the branches of `upstream`, with `main`.
    wait_until(cx, &o, "the form with its branches", |w, _| {
        w.try_find("pr-form").is_some() && w.try_find("pr-form-branch-list").is_some()
    });

    // An empty host says why and saves nothing.
    type_in(cx, &o, "pr-form-host", "");
    act(cx, &o, |w, cx| w.click("pr-form-save", cx));
    wait_until(cx, &o, "the error", |w, _| {
        w.try_find("pr-form-error-host").is_some()
    });
    assert!(v.read_with(cx, |v, _| v.local_pull_requests().is_none()));

    type_in(cx, &o, "pr-form-host", "https://github.com/");
    act(cx, &o, |w, cx| w.click("pr-form-save", cx));
    wait_until(cx, &o, "the form closed", |w, _| {
        w.try_find("pr-form").is_none() && w.try_find("repo-settings-pr-provider").is_some()
    });
    let want = config(Some("upstream"));
    assert_eq!(
        v.read_with(cx, |v, _| v.local_pull_requests().cloned()),
        Some(want.clone())
    );
    let saved = o.store.load();
    let state = saved.repo(&dunce::canonicalize(t.path()).unwrap()).unwrap();
    assert_eq!(state.pull_requests, Some(want.clone()));

    // Editing starts from what is saved.
    act(cx, &o, |w, cx| w.click("repo-settings-pr-configure", cx));
    wait_until(cx, &o, "the form again", |w, _| {
        w.try_find("pr-form-branch-list").is_some()
    });
    type_in(cx, &o, "pr-form-dest-owner", "others");
    act(cx, &o, |w, cx| w.click("pr-form-save", cx));
    wait_until(cx, &o, "saved again", |w, _| {
        w.try_find("pr-form").is_none()
    });
    let mut edited = want;
    edited.dest_owner = "others".to_string();
    assert_eq!(
        v.read_with(cx, |v, _| v.local_pull_requests().cloned()),
        Some(edited)
    );

    // "Use Inherited" asks, then there is none.
    act(cx, &o, |w, cx| w.click("repo-settings-pr-inherit", cx));
    wait_until(cx, &o, "the question", |w, _| {
        w.try_find("pr-inherit-ask").is_some()
    });
    act(cx, &o, |w, cx| w.click("pr-inherit-ok", cx));
    wait_until(cx, &o, "inherited", |w, _| {
        w.try_find("repo-settings-pr-inherit").is_none()
    });
    assert!(v.read_with(cx, |v, _| v.local_pull_requests().is_none()));
}

fn remotes(cx: &mut TestAppContext, o: &Open) {
    act(cx, o, |w, cx| {
        w.dispatch_action(Command::OpenRepoSettings.action(), cx)
    });
    wait_until(cx, o, "the settings", |w, _| {
        w.try_find("repo-settings").is_some()
    });
    act(cx, o, |w, cx| w.click("repo-settings-section:remotes", cx));
    wait_until(cx, o, "the remotes", |w, _| {
        w.try_find("repo-settings-remote-row:upstream").is_some()
    });
}

#[gpui_kit::test]
fn renaming_a_remote_moves_the_configuration_and_deleting_it_removes_it(cx: &mut TestAppContext) {
    let t = forked();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    set(&o, cx, Some(config(Some("upstream"))));
    let v = view(&o, cx);
    remotes(cx, &o);

    act(cx, &o, |w, cx| {
        w.click("repo-settings-remote-edit:upstream", cx)
    });
    wait_until(cx, &o, "the form", |w, _| {
        w.try_find("remote-form").is_some()
    });
    type_in(cx, &o, "remote-form-name", "up");
    wait_until(cx, &o, "the name checked", |w, _| {
        w.try_find("remote-form-error-name").is_none()
    });
    act(cx, &o, |w, cx| w.click("remote-form-save", cx));
    wait_until(cx, &o, "the remote renamed", |w, _| {
        w.try_find("repo-settings-remote-row:up").is_some()
    });
    assert_eq!(
        v.read_with(cx, |v, _| v
            .local_pull_requests()
            .and_then(|c| c.dest_remote.clone())),
        Some("up".to_string())
    );
    let saved = o.store.load();
    let state = saved.repo(&dunce::canonicalize(t.path()).unwrap()).unwrap();
    assert_eq!(
        state
            .pull_requests
            .as_ref()
            .and_then(|c| c.dest_remote.as_deref()),
        Some("up")
    );

    // Deleting a remote it does not use leaves it be.
    act(cx, &o, |w, cx| {
        w.click("repo-settings-remote-delete:other", cx)
    });
    wait_until(cx, &o, "the question", |w, _| {
        w.try_find("remote-delete-ask").is_some()
    });
    act(cx, &o, |w, cx| {
        assert!(w.try_find("remote-delete-pull-requests").is_none());
        w.click("remote-delete-ok", cx);
    });
    wait_until(cx, &o, "other deleted", |w, _| {
        w.try_find("repo-settings-remote-row:other").is_none()
    });
    assert!(v.read_with(cx, |v, _| v.local_pull_requests().is_some()));

    // Deleting the one it uses says so, and the configuration goes.
    act(cx, &o, |w, cx| {
        w.click("repo-settings-remote-delete:origin", cx)
    });
    wait_until(cx, &o, "the question", |w, _| {
        w.try_find("remote-delete-ask").is_some()
    });
    act(cx, &o, |w, cx| {
        assert!(w.try_find("remote-delete-pull-requests").is_some());
        w.click("remote-delete-ok", cx);
    });
    wait_until(cx, &o, "origin deleted", |w, _| {
        w.try_find("repo-settings-remote-row:origin").is_none()
    });
    assert!(v.read_with(cx, |v, _| v.local_pull_requests().is_none()));
    let saved = o.store.load();
    let state = saved.repo(&dunce::canonicalize(t.path()).unwrap()).unwrap();
    assert_eq!(state.pull_requests, None);
}
