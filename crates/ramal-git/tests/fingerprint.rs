//! The cheap fingerprint of the refs (#13, PRD story 48): compared when
//! the window gets the focus back, to refresh only if something changed.

use ramal_test_support::TestRepo;

fn repo() -> (TestRepo, ramal_git::Repo) {
    let mut t = TestRepo::new();
    t.commit("first");
    let r = ramal_git::Repo::open(t.git_exe(), t.path()).unwrap();
    (t, r)
}

#[test]
fn editing_files_keeps_the_fingerprint() {
    let (t, r) = repo();
    let before = r.fingerprint().unwrap();
    t.write("notes.txt", "draft");
    t.git(&["add", "notes.txt"]);
    assert_eq!(r.fingerprint().unwrap(), before);
}

#[test]
fn commits_branches_tags_and_checkouts_change_it() {
    let (mut t, r) = repo();
    let mut seen = vec![r.fingerprint().unwrap()];
    let changed = |what: &str, seen: &mut Vec<_>| {
        let now = r.fingerprint().unwrap();
        assert!(
            !seen.contains(&now),
            "{what} did not change the fingerprint"
        );
        seen.push(now);
    };
    t.commit("second");
    changed("a commit", &mut seen);
    t.branch("topic");
    changed("a new branch", &mut seen);
    // Same commit, another branch: the current branch is shown in bold.
    t.checkout("topic");
    changed("a checkout", &mut seen);
    t.tag("v1");
    changed("a tag", &mut seen);
    t.git(&["commit", "-q", "--amend", "--allow-empty", "-m", "amended"]);
    changed("an amend", &mut seen);
}

#[test]
fn an_empty_repo_has_a_fingerprint() {
    let t = TestRepo::new();
    let r = ramal_git::Repo::open(t.git_exe(), t.path()).unwrap();
    assert_eq!(r.fingerprint().unwrap(), r.fingerprint().unwrap());
}

#[test]
fn stashing_and_dropping_any_stash_change_it() {
    let (mut t, r) = repo();
    t.write("a.txt", "a");
    t.stash("one", true);
    let one = r.fingerprint().unwrap();
    t.write("b.txt", "b");
    t.stash("two", true);
    let two = r.fingerprint().unwrap();
    assert_ne!(one, two, "a new stash");
    // Only the reflog of refs/stash changes: the ref stays.
    t.git(&["stash", "drop", "-q", "stash@{1}"]);
    assert_ne!(r.fingerprint().unwrap(), two, "dropping an older stash");
}
