//! The shared configuration in a headless window (PRD 04, stories 27-32):
//! `.ramal.toml` as a layer read again when it changes on disk, the
//! `vscode-git-graph.json` of the original Git Graph without it, the
//! section Share and "Export Repository Configuration". The browser is
//! gpui's test platform, which only remembers the URL it was given.

mod support;
use support::*;

use ramal_core::integrations::{IssueLinking, Source};
use ramal_core::shared_config::{GIT_GRAPH_JSON, RAMAL_TOML};
use ramal_ui::commands::Command;

fn linking(regex: &str, url: &str) -> IssueLinking {
    IssueLinking {
        regex: regex.to_string(),
        url: url.to_string(),
    }
}

fn write(t: &TestRepo, rel: &str, text: &str) {
    let path = t.path().join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn issues_toml(url: &str) -> String {
    format!("# Shared by the team.\n[issues]\nregex = '#(\\d+)'\nurl = \"{url}\"\n")
}

fn links(o: &Open, cx: &mut TestAppContext) -> Vec<String> {
    view(o, cx).read_with(cx, |v, _| v.message_links())
}

fn issue_source(o: &Open, cx: &mut TestAppContext) -> Source {
    view(o, cx).read_with(cx, |v, _| v.applied_issue_linking().1)
}

/// Opens the detail of the only commit.
fn open_detail(cx: &mut TestAppContext, o: &Open) {
    wait_until(cx, o, "the row", |w, _| {
        w.try_find(("row", 0usize)).is_some()
    });
    act(cx, o, |w, cx| w.click(("row", 0usize), cx));
    let v = view(o, cx);
    wait_until(cx, o, "the message", move |w, cx| {
        v.read(cx).detail_loaded() && w.try_find("detail-message-text").is_some()
    });
}

#[gpui_kit::test]
fn a_ramal_toml_written_on_disk_changes_the_links_without_restarting(cx: &mut TestAppContext) {
    let mut t = TestRepo::new();
    t.commit("Fix #12");
    let o = open(cx, t.path());
    open_detail(cx, &o);
    assert_eq!(links(&o, cx), Vec::<String>::new());
    assert_eq!(issue_source(&o, cx), Source::None);

    write(&t, RAMAL_TOML, &issues_toml("https://team.org/i/$1"));
    let v = view(&o, cx);
    wait_until(cx, &o, "the shared links", |_, cx| {
        v.read(cx).message_links() == ["https://team.org/i/12"]
    });
    assert_eq!(issue_source(&o, cx), Source::RamalToml);

    // This repo's own linking goes over it.
    v.update(cx, |v, cx| {
        v.set_issue_linking(Some(linking(r"#(\d+)", "https://mine.org/$1")), cx)
    });
    cx.run_until_parked();
    assert_eq!(links(&o, cx), ["https://mine.org/12"]);
    assert_eq!(issue_source(&o, cx), Source::Local);

    // Back to the shared file, which changed meanwhile.
    write(&t, RAMAL_TOML, &issues_toml("https://new.org/i/$1"));
    v.update(cx, |v, cx| v.set_issue_linking(None, cx));
    wait_until(cx, &o, "the new shared links", |_, cx| {
        v.read(cx).message_links() == ["https://new.org/i/12"]
    });

    // A file taken away is a layer less.
    std::fs::remove_file(t.path().join(RAMAL_TOML)).unwrap();
    wait_until(cx, &o, "no links", |_, cx| {
        v.read(cx).message_links().is_empty()
    });
    assert_eq!(issue_source(&o, cx), Source::None);
}

const GIT_GRAPH: &str = r##"{
    "issueLinkingConfig": { "issue": "#(\\d+)", "url": "https://gg.org/i/$1" },
    "pullRequestConfig": {
        "provider": "github",
        "custom": null,
        "hostRootUrl": "https://github.com",
        "sourceRemote": "origin",
        "sourceOwner": "me",
        "sourceRepo": "fork",
        "destRemote": null,
        "destOwner": "them",
        "destRepo": "repo",
        "destProjectId": "",
        "destBranch": "main"
    },
    "exportedAt": 1608000000000
}"##;

#[gpui_kit::test]
fn vscode_git_graph_json_applies_only_without_ramal_toml(cx: &mut TestAppContext) {
    let t = repo();
    t.git(&["branch", "feat/x"]);
    t.git(&["remote", "add", "origin", "git@github.com:me/fork.git"]);
    write(&t, GIT_GRAPH_JSON, GIT_GRAPH);
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "feat/x");
    let v = view(&o, cx);
    assert_eq!(
        v.read_with(cx, |v, _| v.applied_pull_requests().1),
        Source::GitGraphJson
    );
    assert_eq!(issue_source(&o, cx), Source::GitGraphJson);
    pick(cx, &o, label("branch", "feat/x"), "Create Pull Request…");
    cx.run_until_parked();
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://github.com/them/repo/compare/main...me:feat/x")
    );

    // A .ramal.toml, even without integrations, takes its place.
    write(&t, RAMAL_TOML, "# Nothing shared yet.\n");
    wait_until(cx, &o, "no shared layer", |_, cx| {
        v.read(cx).applied_pull_requests().1 == Source::None
    });
    assert_eq!(issue_source(&o, cx), Source::None);
    assert_eq!(
        std::fs::read_to_string(t.path().join(GIT_GRAPH_JSON)).unwrap(),
        GIT_GRAPH,
        "never written"
    );
}

fn share(cx: &mut TestAppContext, o: &Open) {
    act(cx, o, |w, cx| {
        w.dispatch_action(Command::OpenRepoSettings.action(), cx)
    });
    wait_until(cx, o, "the settings", |w, _| {
        w.try_find("repo-settings").is_some()
    });
    act(cx, o, |w, cx| w.click("repo-settings-section:share", cx));
    wait_until(cx, o, "the section", |w, _| {
        w.try_find("repo-settings-share").is_some()
    });
}

#[gpui_kit::test]
fn the_share_section_says_the_file_its_warnings_and_exports(cx: &mut TestAppContext) {
    let mut t = TestRepo::new();
    t.commit("Fix #12");
    // An issue linking that does not hold, and a pull request block that
    // the issue section must not care about.
    write(
        &t,
        RAMAL_TOML,
        "# Team settings.\n[issues]\nregex = '#\\d+'  # no group\nurl = \"https://t.org/$1\"\n",
    );
    let o = open(cx, t.path());
    wait_until(cx, &o, "the row", |w, _| {
        w.try_find(("row", 0usize)).is_some()
    });
    share(cx, &o);
    assert_eq!(
        view(&o, cx).read_with(cx, |v, _| v.shared_config().map(|s| s.file)),
        Some(ramal_core::integrations::SharedFile::RamalToml)
    );
    act(cx, &o, |w, _| {
        assert!(w.try_find("repo-settings-share-file").is_some());
        assert!(w.try_find("repo-settings-share-warning:0").is_some());
        // Nothing of this repo nor of the file to export.
        assert_eq!(w.find("repo-settings-share-export").disabled(), Some(true));
    });
    act(cx, &o, |w, cx| w.click("repo-settings-section:issues", cx));
    wait_until(cx, &o, "the warning in Issues", |w, _| {
        w.try_find("repo-settings-issues-warning:0").is_some()
    });

    // With this repo's own linking, it exports, asking first.
    let v = view(&o, cx);
    v.update(cx, |v, cx| {
        v.set_issue_linking(Some(linking(r"#(\d+)", "https://mine.org/$1")), cx)
    });
    act(cx, &o, |w, cx| w.click("repo-settings-section:share", cx));
    wait_until(cx, &o, "export enabled", |w, _| {
        w.find("repo-settings-share-export").disabled() != Some(true)
    });
    act(cx, &o, |w, cx| w.click("repo-settings-share-export", cx));
    wait_until(cx, &o, "the question", |w, _| {
        w.try_find("share-export-ask").is_some()
    });
    act(cx, &o, |w, cx| w.click("share-export-ok", cx));
    wait_until(cx, &o, "exported", |w, _| {
        w.try_find("share-exported").is_some()
    });
    let text = std::fs::read_to_string(t.path().join(RAMAL_TOML)).unwrap();
    assert!(text.contains("# Team settings."), "{text}");
    assert!(text.contains("https://mine.org/$1"), "{text}");
    assert!(text.contains("# no group"), "{text}");
    // Read again at once: the warning is gone, this repo still wins.
    wait_until(cx, &o, "no warning", |w, _| {
        w.try_find("repo-settings-share-warning:0").is_none()
    });
    assert_eq!(issue_source(&o, cx), Source::Local);
    v.update(cx, |v, cx| v.set_issue_linking(None, cx));
    cx.run_until_parked();
    assert_eq!(issue_source(&o, cx), Source::RamalToml);
    assert!(!t.path().join(GIT_GRAPH_JSON).exists());
}

#[gpui_kit::test]
fn exporting_without_a_file_writes_it_without_asking(cx: &mut TestAppContext) {
    let mut t = TestRepo::new();
    t.commit("first");
    let o = open(cx, t.path());
    wait_until(cx, &o, "the row", |w, _| {
        w.try_find(("row", 0usize)).is_some()
    });

    // From the palette, with nothing to export, it says why.
    act(cx, &o, |w, cx| {
        w.dispatch_action(Command::ExportRepoConfig.action(), cx)
    });
    wait_until(cx, &o, "the note", |w, _| {
        w.try_find("command-blocked").is_some()
    });
    assert!(!t.path().join(RAMAL_TOML).exists());

    let v = view(&o, cx);
    v.update(cx, |v, cx| {
        v.set_issue_linking(Some(linking(r"#(\d+)", "https://mine.org/$1")), cx)
    });
    cx.run_until_parked();
    act(cx, &o, |w, cx| {
        w.dispatch_action(Command::ExportRepoConfig.action(), cx)
    });
    wait_until(cx, &o, "exported", |w, _| {
        w.try_find("share-exported").is_some()
    });
    assert!(
        std::fs::read_to_string(t.path().join(RAMAL_TOML))
            .unwrap()
            .contains("https://mine.org/$1")
    );
    assert_eq!(
        v.read_with(cx, |v, _| v
            .shared_config()
            .map(|s| s.issue_linking.clone())),
        Some(Some(linking(r"#(\d+)", "https://mine.org/$1")))
    );
}
