//! What the diff view reads from git (PRD stories 32-36): the patch of a
//! commit against its first parent, of the uncommitted changes, the patch
//! Ramal writes for an untracked file, and the external difftool. CI runs
//! them with git 2.31 and with the latest git.

use std::ffi::OsStr;

use ramal_git::{
    DifftoolTarget, ObjectId, PatchBase, Repo, commit_patch_command, difftool_command, parse_paths,
    uncommitted_patch_command, untracked_files_command, untracked_patch,
};
use ramal_test_support::TestRepo;

fn id(hex: &str) -> ObjectId {
    ObjectId::from_hex(hex.as_bytes()).unwrap()
}

fn patch(r: &TestRepo, cmd: std::process::Command) -> String {
    let out = r.git_exe().run(cmd).unwrap();
    String::from_utf8(out.stdout).unwrap()
}

/// The arguments after git's own options (`-C`, `--no-pager`, `-c ...`).
fn args(cmd: &std::process::Command) -> Vec<String> {
    let all: Vec<&OsStr> = cmd.get_args().collect();
    let start = all
        .iter()
        .position(|a| *a == "difftool")
        .expect("a difftool command");
    all[start..]
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn patch_of_a_commit_with_every_kind_of_change() {
    let mut r = TestRepo::new();
    r.write("keep.txt", "one\ntwo\n");
    r.write("gone.txt", "bye\n");
    r.write("old name.txt", "a\nb\nc\nd\ne\n");
    r.write("img.bin", b"\x00\x01\x02\x03");
    r.commit_all("base");
    r.write("keep.txt", "one\n2\nthree\n");
    std::fs::remove_file(r.path().join("gone.txt")).unwrap();
    std::fs::create_dir(r.path().join("dir")).unwrap();
    r.git(&["mv", "old name.txt", "dir/ñew name.txt"]);
    r.write("img.bin", b"\x00\x09\x02\x03\x04");
    r.write("src/new.rs", "fn main() {}\n");
    let hash = r.commit_all("Change files");
    let git = r.git_exe();
    insta::assert_snapshot!(patch(&r, commit_patch_command(git, r.path(), &id(&hash))));
}

#[test]
fn patch_of_a_merge_is_against_its_first_parent() {
    let mut r = TestRepo::new();
    r.write("a.txt", "a\n");
    r.commit_all("root");
    r.branch("topic");
    r.checkout("topic");
    r.write("topic.txt", "from topic\n");
    r.commit_all("topic");
    r.checkout("main");
    r.write("a.txt", "a on main\n");
    r.commit_all("main");
    // A real merge (TestRepo::merge keeps the current tree).
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge topic", "topic"]);
    let merge = r.rev_parse("HEAD");
    let git = r.git_exe();
    insta::assert_snapshot!(patch(&r, commit_patch_command(git, r.path(), &id(&merge))));
}

#[test]
fn patch_of_a_root_commit_adds_its_files() {
    let mut r = TestRepo::new();
    r.write("a.txt", "a\n");
    let root = r.commit_all("root");
    let git = r.git_exe();
    insta::assert_snapshot!(patch(&r, commit_patch_command(git, r.path(), &id(&root))));
}

#[test]
fn patch_of_the_uncommitted_changes() {
    let mut r = TestRepo::new();
    r.write("a.txt", "a\nb\n");
    r.write("staged.txt", "s\n");
    r.commit_all("root");
    r.write("a.txt", "a\nB\n");
    r.write("staged.txt", "s2\n");
    r.git(&["add", "staged.txt"]);
    r.write("untracked.txt", "not in the patch\n");
    r.write(".gitignore", "*.log\n");
    r.git(&["add", ".gitignore"]);
    r.write("ignored.log", "ignored\n");
    let git = r.git_exe();
    insta::assert_snapshot!(patch(
        &r,
        uncommitted_patch_command(git, r.path(), PatchBase::Head)
    ));
    let out = git.run(untracked_files_command(git, r.path())).unwrap();
    assert_eq!(parse_paths(&out.stdout), ["untracked.txt"]);
}

#[test]
fn without_commits_the_uncommitted_patch_is_against_the_empty_tree() {
    let r = TestRepo::new();
    r.write("a.txt", "a\n");
    r.git(&["add", "a.txt"]);
    let git = r.git_exe();
    insta::assert_snapshot!(patch(
        &r,
        uncommitted_patch_command(git, r.path(), PatchBase::EmptyTree)
    ));
}

#[test]
fn untracked_files_get_a_patch_that_adds_them() {
    insta::assert_snapshot!(
        "untracked_text",
        untracked_patch("dir/ñew.txt", b"one\ntwo\n")
    );
    insta::assert_snapshot!(
        "untracked_no_final_newline",
        untracked_patch("a b.txt", b"one\r\ntwo")
    );
    insta::assert_snapshot!(
        "untracked_binary",
        untracked_patch("img.bin", b"\x89PNG\x00\x01")
    );
    insta::assert_snapshot!("untracked_empty", untracked_patch("empty", b""));
    // insta normalizes line endings: the CR of a CRLF file stays in the line.
    assert!(untracked_patch("w.txt", b"one\r\ntwo\r\n").contains("+one\r\n+two\r\n"));
}

#[test]
fn difftool_compares_with_the_first_parent_or_with_head() {
    let r = TestRepo::new();
    let git = r.git_exe();
    let commit = id("1111111111111111111111111111111111111111");
    let parent = id("2222222222222222222222222222222222222222");
    insta::assert_debug_snapshot!(
        "difftool_args",
        [
            args(&difftool_command(
                git,
                r.path(),
                DifftoolTarget::Commit {
                    id: commit,
                    parent: Some(parent),
                },
                "src/a b.rs",
            )),
            args(&difftool_command(
                git,
                r.path(),
                DifftoolTarget::Commit {
                    id: commit,
                    parent: None,
                },
                "a.txt",
            )),
            args(&difftool_command(
                git,
                r.path(),
                DifftoolTarget::Uncommitted,
                "a.txt",
            )),
        ]
    );
}

#[test]
fn the_difftool_comes_from_diff_tool_or_else_merge_tool() {
    let r = TestRepo::new();
    // Empty values hide any tool set in the global config of the machine.
    r.git(&["config", "diff.tool", ""]);
    r.git(&["config", "merge.tool", ""]);
    let repo = || Repo::open(r.git_exe(), r.path()).unwrap();
    assert_eq!(repo().difftool().unwrap(), None);
    r.git(&["config", "merge.tool", "meld"]);
    assert_eq!(repo().difftool().unwrap().as_deref(), Some("meld"));
    r.git(&["config", "diff.tool", "kdiff3"]);
    assert_eq!(repo().difftool().unwrap().as_deref(), Some("kdiff3"));
}
