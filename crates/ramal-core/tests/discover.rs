//! Opening a folder (PRD stories 5 and 6): a folder inside a repo opens its
//! root; a folder that is not a repo is searched for repos down to a depth.

use std::path::{Path, PathBuf};

use ramal_core::{Discovery, SEARCH_DEPTH, discover};
use ramal_git::Git;
use ramal_test_support::TestRepo;

fn git() -> Git {
    Git::locate(None).unwrap()
}

/// A repo at `dir/rel`, with one commit.
fn repo_at(dir: &Path, rel: &str) -> PathBuf {
    let path = dir.join(rel);
    std::fs::create_dir_all(&path).unwrap();
    let g = git();
    for args in [
        &["init", "-q"][..],
        &["commit", "-q", "--allow-empty", "-m", "x"],
    ] {
        let mut cmd = g.command(Some(&path));
        cmd.args(args)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t");
        g.run(cmd).unwrap();
    }
    dunce::canonicalize(path).unwrap()
}

fn found(d: Discovery) -> Vec<PathBuf> {
    match d {
        Discovery::Repos(r) => r
            .into_iter()
            .map(|p| dunce::canonicalize(p).unwrap())
            .collect(),
        Discovery::Repo(r) => panic!("expected a search, opened {}", r.root().display()),
    }
}

#[test]
fn a_folder_inside_a_repo_opens_the_root() {
    let r = TestRepo::new();
    std::fs::create_dir_all(r.path().join("src/deep")).unwrap();
    match discover(&git(), &r.path().join("src/deep"), SEARCH_DEPTH).unwrap() {
        Discovery::Repo(repo) => assert_eq!(
            dunce::canonicalize(repo.root()).unwrap(),
            dunce::canonicalize(r.path()).unwrap()
        ),
        Discovery::Repos(_) => panic!("it is inside a repo"),
    }
}

#[test]
fn a_folder_without_a_repo_lists_the_repos_two_levels_down() {
    assert_eq!(SEARCH_DEPTH, 2);
    let dir = tempfile::tempdir().unwrap();
    let one = repo_at(dir.path(), "one");
    let two = repo_at(dir.path(), "group/two");
    repo_at(dir.path(), "a/b/three-is-too-deep");
    repo_at(dir.path(), "one/nested");
    repo_at(dir.path(), ".hidden/repo");
    std::fs::write(dir.path().join("file.txt"), "not a folder").unwrap();

    let repos = found(discover(&git(), dir.path(), SEARCH_DEPTH).unwrap());
    assert_eq!(repos, [two, one], "sorted by path, nothing inside a repo");
}

#[test]
fn the_depth_can_be_changed() {
    let dir = tempfile::tempdir().unwrap();
    repo_at(dir.path(), "group/two");
    let three = repo_at(dir.path(), "a/b/three");
    let repos = found(discover(&git(), dir.path(), 3).unwrap());
    assert!(repos.contains(&three), "{repos:?}");
    assert!(found(discover(&git(), dir.path(), 1).unwrap()).is_empty());
}

#[test]
fn an_empty_folder_has_no_repos() {
    let dir = tempfile::tempdir().unwrap();
    assert!(found(discover(&git(), dir.path(), SEARCH_DEPTH).unwrap()).is_empty());
}

#[test]
fn a_missing_folder_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    assert!(discover(&git(), &dir.path().join("missing"), SEARCH_DEPTH).is_err());
}

#[test]
fn the_repos_found_are_canonical_paths() {
    // As the tabs: the same repo must not show up as two different paths
    // (`..`, Windows short names like `RUNNER~1`).
    let dir = tempfile::tempdir().unwrap();
    let one = repo_at(dir.path(), "one");
    repo_at(dir.path(), "two");
    let roundabout = dir.path().join("one").join("..");
    match discover(&git(), &roundabout, SEARCH_DEPTH).unwrap() {
        Discovery::Repos(r) => assert_eq!(r[0], one),
        Discovery::Repo(r) => panic!("expected a search, opened {}", r.root().display()),
    }
}
