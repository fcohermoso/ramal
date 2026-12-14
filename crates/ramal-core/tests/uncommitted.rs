//! The uncommitted changes row (PRD story 24) shows how many files differ
//! from HEAD: staged, unstaged and untracked, each file once.

use std::fs;

use ramal_core::RepoSession;
use ramal_git::Repo;
use ramal_test_support::TestRepo;

fn open(repo: &TestRepo) -> RepoSession {
    RepoSession::new(Repo::open(repo.git_exe(), repo.path()).unwrap())
}

#[test]
fn a_clean_work_tree_has_no_uncommitted_files() {
    let mut r = TestRepo::new();
    r.commit("a");
    assert_eq!(open(&r).uncommitted_files().unwrap(), 0);
}

#[test]
fn staged_unstaged_renamed_and_untracked_files_count_once_each() {
    let mut r = TestRepo::new();
    for f in ["tracked.txt", "old name.txt", "both.txt"] {
        fs::write(r.path().join(f), "one\n").unwrap();
    }
    r.git(&["add", "."]);
    r.commit("files");

    fs::write(r.path().join("tracked.txt"), "two\n").unwrap();
    r.git(&["mv", "old name.txt", "new ñame.txt"]);
    fs::write(r.path().join("both.txt"), "staged\n").unwrap();
    r.git(&["add", "both.txt"]);
    fs::write(r.path().join("both.txt"), "and unstaged\n").unwrap();
    fs::write(r.path().join("untracked file.txt"), "new\n").unwrap();

    assert_eq!(open(&r).uncommitted_files().unwrap(), 4);
}

#[test]
fn a_repo_without_commits_counts_its_new_files() {
    let r = TestRepo::new();
    fs::write(r.path().join("a.txt"), "a\n").unwrap();
    assert_eq!(open(&r).uncommitted_files().unwrap(), 1);
}
