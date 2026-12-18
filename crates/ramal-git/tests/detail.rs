//! What the commit detail reads from git (PRD stories 29-31): the summary
//! of a commit, its changed files, and the uncommitted changes. The output
//! of the git that runs the tests is snapshotted raw and parsed; CI runs
//! them with git 2.31 and with the latest git.

use ramal_git::{
    ObjectId, commit_summary_command, merge_changes, name_status_command, numstat_command,
    parse_commit_summary, parse_name_status, parse_numstat, parse_status_entries, status_command,
    uncommitted_numstat_command,
};
use ramal_test_support::TestRepo;

fn escape(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\0', "␀\n")
}

fn id(hex: &str) -> ObjectId {
    ObjectId::from_hex(hex.as_bytes()).unwrap()
}

/// Adds, edits, deletes, renames (with spaces and Unicode) and a binary.
fn files_repo() -> (TestRepo, String) {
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
    let hash = r.commit_all("Change files\n\nA body with\nseveral lines.\n");
    (r, hash)
}

#[test]
fn commit_summary_output_and_its_parse() {
    let mut r = TestRepo::new();
    r.commit("root");
    r.branch("topic");
    r.checkout("topic");
    r.commit_as("José Ñandú", "jose@ex.com", "topic");
    r.checkout("main");
    r.commit("main");
    let merge = r.merge(&["topic"], "Merge topic\n\nWith «a» body.\n");
    let git = r.git_exe();
    let out = git
        .run(commit_summary_command(git, r.path(), &id(&merge)))
        .unwrap();
    insta::assert_snapshot!("summary_raw", escape(&out.stdout));
    insta::assert_debug_snapshot!("summary_parsed", parse_commit_summary(&out.stdout).unwrap());
}

#[test]
fn changed_files_of_a_commit() {
    let (r, hash) = files_repo();
    let git = r.git_exe();
    let ns = git
        .run(name_status_command(git, r.path(), &id(&hash)))
        .unwrap();
    let num = git.run(numstat_command(git, r.path(), &id(&hash))).unwrap();
    insta::assert_snapshot!("name_status_raw", escape(&ns.stdout));
    insta::assert_snapshot!("numstat_raw", escape(&num.stdout));
    let files = merge_changes(
        parse_name_status(&ns.stdout).unwrap(),
        parse_numstat(&num.stdout).unwrap(),
    );
    insta::assert_debug_snapshot!("changed_files", files);
}

#[test]
fn a_root_commit_lists_its_files_as_added() {
    let mut r = TestRepo::new();
    r.write("a.txt", "a\n");
    let root = r.commit_all("root");
    let git = r.git_exe();
    let ns = git
        .run(name_status_command(git, r.path(), &id(&root)))
        .unwrap();
    let files = parse_name_status(&ns.stdout).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "a.txt");
}

#[test]
fn a_merge_is_compared_with_its_first_parent() {
    let mut r = TestRepo::new();
    r.write("base.txt", "x\n");
    r.commit_all("base");
    r.branch("topic");
    r.checkout("topic");
    r.write("from-topic.txt", "t\n");
    r.commit_all("topic");
    r.checkout("main");
    r.write("on-main.txt", "m\n");
    r.commit_all("main");
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge topic", "topic"]);
    let merge = r.rev_parse("HEAD");
    let git = r.git_exe();
    let ns = git
        .run(name_status_command(git, r.path(), &id(&merge)))
        .unwrap();
    let paths: Vec<String> = parse_name_status(&ns.stdout)
        .unwrap()
        .into_iter()
        .map(|f| f.path)
        .collect();
    assert_eq!(paths, ["from-topic.txt"]);
}

#[test]
fn uncommitted_changes_with_untracked_files() {
    let (mut r, _) = files_repo();
    r.write("keep.txt", "edited\n");
    r.write("staged.txt", "s\n");
    r.git(&["add", "staged.txt"]);
    r.git(&["mv", "img.bin", "moved.bin"]);
    r.write("untracked dir/ü.txt", "u\n");
    let _ = &mut r;
    let git = r.git_exe();
    let status = git.run(status_command(git, r.path())).unwrap();
    let num = git.run(uncommitted_numstat_command(git, r.path())).unwrap();
    insta::assert_snapshot!("status_raw", escape(&status.stdout));
    insta::assert_snapshot!("uncommitted_numstat_raw", escape(&num.stdout));
    let files = merge_changes(
        parse_status_entries(&status.stdout).unwrap(),
        parse_numstat(&num.stdout).unwrap(),
    );
    insta::assert_debug_snapshot!("uncommitted_files", files);
}

/// With `log.showSignature=true`, `git show` prints what gpg says before the
/// format, unless asked not to. A signature git cannot verify is enough.
#[test]
fn commit_summary_ignores_log_show_signature() {
    let mut r = TestRepo::new();
    r.commit("root");
    let tree = r.rev_parse("HEAD^{tree}");
    r.write(
        "signed.txt",
        format!(
            "tree {tree}\nauthor A <a@ex.com> 1 +0000\ncommitter A <a@ex.com> 1 +0000\n\
             gpgsig -----BEGIN PGP SIGNATURE-----\n \n iQ==\n -----END PGP SIGNATURE-----\n\n\
             Signed\n"
        ),
    );
    let signed = r.git(&["hash-object", "-t", "commit", "-w", "signed.txt"]);
    r.git(&["config", "log.showSignature", "true"]);
    let git = r.git_exe();
    let out = git
        .run(commit_summary_command(git, r.path(), &id(signed.trim())))
        .unwrap();
    let summary = parse_commit_summary(&out.stdout).unwrap();
    assert_eq!(summary.message, "Signed");
}
