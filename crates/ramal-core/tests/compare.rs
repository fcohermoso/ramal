//! The comparison of two commits, or of a commit with the uncommitted
//! changes (PRD 02, stories 35-38), and what the menu of a file reads: the
//! file in a revision (story 42) and its diff with the working file (story
//! 39), with real git.

use ramal_core::RepoSession;
use ramal_core::compare::{Ends, FILE_LIMIT, FileAt, Side, absolute_path, ends};
use ramal_git::{Action, ChangeKind, Lines, ObjectId, Repo};
use ramal_test_support::TestRepo;

fn open(repo: &TestRepo) -> RepoSession {
    RepoSession::new(Repo::open(repo.git_exe(), repo.path()).unwrap())
}

fn id(hex: &str) -> ObjectId {
    ObjectId::from_hex(hex.as_bytes()).unwrap()
}

fn commit(row: usize, hex: &str) -> Side {
    Side::Commit { row, id: id(hex) }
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
fn the_older_row_is_the_start_and_the_uncommitted_changes_the_end() {
    let (a, b) = ("1".repeat(40), "2".repeat(40));
    // Lower in the graph is older, whichever was picked first.
    for (first, second) in [
        (commit(3, &a), commit(7, &b)),
        (commit(7, &b), commit(3, &a)),
    ] {
        assert_eq!(
            ends(first, second, false),
            Some(Ends {
                from: id(&b),
                to: Some(id(&a)),
            })
        );
        assert_eq!(
            ends(first, second, true),
            Some(Ends {
                from: id(&a),
                to: Some(id(&b)),
            })
        );
    }
    for pair in [
        (Side::Uncommitted, commit(5, &a)),
        (commit(5, &a), Side::Uncommitted),
    ] {
        assert_eq!(
            ends(pair.0, pair.1, false),
            Some(Ends {
                from: id(&a),
                to: None,
            })
        );
        // The working tree is never the start.
        assert_eq!(ends(pair.0, pair.1, true), None);
    }
    assert_eq!(ends(Side::Uncommitted, Side::Uncommitted, false), None);
    assert_eq!(ends(commit(5, &a), commit(5, &a), false), None);
}

/// main: root → m1 (changes a, adds m.txt); topic from root: t1 (adds t.txt).
fn diverged() -> (TestRepo, String, String, String) {
    let mut r = TestRepo::new();
    r.write("a.txt", "1\n");
    r.write("gone.txt", "g\n");
    let root = r.commit_all("root");
    r.branch("topic");
    r.write("a.txt", "1\n2\n");
    r.write("m.txt", "m\n");
    let m1 = r.commit_all("m1");
    r.checkout("topic");
    r.write("t.txt", "t\n");
    r.git(&["rm", "-q", "gone.txt"]);
    let t1 = r.commit_all("t1");
    r.checkout("main");
    (r, root, m1, t1)
}

#[test]
fn two_commits_compare_tree_with_tree_without_their_merge_base() {
    let (r, _, m1, t1) = diverged();
    let c = open(&r)
        .details()
        .compare(Ends {
            from: id(&m1),
            to: Some(id(&t1)),
        })
        .unwrap();
    let got: Vec<_> = c.files.iter().map(|f| (f.kind, f.path.as_str())).collect();
    // What main has and topic lacks shows as removed: no merge-base.
    assert_eq!(
        got,
        [
            (ChangeKind::Modified, "a.txt"),
            (ChangeKind::Deleted, "gone.txt"),
            (ChangeKind::Deleted, "m.txt"),
            (ChangeKind::Added, "t.txt"),
        ]
    );
    assert_eq!(
        c.files[0].lines,
        Lines::Counted {
            added: 0,
            deleted: 1
        }
    );
    assert!(c.untracked.is_empty());

    let patch = open(&r)
        .diffs()
        .compare(Ends {
            from: id(&m1),
            to: Some(id(&t1)),
        })
        .unwrap();
    assert_eq!(files(&patch.text), ["a.txt", "gone.txt", "m.txt", "t.txt"]);
    assert!(patch.text.contains("-2\n"));
}

#[test]
fn a_commit_compares_with_the_working_tree_and_the_untracked_files_apart() {
    let (mut r, root, _, _) = diverged();
    r.write("a.txt", "changed\n");
    r.write("staged.txt", "s\n");
    r.git(&["add", "staged.txt"]);
    r.write("new/u.txt", "untracked\n");
    let _ = &mut r;

    let ends = Ends {
        from: id(&root),
        to: None,
    };
    let c = open(&r).details().compare(ends).unwrap();
    let got: Vec<_> = c.files.iter().map(|f| (f.kind, f.path.as_str())).collect();
    assert_eq!(
        got,
        [
            (ChangeKind::Modified, "a.txt"),
            (ChangeKind::Added, "m.txt"),
            (ChangeKind::Added, "staged.txt"),
        ]
    );
    let untracked: Vec<_> = c.untracked.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(untracked, ["new/u.txt"]);
    assert_eq!(c.untracked[0].kind, ChangeKind::Added);

    let patch = open(&r).diffs().compare(ends).unwrap();
    assert_eq!(
        files(&patch.text),
        ["a.txt", "m.txt", "staged.txt", "new/u.txt"]
    );
    assert_eq!(patch.untracked, ["new/u.txt"]);
    assert!(patch.text.contains("+untracked\n"));
}

#[test]
fn a_stash_compares_by_its_saved_working_state() {
    let mut r = TestRepo::new();
    r.write("a.txt", "1\n");
    let root = r.commit_all("root");
    r.write("a.txt", "stashed\n");
    let stash = r.stash("wip", false);
    r.write("b.txt", "b\n");
    let later = r.commit_all("later");

    let c = open(&r)
        .details()
        .compare(Ends {
            from: id(&root),
            to: Some(id(&stash)),
        })
        .unwrap();
    let got: Vec<_> = c.files.iter().map(|f| (f.kind, f.path.as_str())).collect();
    assert_eq!(got, [(ChangeKind::Modified, "a.txt")]);

    let c = open(&r)
        .details()
        .compare(Ends {
            from: id(&stash),
            to: Some(id(&later)),
        })
        .unwrap();
    let got: Vec<_> = c.files.iter().map(|f| (f.kind, f.path.as_str())).collect();
    assert_eq!(
        got,
        [
            (ChangeKind::Modified, "a.txt"),
            (ChangeKind::Added, "b.txt")
        ]
    );
}

#[test]
fn a_file_in_a_revision_is_text_binary_or_too_large() {
    let mut r = TestRepo::new();
    r.write("dir/a.rs", "fn main() {}\n");
    r.write("bin.dat", b"\x00\x01\x02".repeat(1000));
    r.write("big.txt", "x".repeat(2048));
    let c = r.commit_all("files");
    r.write("dir/a.rs", "changed\n");

    let diffs = open(&r).diffs();
    assert_eq!(
        diffs.file_at(id(&c), "dir/a.rs", FILE_LIMIT).unwrap(),
        FileAt::Text("fn main() {}\n".into())
    );
    assert_eq!(
        diffs.file_at(id(&c), "bin.dat", FILE_LIMIT).unwrap(),
        FileAt::Binary(3000)
    );
    assert_eq!(
        diffs.file_at(id(&c), "big.txt", 1024).unwrap(),
        FileAt::TooLarge(2048)
    );
    assert!(diffs.file_at(id(&c), "missing.txt", FILE_LIMIT).is_err());
    assert_eq!(FILE_LIMIT, 5 * 1024 * 1024);
}

#[test]
fn a_file_of_a_revision_diffs_with_the_working_file() {
    let mut r = TestRepo::new();
    r.write("a.txt", "1\n");
    r.write("b.txt", "b\n");
    let first = r.commit_all("first");
    r.write("a.txt", "1\n2\n");
    r.commit_all("second");
    r.write("a.txt", "1\n2\n3\n");
    r.write("b.txt", "changed\n");

    let patch = open(&r).diffs().working_file(id(&first), "a.txt").unwrap();
    assert_eq!(files(&patch), ["a.txt"]);
    assert!(patch.contains("+2\n+3\n"));
}

#[test]
fn reset_of_a_file_restores_it_from_the_revision_in_index_and_worktree() {
    let mut r = TestRepo::new();
    r.write("a.txt", "1\n");
    let first = r.commit_all("first");
    r.write("a.txt", "2\n");
    r.commit_all("second");
    r.write("a.txt", "staged\n");
    r.git(&["add", "a.txt"]);
    r.write("a.txt", "worktree\n");

    let repo = Repo::open(r.git_exe(), r.path()).unwrap();
    let action = Action::RestoreFile {
        source: first.clone(),
        path: "a.txt".into(),
    };
    assert_eq!(
        action.command_line(),
        format!("git restore --source={first} --staged --worktree -- a.txt")
    );
    repo.run_action(&action).unwrap();
    assert_eq!(
        std::fs::read_to_string(r.path().join("a.txt")).unwrap(),
        "1\n"
    );
    // Nothing left staged: the index has the revision's file too.
    assert_eq!(
        r.git(&["diff", "--cached", "--name-only", "HEAD~1"]).trim(),
        ""
    );
}

#[test]
fn the_absolute_path_uses_the_separators_of_the_system() {
    let root = std::path::Path::new("repo");
    let p = absolute_path(root, "crates/ui/src/a.rs");
    let expected: std::path::PathBuf = ["repo", "crates", "ui", "src", "a.rs"].iter().collect();
    assert_eq!(p, expected);
}
