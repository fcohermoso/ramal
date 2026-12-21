//! The section Remotes of "Repository Settings…" in a headless window
//! (PRD 04, stories 7-14): the list, adding, editing with a rename,
//! deleting, Fetch…, Prune and the eye. Only the test repos are written.

mod support;
use std::path::Path;

use ramal_core::remotes::Remote;
use ramal_ui::RepoSettings;
use ramal_ui::commands::Command;
use support::*;

/// The `file://` URL of a folder, also with a Windows drive.
fn file_url(p: &Path) -> String {
    let p = p.to_string_lossy().replace('\\', "/");
    if p.starts_with('/') {
        format!("file://{p}")
    } else {
        format!("file:///{p}")
    }
}

/// Opens the panel on Remotes and waits for the list.
fn remotes(cx: &mut TestAppContext, o: &Open) {
    wait_for_label(cx, o, "branch", "topic");
    act(cx, o, |w, cx| {
        w.dispatch_action(Command::OpenRepoSettings.action(), cx)
    });
    wait_until(cx, o, "the settings", |w, _| {
        w.try_find("repo-settings").is_some()
    });
    act(cx, o, |w, cx| w.click("repo-settings-section:remotes", cx));
    wait_until(cx, o, "the remotes", |w, _| {
        w.try_find("repo-settings-remotes").is_some()
            && w.try_find("repo-settings-remotes-loading").is_none()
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

fn find(cx: &mut TestAppContext, o: &Open, target: &str) -> bool {
    let target = SharedString::from(target.to_string());
    let mut found = false;
    act(cx, o, |w, _| found = w.try_find(target).is_some());
    found
}

fn config(t: &TestRepo, key: &str) -> Vec<String> {
    t.git(&["config", "--local", "--list"])
        .lines()
        .filter_map(|l| l.strip_prefix(&format!("{key}=")))
        .map(str::to_string)
        .collect()
}

#[gpui_kit::test]
fn the_list_shows_each_remote_with_its_urls_and_without_remotes_says_so(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    remotes(cx, &o);
    assert!(find(cx, &o, "repo-settings-remotes-none"));
    assert!(find(cx, &o, "repo-settings-remote-add"));
    act(cx, &o, |w, cx| w.press("escape", cx));

    t.git(&["remote", "add", "origin", "https://h/a.git"]);
    t.git(&["remote", "add", "up", "https://h/b.git"]);
    t.git(&["remote", "set-url", "--push", "up", "git@h:b.git"]);
    wait_until(cx, &o, "the settings closed", |w, _| {
        w.try_find("repo-settings").is_none()
    });
    remotes(cx, &o);
    for id in [
        "repo-settings-remote-row:origin",
        "repo-settings-remote-fetch-url:origin",
        "repo-settings-remote-push-url:up",
        "repo-settings-remote-eye:origin",
        "repo-settings-remote-fetch:origin",
        "repo-settings-remote-prune:origin",
        "repo-settings-remote-edit:origin",
        "repo-settings-remote-delete:up",
    ] {
        assert!(find(cx, &o, id), "{id}");
    }
    assert!(!find(cx, &o, "repo-settings-remotes-none"));
}

#[gpui_kit::test]
fn adding_a_remote_checks_the_form_and_can_fetch_at_once(cx: &mut TestAppContext) {
    let mut up = TestRepo::new();
    up.commit("upstream work");
    let t = repo();
    t.git(&["remote", "add", "origin", "https://h/a.git"]);
    let o = open(cx, t.path());
    remotes(cx, &o);
    act(cx, &o, |w, cx| w.click("repo-settings-remote-add", cx));
    wait_until(cx, &o, "the form", |w, _| {
        w.try_find("remote-form").is_some()
    });

    // Saving an empty form says what is missing.
    act(cx, &o, |w, cx| w.click("remote-form-save", cx));
    assert!(find(cx, &o, "remote-form-error-name"));
    assert!(find(cx, &o, "remote-form-error-fetch"));

    // A name git refuses, and one that exists.
    type_in(cx, &o, "remote-form-name", "a b");
    wait_until(cx, &o, "the name refused", |w, _| {
        w.try_find("remote-form-error-name").is_some()
    });
    type_in(cx, &o, "remote-form-name", "origin");
    assert!(find(cx, &o, "remote-form-error-name"));

    type_in(cx, &o, "remote-form-name", "up");
    wait_until(cx, &o, "the name accepted", |w, _| {
        w.try_find("remote-form-error-name").is_none()
    });
    type_in(cx, &o, "remote-form-fetch", &file_url(up.path()));
    act(cx, &o, |w, cx| w.click("remote-form-save", cx));
    wait_until(cx, &o, "the remote added and fetched", |w, _| {
        w.try_find("remote-form").is_none() && w.try_find("repo-settings-remote-row:up").is_some()
    });
    assert_eq!(config(&t, "remote.up.url"), [file_url(up.path())]);
    assert!(config(&t, "remote.up.pushurl").is_empty());
    let fetched = t.git(&["for-each-ref", "--format=%(refname)", "refs/remotes/up"]);
    assert!(fetched.contains("refs/remotes/up/main"), "{fetched}");
}

#[gpui_kit::test]
fn adding_without_fetch_now_brings_nothing_and_keeps_the_push_url(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    remotes(cx, &o);
    act(cx, &o, |w, cx| w.click("repo-settings-remote-add", cx));
    wait_until(cx, &o, "the form", |w, _| {
        w.try_find("remote-form").is_some()
    });
    type_in(cx, &o, "remote-form-name", "origin");
    type_in(cx, &o, "remote-form-fetch", "https://h/nowhere.git");
    type_in(cx, &o, "remote-form-push", "git@h:nowhere.git");
    act(cx, &o, |w, cx| w.click("remote-form-fetch-now", cx));
    wait_until(cx, &o, "the name checked", |w, _| {
        w.try_find("remote-form-error-name").is_none()
    });
    act(cx, &o, |w, cx| w.click("remote-form-save", cx));
    wait_until(cx, &o, "the remote added", |w, _| {
        w.try_find("repo-settings-remote-row:origin").is_some()
    });
    assert_eq!(config(&t, "remote.origin.pushurl"), ["git@h:nowhere.git"]);
    assert!(
        view(&o, cx).read_with(cx, |v, _| v.action_error().is_none()),
        "no fetch of a URL that does not exist"
    );
}

#[gpui_kit::test]
fn editing_renames_the_remote_and_its_eye_follows(cx: &mut TestAppContext) {
    let t = repo();
    t.git(&["remote", "add", "origin", "https://h/a.git"]);
    t.git(&["config", "branch.main.remote", "origin"]);
    t.git(&["config", "branch.main.merge", "refs/heads/main"]);
    let main = t.rev_parse("main");
    t.git(&["update-ref", "refs/remotes/origin/main", &main]);
    let o = open(cx, t.path());
    remotes(cx, &o);
    act(cx, &o, |w, cx| {
        w.click("repo-settings-remote-eye:origin", cx)
    });
    let v = view(&o, cx);
    wait_until(cx, &o, "origin hidden", |_, cx| {
        v.read(cx).hidden_remotes() == ["origin"]
    });

    act(cx, &o, |w, cx| {
        w.click("repo-settings-remote-edit:origin", cx)
    });
    wait_until(cx, &o, "the form", |w, _| {
        w.try_find("remote-form").is_some()
    });
    assert!(!find(cx, &o, "remote-form-fetch-now"), "only to add");
    type_in(cx, &o, "remote-form-name", "upstream");
    type_in(cx, &o, "remote-form-fetch", "https://h/c.git");
    wait_until(cx, &o, "the name checked", |w, _| {
        w.try_find("remote-form-error-name").is_none()
    });
    act(cx, &o, |w, cx| w.click("remote-form-save", cx));
    wait_until(cx, &o, "the remote renamed", |w, _| {
        w.try_find("repo-settings-remote-row:upstream").is_some()
    });
    assert_eq!(config(&t, "branch.main.remote"), ["upstream"]);
    assert_eq!(config(&t, "remote.upstream.url"), ["https://h/c.git"]);
    assert_eq!(
        v.read_with(cx, |v, _| v.hidden_remotes().to_vec()),
        ["upstream"]
    );
    let saved = o.store.load();
    let hidden = &saved.repo(t.path()).unwrap().hidden_remotes;
    assert_eq!(hidden.iter().collect::<Vec<_>>(), ["upstream"]);
}

#[gpui_kit::test]
fn deleting_asks_and_the_eye_of_the_remote_goes(cx: &mut TestAppContext) {
    let t = repo();
    t.git(&["remote", "add", "origin", "https://h/a.git"]);
    t.git(&["config", "branch.main.remote", "origin"]);
    let o = open(cx, t.path());
    remotes(cx, &o);
    act(cx, &o, |w, cx| {
        w.click("repo-settings-remote-eye:origin", cx)
    });

    // Cancel: nothing goes.
    act(cx, &o, |w, cx| {
        w.click("repo-settings-remote-delete:origin", cx)
    });
    wait_until(cx, &o, "the question", |w, _| {
        w.try_find("remote-delete-ask").is_some()
    });
    act(cx, &o, |w, cx| w.click("remote-delete-cancel", cx));
    wait_until(cx, &o, "the question closed", |w, _| {
        w.try_find("remote-delete-ask").is_none()
    });
    assert_eq!(config(&t, "remote.origin.url").len(), 1);

    act(cx, &o, |w, cx| {
        w.click("repo-settings-remote-delete:origin", cx)
    });
    wait_until(cx, &o, "the question", |w, _| {
        w.try_find("remote-delete-ask").is_some()
    });
    act(cx, &o, |w, cx| w.click("remote-delete-ok", cx));
    wait_until(cx, &o, "the remote deleted", |w, _| {
        w.try_find("repo-settings-remotes-none").is_some()
    });
    assert!(config(&t, "branch.main.remote").is_empty());
    let v = view(&o, cx);
    assert!(v.read_with(cx, |v, _| v.hidden_remotes().is_empty()));
    assert!(
        o.store
            .load()
            .repo(t.path())
            .unwrap()
            .hidden_remotes
            .is_empty()
    );
}

#[test]
fn the_delete_question_names_the_branches_that_follow_the_remote() {
    ramal_ui::i18n::set_language(ramal_core::settings::LanguageChoice::Spanish);
    let remote = |followers: &[&str]| Remote {
        name: "origin".into(),
        fetch: "https://h/a.git".into(),
        push: None,
        followers: followers.iter().map(|f| f.to_string()).collect(),
    };
    assert_eq!(
        RepoSettings::remote_delete_question(&remote(&["main", "feat/x"])),
        "¿Seguro que quieres borrar el remoto origin? Las ramas main y feat/x dejarán de seguir a origin."
    );
    assert_eq!(
        RepoSettings::remote_delete_question(&remote(&["a", "b", "c"])),
        "¿Seguro que quieres borrar el remoto origin? Las ramas a, b y c dejarán de seguir a origin."
    );
    assert_eq!(
        RepoSettings::remote_delete_question(&remote(&[])),
        "¿Seguro que quieres borrar el remoto origin?"
    );
}

#[gpui_kit::test]
fn the_eye_hides_the_branches_of_a_remote_and_is_remembered(cx: &mut TestAppContext) {
    let t = repo();
    t.git(&["remote", "add", "origin", "https://h/a.git"]);
    t.git(&["remote", "add", "up", "https://h/b.git"]);
    t.remote_branch("topic", "topic");
    let main = t.rev_parse("main");
    t.git(&["update-ref", "refs/remotes/up/main", &main]);
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "remote", "origin/topic");
    remotes(cx, &o);

    act(cx, &o, |w, cx| {
        w.click("repo-settings-remote-eye:origin", cx)
    });
    wait_until(cx, &o, "origin/topic gone", |w, _| {
        w.try_find(label("remote", "origin/topic")).is_none()
            && w.try_find(label("remote", "up/main")).is_some()
    });
    let saved = o.store.load();
    let hidden = &saved.repo(t.path()).unwrap().hidden_remotes;
    assert_eq!(hidden.iter().collect::<Vec<_>>(), ["origin"]);

    act(cx, &o, |w, cx| {
        w.click("repo-settings-remote-eye:origin", cx)
    });
    wait_until(cx, &o, "origin/topic back", |w, _| {
        w.try_find(label("remote", "origin/topic")).is_some()
    });
    assert!(
        o.store
            .load()
            .repo(t.path())
            .unwrap()
            .hidden_remotes
            .is_empty()
    );
}

#[gpui_kit::test]
fn the_eye_of_a_remote_that_is_gone_is_forgotten(cx: &mut TestAppContext) {
    let t = repo();
    t.git(&["remote", "add", "origin", "https://h/a.git"]);
    let o = open(cx, t.path());
    remotes(cx, &o);
    act(cx, &o, |w, cx| {
        w.click("repo-settings-remote-eye:origin", cx)
    });
    let v = view(&o, cx);
    wait_until(cx, &o, "origin hidden", |_, cx| {
        v.read(cx).hidden_remotes() == ["origin"]
    });
    t.git(&["remote", "remove", "origin"]);
    v.update(cx, |v, cx| v.refresh(cx));
    wait_until(cx, &o, "the eye forgotten", |_, cx| {
        v.read(cx).hidden_remotes().is_empty()
    });
    assert!(
        o.store
            .load()
            .repo(t.path())
            .unwrap()
            .hidden_remotes
            .is_empty()
    );
}

#[gpui_kit::test]
fn fetch_and_prune_of_one_remote_go_through_the_queue(cx: &mut TestAppContext) {
    let mut up = TestRepo::new();
    up.commit("upstream work");
    up.branch("gone");
    let t = repo();
    t.git(&["remote", "add", "origin", &file_url(up.path())]);
    let o = open(cx, t.path());
    remotes(cx, &o);

    // Fetch… with its boxes: Prune tags waits for Prune.
    act(cx, &o, |w, cx| {
        w.click("repo-settings-remote-fetch:origin", cx)
    });
    wait_until(cx, &o, "the fetch question", |w, _| {
        w.try_find("remote-fetch-prune").is_some()
    });
    act(cx, &o, |w, cx| w.click("remote-fetch-ok", cx));
    wait_until(cx, &o, "origin/gone fetched", |w, _| {
        w.try_find(label("remote", "origin/gone")).is_some()
    });

    up.git(&["branch", "-D", "gone"]);
    act(cx, &o, |w, cx| {
        w.click("repo-settings-remote-prune:origin", cx)
    });
    wait_until(cx, &o, "the prune question", |w, _| {
        w.try_find("remote-prune-ask").is_some()
    });
    act(cx, &o, |w, cx| w.click("remote-prune-ok", cx));
    wait_until(cx, &o, "origin/gone pruned", |w, _| {
        w.try_find(label("remote", "origin/gone")).is_none()
            && w.try_find(label("remote", "origin/main")).is_some()
    });
    let left = t.git(&["for-each-ref", "--format=%(refname)", "refs/remotes/origin"]);
    assert!(!left.contains("gone"), "{left}");
    let fetch = view(&o, cx).read_with(cx, |v, _| v.fetch_choices());
    assert!(!fetch.prune, "Fetch… does not write its boxes back");
}
