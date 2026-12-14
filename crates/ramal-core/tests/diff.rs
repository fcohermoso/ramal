//! The patches of a session for the diff view (PRD stories 32-36) and the
//! external difftool, with real git.

use std::time::{Duration, Instant};

use ramal_core::{RepoSession, UNTRACKED_LIMIT};
use ramal_git::{DifftoolTarget, ObjectId, Repo};
use ramal_test_support::TestRepo;

fn open(repo: &TestRepo) -> RepoSession {
    RepoSession::new(Repo::open(repo.git_exe(), repo.path()).unwrap())
}

fn id(hex: &str) -> ObjectId {
    ObjectId::from_hex(hex.as_bytes()).unwrap()
}

/// The files a patch touches, in order.
fn files(patch: &str) -> Vec<&str> {
    patch
        .lines()
        .filter_map(|l| l.strip_prefix("diff --git a/"))
        .map(|l| l.split(" b/").next().unwrap())
        .collect()
}

#[test]
fn the_patch_of_a_commit_has_all_its_files() {
    let mut r = TestRepo::new();
    r.write("a.txt", "1\n");
    r.commit_all("root");
    r.write("a.txt", "1\n2\n");
    r.write("b/c.txt", "c\n");
    let second = r.commit_all("second");

    let patch = open(&r).diffs().commit(id(&second)).unwrap();
    assert_eq!(files(&patch), ["a.txt", "b/c.txt"]);
    assert!(patch.contains("+2\n"));
}

#[test]
fn the_uncommitted_patch_adds_untracked_files_after_the_tracked_ones() {
    let mut r = TestRepo::new();
    r.write("a.txt", "1\n");
    r.commit_all("root");
    r.write("a.txt", "changed\n");
    r.write("new/u.txt", "untracked\n");
    r.write(".gitignore", "*.log\n");
    r.write("x.log", "ignored\n");

    let patch = open(&r).diffs().uncommitted().unwrap();
    assert_eq!(files(&patch.text), ["a.txt", ".gitignore", "new/u.txt"]);
    assert!(patch.text.contains("+untracked\n"));
    assert_eq!(patch.untracked, [".gitignore", "new/u.txt"]);
}

#[test]
fn without_commits_the_uncommitted_patch_adds_everything() {
    let r = TestRepo::new();
    r.write("staged.txt", "s\n");
    r.git(&["add", "staged.txt"]);
    r.write("loose.txt", "l\n");

    let patch = open(&r).diffs().uncommitted().unwrap();
    assert_eq!(files(&patch.text), ["staged.txt", "loose.txt"]);
    assert_eq!(patch.untracked, ["loose.txt"]);
}

#[test]
fn the_difftool_is_none_until_one_is_configured() {
    let r = TestRepo::new();
    r.git(&["config", "diff.tool", ""]);
    r.git(&["config", "merge.tool", ""]);
    assert_eq!(open(&r).diffs().difftool().unwrap(), None);
    r.git(&["config", "diff.tool", "fake"]);
    assert_eq!(
        open(&r).diffs().difftool().unwrap().as_deref(),
        Some("fake")
    );
}

/// Configures a difftool that copies the new side of the file to `copy`.
fn fake_difftool(r: &TestRepo, copy: &str) -> std::path::PathBuf {
    let out = r.path().join(copy);
    let target = out.to_string_lossy().replace('\\', "/");
    r.git(&["config", "diff.tool", "fake"]);
    r.git(&[
        "config",
        "difftool.fake.cmd",
        &format!("cp \"$REMOTE\" \"{target}\""),
    ]);
    out
}

fn wait_for(path: &std::path::Path) -> String {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Ok(s) = std::fs::read_to_string(path)
            && !s.is_empty()
        {
            return s;
        }
        assert!(Instant::now() < deadline, "the difftool never ran");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn the_difftool_opens_a_file_of_a_commit_without_waiting() {
    let mut r = TestRepo::new();
    r.write("a.txt", "old\n");
    let root = r.commit_all("root");
    r.write("a.txt", "new\n");
    let second = r.commit_all("second");
    let copy = fake_difftool(&r, "remote-copy");

    let target = DifftoolTarget::Commit {
        id: id(&second),
        parent: Some(id(&root)),
    };
    open(&r).diffs().open_difftool(target, "a.txt").unwrap();
    assert_eq!(wait_for(&copy), "new\n");
}

#[test]
fn the_difftool_opens_an_uncommitted_file() {
    let mut r = TestRepo::new();
    r.write("a.txt", "old\n");
    r.commit_all("root");
    r.write("a.txt", "in the working tree\n");
    let copy = fake_difftool(&r, "remote-copy");

    open(&r)
        .diffs()
        .open_difftool(DifftoolTarget::Uncommitted, "a.txt")
        .unwrap();
    assert_eq!(wait_for(&copy), "in the working tree\n");
}

#[test]
fn large_untracked_files_are_left_out_until_asked_for() {
    let mut r = TestRepo::new();
    r.write("a.txt", "1\n");
    r.commit_all("root");
    let line = "x".repeat(99) + "\n";
    let big = line.repeat(UNTRACKED_LIMIT as usize / line.len() + 1);
    r.write("big.txt", &big);
    r.write("small.txt", "s\n");

    let diffs = open(&r).diffs();
    let patch = diffs.uncommitted().unwrap();
    assert_eq!(files(&patch.text), ["big.txt", "small.txt"]);
    assert!(!patch.text.contains(&line), "the big file is not read");
    assert_eq!(patch.large, [("big.txt".to_string(), big.len() as u64)]);
    assert_eq!(patch.untracked, ["big.txt", "small.txt"]);

    let full = diffs.untracked_file("big.txt").unwrap();
    assert_eq!(files(&full), ["big.txt"]);
    assert_eq!(full.matches(&line).count(), big.len() / line.len());
}
