//! Watching a repo for changes made outside Ramal (#13, PRD story 46):
//! refs refresh the graph, the working tree only the uncommitted row.

use std::path::{Path, PathBuf};

use std::sync::mpsc;
use std::time::{Duration, Instant};

use ramal_core::watch::{Change, GitPaths, RepoWatcher, classify};
use ramal_test_support::TestRepo;

fn paths() -> GitPaths {
    let root = PathBuf::from("/work/app");
    GitPaths {
        git_dir: root.join(".git"),
        common_dir: root.join(".git"),
        root,
    }
}

fn kind(rel: &str) -> Option<Change> {
    classify(&paths(), &Path::new("/work/app").join(rel))
}

#[test]
fn refs_head_config_and_stash_are_refs() {
    for rel in [
        ".git/HEAD",
        ".git/packed-refs",
        ".git/config",
        ".git/refs/heads/main",
        ".git/refs/remotes/origin/feature/x",
        ".git/refs/tags/v1",
        ".git/logs/refs/stash",
    ] {
        assert_eq!(kind(rel), Some(Change::Refs), "{rel}");
    }
}

#[test]
fn the_index_and_the_files_are_the_working_tree() {
    for rel in [".git/index", "src/main.rs", "README.md", "a/b/c/d.txt"] {
        assert_eq!(kind(rel), Some(Change::WorkTree), "{rel}");
    }
}

#[test]
fn an_operation_in_progress_is_the_working_tree() {
    for rel in [
        ".git/MERGE_HEAD",
        ".git/CHERRY_PICK_HEAD",
        ".git/REVERT_HEAD",
        ".git/sequencer",
        ".git/sequencer/todo",
        ".git/sequencer/head",
        // PRD 02, stories 49-53.
        ".git/rebase-merge",
        ".git/rebase-merge/msgnum",
        ".git/rebase-apply/next",
        ".git/SQUASH_MSG",
        ".git/MERGE_MSG",
    ] {
        assert_eq!(kind(rel), Some(Change::WorkTree), "{rel}");
    }
    assert_eq!(kind(".git/sequencer/todo.lock"), None);
}

#[test]
fn objects_locks_and_other_git_files_are_ignored() {
    for rel in [
        ".git/objects/ab/cdef",
        ".git/objects/pack/pack-1.pack",
        ".git/refs/heads/main.lock",
        ".git/index.lock",
        ".git/ORIG_HEAD",
        ".git/FETCH_HEAD",
        ".git/logs/HEAD",
        ".git/logs/refs/heads/main",
        ".git",
    ] {
        assert_eq!(kind(rel), None, "{rel}");
    }
    assert_eq!(classify(&paths(), Path::new("/elsewhere/file")), None);
}

#[test]
fn a_linked_worktree_reads_refs_from_the_common_dir() {
    let p = GitPaths {
        root: PathBuf::from("/work/wt"),
        git_dir: PathBuf::from("/work/app/.git/worktrees/wt"),
        common_dir: PathBuf::from("/work/app/.git"),
    };
    let at = |s: &str| classify(&p, Path::new(s));
    assert_eq!(at("/work/app/.git/worktrees/wt/HEAD"), Some(Change::Refs));
    assert_eq!(
        at("/work/app/.git/worktrees/wt/index"),
        Some(Change::WorkTree)
    );
    assert_eq!(at("/work/app/.git/refs/heads/main"), Some(Change::Refs));
    assert_eq!(at("/work/app/.git/HEAD"), None, "another worktree's HEAD");
    assert_eq!(at("/work/app/.git/index"), None, "another worktree's index");
    assert_eq!(at("/work/wt/src/lib.rs"), Some(Change::WorkTree));
    assert_eq!(
        at("/work/app/.git/worktrees/wt/MERGE_HEAD"),
        Some(Change::WorkTree)
    );
    assert_eq!(
        at("/work/app/.git/worktrees/wt/sequencer/todo"),
        Some(Change::WorkTree)
    );
    assert_eq!(at("/work/app/.git/MERGE_HEAD"), None, "another worktree's");
}

struct Watched {
    t: TestRepo,
    rx: mpsc::Receiver<Change>,
    _w: RepoWatcher,
}

fn watched() -> Watched {
    let mut t = TestRepo::new();
    t.write(".gitignore", "target/\n");
    t.commit_all("first");
    std::fs::create_dir_all(t.path().join("target")).unwrap();
    let repo = ramal_git::Repo::open(t.git_exe(), t.path()).unwrap();
    let (tx, rx) = mpsc::channel();
    let w = RepoWatcher::start(&repo, move |c| {
        let _ = tx.send(c);
    })
    .unwrap();
    // What the setup left behind is not part of the test.
    std::thread::sleep(Duration::from_millis(800));
    while rx.try_recv().is_ok() {}
    Watched { t, rx, _w: w }
}

/// The changes that arrive within `window`.
fn collect(rx: &mpsc::Receiver<Change>, window: Duration) -> Vec<Change> {
    let end = Instant::now() + window;
    let mut got = Vec::new();
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        if let Ok(c) = rx.recv_timeout(left) {
            got.push(c);
        }
    }
    got
}

#[test]
fn a_commit_from_the_terminal_refreshes_the_graph_once() {
    let mut w = watched();
    w.t.commit("from the terminal");
    let got = collect(&w.rx, Duration::from_secs(3));
    let refs = got.iter().filter(|c| **c == Change::Refs).count();
    assert_eq!(refs, 1, "{got:?}");
}

#[test]
fn editing_a_file_only_recounts_the_uncommitted_row() {
    let w = watched();
    w.t.write("notes.txt", "one");
    std::thread::sleep(Duration::from_millis(50));
    w.t.write("notes.txt", "two");
    let got = collect(&w.rx, Duration::from_secs(3));
    assert_eq!(got, [Change::WorkTree]);
}

#[test]
fn ignored_files_and_objects_change_nothing() {
    let w = watched();
    w.t.write("target/año.bin", "accents");
    w.t.write("target/out.bin", "build output");
    w.t.git(&["hash-object", "-w", "--stdin"]);
    let got = collect(&w.rx, Duration::from_secs(2));
    assert_eq!(got, []);
}

#[test]
fn a_merge_that_stops_on_a_conflict_is_seen_and_so_is_its_abort() {
    let mut w = watched();
    w.t.git(&["checkout", "-q", "-b", "topic"]);
    w.t.write("f.txt", "topic\n");
    w.t.commit_all("topic");
    w.t.git(&["checkout", "-q", "main"]);
    w.t.write("f.txt", "main\n");
    w.t.commit_all("main");
    // Only what the merge does counts.
    std::thread::sleep(Duration::from_millis(800));
    while w.rx.try_recv().is_ok() {}
    let mut merge = w.t.git_exe().command(Some(w.t.path()));
    merge.args(["merge", "--no-edit", "topic"]);
    assert!(w.t.git_exe().run(merge).is_err(), "the merge conflicts");
    let got = collect(&w.rx, Duration::from_secs(3));
    assert!(got.contains(&Change::WorkTree), "{got:?}");

    w.t.git(&["merge", "--abort"]);
    let got = collect(&w.rx, Duration::from_secs(3));
    assert!(got.contains(&Change::WorkTree), "{got:?}");
}

// The shared configuration (PRD 04, story 28).

#[test]
fn the_shared_configuration_files_are_the_repo_config() {
    for rel in [".ramal.toml", ".vscode/vscode-git-graph.json"] {
        assert_eq!(kind(rel), Some(Change::RepoConfig), "{rel}");
    }
    for rel in [
        ".vscode/settings.json",
        "sub/.ramal.toml",
        "sub/.vscode/vscode-git-graph.json",
        ".ramal.toml.tmp",
    ] {
        assert_eq!(kind(rel), Some(Change::WorkTree), "{rel}");
    }
}

#[test]
fn writing_ramal_toml_reads_the_shared_configuration_again() {
    let w = watched();
    w.t.write(".ramal.toml", "[issues]\n");
    std::thread::sleep(Duration::from_millis(50));
    w.t.write(".ramal.toml", "[issues]\nregex = '#(\\d+)'\n");
    let got = collect(&w.rx, Duration::from_secs(3));
    assert_eq!(got, [Change::RepoConfig]);
}
