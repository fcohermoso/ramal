//! What Ramal remembers between sessions (PRD stories 8, 9, 14, 25, 33; #14):
//! `state.json` with the tabs, the window, the recent repos and the state
//! of each repo keyed by the canonical path of its root.

use std::path::{Path, PathBuf};

use ramal_core::integrations::{IssueLinking, Provider, PullRequestConfig};
use ramal_core::settings::VisibleColumns;
use ramal_core::state::{
    AppState, ColumnWidths, DialogChoices, DiffLayout, FetchChoices, FindChoices, InlineMarks,
    RECENT_LIMIT, Recents, RepoState, StateFile, WindowState, repo_key,
};

fn file(dir: &Path) -> StateFile {
    StateFile::at(dir.join("Ramal").join("state.json"))
}

fn sample() -> AppState {
    let mut s = AppState {
        tabs: vec![PathBuf::from("/repos/a"), PathBuf::from("/repos/b")],
        active_tab: 1,
        window: Some(WindowState {
            x: 10.0,
            y: 20.0,
            width: 1200.0,
            height: 800.0,
            maximized: false,
        }),
        diff: DiffLayout {
            side_by_side: false,
            inline: InlineMarks::Characters,
        },
        detail_height: Some(420.0),
        dialogs: DialogChoices {
            merge_no_ff: false,
            reinstate_index: true,
            stash_untracked: false,
            pull_no_ff: true,
            rebase_interactive: true,
            merge_squash: true,
            merge_no_commit: true,
            cherry_pick_no_commit: true,
            cherry_pick_record_origin: true,
            pull_squash: true,
        },
        recent_commands: vec!["ramal::Fetch".to_string(), "ramal::Refresh".to_string()],
        find: FindChoices {
            match_case: true,
            regex: false,
            open_detail: true,
        },
        ..AppState::default()
    };
    s.recents.opened(Path::new("/repos/a"));
    s.recents.opened(Path::new("/repos/b"));
    s.recents.pin(Path::new("/repos/a"), true);
    s.repos.insert(
        "/repos/a".to_string(),
        RepoState {
            columns: Some(ColumnWidths {
                graph: 64.0,
                date: 120.0,
                author: 140.0,
                commit: 70.0,
            }),
            commit_graph_advice_dismissed: true,
            hide_remotes: true,
            hidden_remotes: ["up".to_string()].into(),
            visible_columns: Some(VisibleColumns {
                date: false,
                ..VisibleColumns::default()
            }),
            fetch: FetchChoices {
                prune: true,
                prune_tags: true,
                periodic: false,
            },
            issue_linking: Some(IssueLinking {
                regex: r"#(\d+)".to_string(),
                url: "https://x.org/$1".to_string(),
            }),
            pull_requests: Some(PullRequestConfig {
                provider: Provider::Custom {
                    name: "Corp".to_string(),
                    template: "$1/$2".to_string(),
                },
                source_remote: "origin".to_string(),
                dest_remote: None,
                host: "https://h".to_string(),
                source_owner: "o".to_string(),
                source_repo: "r".to_string(),
                dest_owner: "d".to_string(),
                dest_repo: "e".to_string(),
                dest_project_id: String::new(),
                dest_branch: "main".to_string(),
            }),
            ..RepoState::default()
        },
    );
    s
}

#[test]
fn without_a_file_the_state_is_empty() {
    let dir = tempfile::tempdir().unwrap();
    let s = file(dir.path()).load();
    assert_eq!(s, AppState::default());
    assert!(s.tabs.is_empty());
    assert!(s.diff.side_by_side, "the first diff is side by side");
    assert_eq!(s.diff.inline, InlineMarks::Words);
    // Dialogs start as neo's: a merge commit always.
    assert!(s.dialogs.merge_no_ff);
    // The finder starts with its options unticked (PRD 02, stories 3 and 6).
    assert_eq!(s.find, FindChoices::default());
    assert!(!s.find.open_detail);
}

#[test]
fn what_is_saved_is_loaded_back() {
    let dir = tempfile::tempdir().unwrap();
    let f = file(dir.path());
    f.save(&sample()).unwrap();
    assert_eq!(f.load(), sample());
    let names: Vec<_> = std::fs::read_dir(dir.path().join("Ramal"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, ["state.json"], "no temporary file is left behind");
}

#[test]
fn a_corrupt_file_is_kept_aside_and_the_state_starts_empty() {
    let dir = tempfile::tempdir().unwrap();
    let f = file(dir.path());
    std::fs::create_dir_all(dir.path().join("Ramal")).unwrap();
    std::fs::write(f.path(), "{ not json").unwrap();
    assert_eq!(f.load(), AppState::default());
    let kept = std::fs::read_to_string(dir.path().join("Ramal").join("state.json.bad")).unwrap();
    assert_eq!(kept, "{ not json");
}

#[test]
fn fields_missing_from_an_older_file_take_their_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let f = file(dir.path());
    std::fs::create_dir_all(dir.path().join("Ramal")).unwrap();
    std::fs::write(f.path(), r#"{"tabs": ["/repos/a"], "unknown": 1}"#).unwrap();
    let s = f.load();
    assert_eq!(s.tabs, [PathBuf::from("/repos/a")]);
    assert_eq!(s.recents, Recents::default());
    assert!(s.diff.side_by_side);
    assert!(s.dialogs.merge_no_ff);
}

#[test]
fn a_force_delete_remembered_by_an_older_version_is_ignored() {
    // PRD 01, story 47: destructive options always start safe.
    let dir = tempfile::tempdir().unwrap();
    let f = file(dir.path());
    std::fs::create_dir_all(dir.path().join("Ramal")).unwrap();
    std::fs::write(
        f.path(),
        r#"{"tabs": ["/repos/a"], "dialogs": {"force_delete": true, "merge_no_ff": false}}"#,
    )
    .unwrap();
    let s = f.load();
    assert_eq!(s.tabs, [PathBuf::from("/repos/a")], "the file still loads");
    assert!(!s.dialogs.merge_no_ff);
}

fn listed(r: &Recents) -> Vec<(String, bool)> {
    r.list()
        .map(|e| (e.path.to_string_lossy().into_owned(), e.pinned))
        .collect()
}

#[test]
fn the_last_opened_repo_comes_first_once() {
    let mut r = Recents::default();
    r.opened(Path::new("a"));
    r.opened(Path::new("b"));
    r.opened(Path::new("a"));
    assert_eq!(listed(&r), [("a".into(), false), ("b".into(), false)]);
}

#[test]
fn pinned_repos_come_first_and_are_never_dropped() {
    let mut r = Recents::default();
    r.opened(Path::new("pinned"));
    r.pin(Path::new("pinned"), true);
    for i in 0..RECENT_LIMIT + 5 {
        r.opened(Path::new(&format!("r{i}")));
    }
    let l = listed(&r);
    assert_eq!(l[0], ("pinned".into(), true));
    assert_eq!(l.len(), RECENT_LIMIT + 1, "{RECENT_LIMIT} unpinned at most");
    assert_eq!(l[1].0, format!("r{}", RECENT_LIMIT + 4));

    r.pin(Path::new("pinned"), false);
    r.opened(Path::new("new"));
    assert!(!listed(&r).iter().any(|(p, _)| p == "pinned"));
}

#[test]
fn a_recent_repo_can_be_removed() {
    let mut r = Recents::default();
    r.opened(Path::new("a"));
    r.opened(Path::new("b"));
    r.remove(Path::new("a"));
    assert_eq!(listed(&r), [("b".into(), false)]);
}

#[test]
fn the_key_of_a_repo_is_its_canonical_path() {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("repo");
    std::fs::create_dir_all(repo.join("sub")).unwrap();
    let roundabout = repo.join("sub").join("..");
    assert_eq!(repo_key(&roundabout), repo_key(&repo));
    assert!(!repo_key(&repo).starts_with(r"\\?\"), "no verbatim prefix");
}

#[test]
fn a_repo_fetches_without_prune_and_with_the_periodic_fetch_until_told_otherwise() {
    // A state written before PRD 01 has no `fetch`.
    let s: RepoState = serde_json::from_str(r#"{"hide_remotes": true}"#).unwrap();
    assert_eq!(s.fetch, FetchChoices::default());
    assert!(!s.fetch.prune);
    assert!(!s.fetch.prune_tags);
    assert!(s.fetch.periodic);
}

#[test]
fn include_untracked_starts_ticked_also_in_an_older_file() {
    // PRD 01, story 43.
    assert!(DialogChoices::default().stash_untracked);
    let dir = tempfile::tempdir().unwrap();
    let f = file(dir.path());
    std::fs::create_dir_all(dir.path().join("Ramal")).unwrap();
    std::fs::write(f.path(), r#"{ "dialogs": { "merge_no_ff": false } }"#).unwrap();
    let s = f.load();
    assert!(s.dialogs.stash_untracked);
    assert!(!s.dialogs.merge_no_ff);
}

#[test]
fn no_fast_forward_of_pull_into_current_branch_starts_unticked_also_in_an_older_file() {
    // PRD 01, story 23.
    assert!(!DialogChoices::default().pull_no_ff);
    let dir = tempfile::tempdir().unwrap();
    let f = file(dir.path());
    std::fs::create_dir_all(dir.path().join("Ramal")).unwrap();
    std::fs::write(f.path(), r#"{ "dialogs": { "merge_no_ff": true } }"#).unwrap();
    assert!(!f.load().dialogs.pull_no_ff);
}

#[test]
fn what_a_repo_loads_is_remembered_and_an_older_file_loads_everything() {
    use ramal_core::{BranchFilter, FilterItem, LogOrder};
    // PRD 02, story 25: a state written before has none of it.
    let s: RepoState = serde_json::from_str(r#"{"hide_remotes": true}"#).unwrap();
    assert_eq!(s.filter, None);
    assert!(s.patterns.is_empty());
    assert!(!s.hide_tags && !s.hide_stashes && !s.hide_remote_head && !s.first_parent);
    assert_eq!(s.order, LogOrder::Date);

    let dir = tempfile::tempdir().unwrap();
    let f = file(dir.path());
    let mut state = AppState::default();
    let repo = state.repo_mut(Path::new("/repos/a"));
    repo.filter = Some(BranchFilter::new([
        FilterItem::Current,
        FilterItem::Pattern("release/*".into()),
    ]));
    repo.patterns = vec!["release/*".into(), "hotfix/**".into()];
    repo.hide_tags = true;
    repo.hide_stashes = true;
    repo.hide_remote_head = true;
    repo.order = LogOrder::AuthorDate;
    repo.first_parent = true;
    f.save(&state).unwrap();
    assert_eq!(f.load(), state);
    let text = std::fs::read_to_string(f.path()).unwrap();
    assert!(text.contains(r#""order": "author_date""#), "{text}");

    // An order it does not know is the default one.
    let s: RepoState = serde_json::from_str(r#"{"order": "sideways"}"#).unwrap();
    assert_eq!(s.order, LogOrder::Date);
}

#[test]
fn ignore_date_is_remembered_per_repo_and_launch_interactive_for_all() {
    // PRD 02, story 60: both start unticked, also in an older file.
    let s: RepoState = serde_json::from_str(r#"{"hide_remotes": true}"#).unwrap();
    assert!(!s.rebase_ignore_date);
    assert!(!DialogChoices::default().rebase_interactive);

    let dir = tempfile::tempdir().unwrap();
    let f = file(dir.path());
    let mut state = AppState::default();
    state.repo_mut(Path::new("/repos/a")).rebase_ignore_date = true;
    state.dialogs.rebase_interactive = true;
    f.save(&state).unwrap();
    let loaded = f.load();
    assert_eq!(loaded, state);
    assert!(
        !loaded
            .repo(Path::new("/repos/b"))
            .is_some_and(|r| r.rebase_ignore_date)
    );
}

#[test]
fn squash_no_commit_and_record_origin_start_unticked_and_are_remembered() {
    // PRD 02, story 57: unticked at first, also in an older file.
    let d = DialogChoices::default();
    assert!(!d.merge_squash && !d.merge_no_commit && !d.pull_squash);
    assert!(!d.cherry_pick_no_commit && !d.cherry_pick_record_origin);
    let s: AppState = serde_json::from_str(r#"{ "dialogs": { "merge_no_ff": true } }"#).unwrap();
    assert_eq!(s.dialogs, DialogChoices::default());

    let dir = tempfile::tempdir().unwrap();
    let f = file(dir.path());
    let mut state = AppState::default();
    state.dialogs.merge_squash = true;
    state.dialogs.cherry_pick_record_origin = true;
    f.save(&state).unwrap();
    assert_eq!(f.load().dialogs, state.dialogs);
}

#[test]
fn reviews_are_remembered_per_repo_and_an_older_file_has_none() {
    use ramal_core::review::{EXPIRY_SECS, Review, ReviewId};
    use ramal_git::ObjectId;
    // PRD 03: a state written before has no reviews.
    let s: RepoState = serde_json::from_str(r#"{"hide_remotes": true}"#).unwrap();
    assert!(s.reviews.is_empty());

    let hash = |c: &str| ObjectId::from_hex(c.repeat(40).as_bytes()).unwrap();
    let now = 200 * 24 * 60 * 60;
    let files = ["a.txt".to_string(), "b.txt".to_string()];
    let mut commit = Review::start(ReviewId::Commit(hash("a")), &files, vec!["s".into()], now);
    commit.mark("a.txt", now);
    let compare = Review::start(
        ReviewId::Compare {
            from: hash("c"),
            to: hash("b"),
        },
        &files,
        vec!["one".into(), "two".into()],
        now - EXPIRY_SECS - 1,
    );

    let dir = tempfile::tempdir().unwrap();
    let f = file(dir.path());
    let mut state = AppState::default();
    let repo = state.repo_mut(Path::new("/repos/a"));
    for r in [commit.clone(), compare.clone()] {
        repo.reviews.insert(r.key(), r);
    }
    f.save(&state).unwrap();
    let mut loaded = f.load();
    assert_eq!(loaded, state);

    // The purge at startup drops the old one only.
    assert_eq!(loaded.purge_reviews(now), 1);
    let left = &loaded.repo(Path::new("/repos/a")).unwrap().reviews;
    assert_eq!(left.values().cloned().collect::<Vec<_>>(), [commit]);
}

#[test]
fn the_hidden_remotes_are_remembered_and_a_v0_4_state_has_none() {
    // PRD 04, story 14.
    let s: RepoState = serde_json::from_str(r#"{"hide_remotes": true}"#).unwrap();
    assert!(s.hidden_remotes.is_empty());
    let s: RepoState = serde_json::from_str(r#"{"hidden_remotes": ["origin"]}"#).unwrap();
    assert!(s.hidden_remotes.contains("origin"));
}

#[test]
fn the_display_name_is_remembered_and_empty_is_the_folder() {
    // PRD 04, story 3: a state of the v0.4 has none.
    let s: RepoState = serde_json::from_str(r#"{"hide_remotes": true}"#).unwrap();
    assert_eq!(s.display_name, None);

    let dir = tempfile::tempdir().unwrap();
    let f = file(dir.path());
    let root = Path::new("/repos/ramal");
    let mut state = AppState::default();
    assert_eq!(
        state.display_name(root),
        "ramal",
        "the folder, without a name"
    );
    state.repo_mut(root).set_display_name("  Ramal (fork)  ");
    assert_eq!(state.display_name(root), "Ramal (fork)");
    f.save(&state).unwrap();
    assert_eq!(f.load().display_name(root), "Ramal (fork)");

    state.repo_mut(root).set_display_name("   ");
    assert_eq!(state.repo(root).unwrap().display_name, None, "never empty");
    assert_eq!(state.display_name(root), "ramal");
}
