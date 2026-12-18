//! Parsers fed with the output of the git that runs the tests. CI runs them
//! with git 2.31 (Linux) and with the latest git (Windows, macOS): the
//! snapshots are the same for both, because the repos are deterministic.

use std::fmt::Write as _;

use ramal_git::{
    GitError, LogReader, LogScope, Repo, log_command, parse_show_ref, show_ref_command,
};
use ramal_test_support::TestRepo;

/// A history with the hard cases: merges, an octopus, a second root,
/// Unicode in names and refs, an empty subject, tags and a remote branch.
fn tricky_repo() -> TestRepo {
    let mut r = TestRepo::new();
    r.commit("first commit");
    r.commit_as("José Ñandú", "jose@ex.com", "Añade «comillas» y emoji 🚀");
    r.branch("feature/ñ-x");
    r.branch("x");
    r.branch("y");
    r.checkout("feature/ñ-x");
    r.commit("on feature\twith tab");
    r.checkout("x");
    r.commit("x1");
    r.checkout("y");
    r.commit("y1");
    r.checkout("main");
    r.commit_without_subject();
    r.merge(&["feature/ñ-x"], "Merge branch 'feature/ñ-x'");
    r.merge(&["x", "y"], "Octopus");
    r.annotated_tag("v1.0", "release");
    r.tag("light");
    r.orphan("pages");
    r.commit("orphan root");
    r.checkout("main");
    r.remote_branch("main", "HEAD~1");
    r
}

fn escape(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .replace('\x1f', "␟")
        .replace('\0', "␀\n")
}

#[test]
fn log_output_and_its_parse() {
    let repo = tricky_repo();
    let git = repo.git_exe();
    let out = git
        .run(log_command(
            git,
            repo.path(),
            LogScope {
                remotes: true,
                branch: None,
                ..LogScope::default()
            },
        ))
        .unwrap();
    insta::assert_snapshot!("log_raw", escape(&out.stdout));

    let mut reader = LogReader::new(&out.stdout[..]);
    let mut parsed = String::new();
    while let Some(r) = reader.next_record().unwrap() {
        let parents: Vec<String> = r
            .parents()
            .map(|p| p.to_string()[..7].to_string())
            .collect();
        writeln!(
            parsed,
            "{} [{}] {:?} <{}> a={} c={} {:?}",
            &r.hash.to_string()[..7],
            parents.join(" "),
            String::from_utf8_lossy(r.author_name),
            String::from_utf8_lossy(r.author_email),
            r.author_time,
            r.commit_time,
            String::from_utf8_lossy(r.subject),
        )
        .unwrap();
    }
    insta::assert_snapshot!("log_parsed", parsed);
}

#[test]
fn log_without_remotes_leaves_remote_only_commits_out() {
    let mut repo = TestRepo::new();
    let base = repo.commit("base");
    let remote_only = repo.commit("only on the remote");
    repo.remote_branch("main", &remote_only);
    repo.git(&["reset", "-q", "--hard", &base]);
    let git = repo.git_exe();
    let count = |remotes| {
        let out = git
            .run(log_command(
                git,
                repo.path(),
                LogScope {
                    remotes,
                    branch: None,
                    ..LogScope::default()
                },
            ))
            .unwrap();
        out.stdout.iter().filter(|b| **b == 0).count()
    };
    assert_eq!(count(false), 1);
    assert_eq!(count(true), 2);
}

#[test]
fn show_ref_output_and_its_parse() {
    let repo = tricky_repo();
    let git = repo.git_exe();
    let out = git.run(show_ref_command(git, repo.path())).unwrap();
    insta::assert_snapshot!("show_ref_raw", String::from_utf8_lossy(&out.stdout));
    insta::assert_debug_snapshot!("show_ref_parsed", parse_show_ref(&out.stdout).unwrap());
}

#[test]
fn repo_without_commits_has_an_empty_log_and_no_refs() {
    let repo = TestRepo::new();
    let git = repo.git_exe();
    let out = git
        .run(log_command(git, repo.path(), LogScope::default()))
        .unwrap();
    assert!(out.stdout.is_empty());
    let opened = Repo::open(git, repo.path()).unwrap();
    let refs = opened.refs().unwrap();
    assert_eq!((refs.head, refs.refs.len()), (None, 0));
    assert_eq!(refs.head_branch.as_deref(), Some("main"));
}

#[test]
fn opening_a_subfolder_opens_the_root_of_the_repo() {
    let repo = TestRepo::new();
    let sub = repo.path().join("a").join("b");
    std::fs::create_dir_all(&sub).unwrap();
    let opened = Repo::open(repo.git_exe(), &sub).unwrap();
    assert_eq!(
        opened.root().canonicalize().unwrap(),
        repo.path().canonicalize().unwrap()
    );
}

#[test]
fn sha256_repos_are_rejected_with_a_typed_error() {
    let repo = TestRepo::new_sha256();
    match Repo::open(repo.git_exe(), repo.path()) {
        Err(GitError::UnsupportedObjectFormat { format }) => assert_eq!(format, "sha256"),
        other => panic!("expected UnsupportedObjectFormat, got {other:?}"),
    }
}

#[test]
fn a_folder_outside_any_repo_is_a_typed_error() {
    let dir = tempfile::tempdir().unwrap();
    let git = TestRepo::new().git_exe().clone();
    match Repo::open(&git, dir.path()) {
        Err(GitError::NotARepository { .. }) => {}
        other => panic!("expected NotARepository, got {other:?}"),
    }
}

#[test]
fn refs_name_the_current_branch_and_none_when_head_is_detached() {
    let mut repo = TestRepo::new();
    repo.commit("a");
    repo.branch("feature/ñ");
    repo.checkout("feature/ñ");
    let opened = Repo::open(repo.git_exe(), repo.path()).unwrap();
    assert_eq!(
        opened.refs().unwrap().head_branch.as_deref(),
        Some("feature/ñ")
    );

    repo.git(&["checkout", "-q", "--detach"]);
    assert_eq!(opened.refs().unwrap().head_branch, None);
}

#[test]
fn log_of_one_branch_has_only_what_it_reaches() {
    let mut repo = TestRepo::new();
    repo.commit("base");
    repo.branch("topic");
    // A tag with the name of the branch must not be taken for it.
    repo.commit("main work");
    repo.tag("topic");
    repo.checkout("refs/heads/topic");
    repo.checkout("main");
    let git = repo.git_exe();
    let subjects = |branch: &str, remotes| {
        let scope = LogScope {
            remotes,
            branch: Some(branch.to_string()),
            ..LogScope::default()
        };
        let out = git.run(log_command(git, repo.path(), scope)).unwrap();
        let mut reader = LogReader::new(&out.stdout[..]);
        let mut found = Vec::new();
        while let Some(r) = reader.next_record().unwrap() {
            found.push(String::from_utf8_lossy(r.subject).into_owned());
        }
        found
    };
    repo.remote_branch("feature", "main");
    assert_eq!(subjects("refs/heads/topic", true), ["base"]);
    assert_eq!(subjects("refs/heads/main", false), ["main work", "base"]);
    assert_eq!(
        subjects("refs/remotes/origin/feature", true),
        ["main work", "base"]
    );
}
