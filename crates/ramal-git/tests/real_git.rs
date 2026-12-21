//! Parsers fed with the output of the git that runs the tests. CI runs them
//! with git 2.31 (Linux) and with the latest git (Windows, macOS): the
//! snapshots are the same for both, because the repos are deterministic.

use std::fmt::Write as _;

use ramal_git::{
    GitError, LogOptions, LogOrder, LogReader, LogScope, Repo, log_command, parse_show_ref,
    show_ref_command, spawn_log,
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
            &LogScope::default(),
            LogOptions::default(),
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
                &LogScope::All {
                    tags: true,
                    remotes,
                    hidden_remotes: Vec::new(),
                    also: Vec::new(),
                },
                LogOptions::default(),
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
        .run(log_command(
            git,
            repo.path(),
            &LogScope::default(),
            LogOptions::default(),
        ))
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

/// Subjects of the log of `scope`, started as the loader starts it.
fn log_subjects(repo: &TestRepo, scope: &LogScope, options: LogOptions) -> Vec<String> {
    let child = spawn_log(repo.git_exe(), repo.path(), scope, options).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let mut reader = LogReader::new(&out.stdout[..]);
    let mut found = Vec::new();
    while let Some(r) = reader.next_record().unwrap() {
        found.push(String::from_utf8_lossy(r.subject).into_owned());
    }
    found
}

fn refs(names: &[&str]) -> LogScope {
    LogScope::Refs(names.iter().map(|n| n.to_string()).collect())
}

#[test]
fn log_of_some_refs_reads_them_from_stdin_and_has_only_what_they_reach() {
    let mut repo = TestRepo::new();
    repo.commit("base");
    repo.branch("topic");
    repo.branch("other");
    // A tag with the name of the branch must not be taken for it.
    repo.commit("main work");
    repo.tag("topic");
    repo.checkout("other");
    repo.commit("other work");
    repo.checkout("main");
    repo.remote_branch("feature", "main");
    let o = LogOptions::default();
    assert_eq!(
        log_subjects(&repo, &refs(&["refs/heads/topic"]), o),
        ["base"]
    );
    assert_eq!(
        log_subjects(&repo, &refs(&["refs/heads/topic", "refs/heads/other"]), o),
        ["other work", "base"]
    );
    assert_eq!(
        log_subjects(&repo, &refs(&["refs/remotes/origin/feature"]), o),
        ["main work", "base"]
    );
    repo.git(&["checkout", "-q", "--detach", "other"]);
    assert_eq!(
        log_subjects(&repo, &refs(&["HEAD"]), o),
        ["other work", "base"]
    );

    // More refs than fit in a Windows command line (32 767 characters).
    // Written packed, which is quicker than 260 update-ref, with names
    // that still fit in a Windows path.
    let long = "x".repeat(120);
    let mut many: Vec<String> = (0..260)
        .map(|i| format!("refs/heads/{long}/{i:03}"))
        .collect();
    many.sort();
    let main = repo.rev_parse("main");
    let mut packed = String::from("# pack-refs with: peeled fully-peeled sorted \n");
    for name in &many {
        packed.push_str(&format!("{main} {name}\n"));
    }
    repo.git(&["pack-refs", "--all"]);
    let existing = std::fs::read_to_string(repo.path().join(".git/packed-refs")).unwrap();
    let mut lines: Vec<&str> = existing
        .lines()
        .skip(1)
        .chain(packed.lines().skip(1))
        .collect();
    lines.sort_by_key(|l| l.split_once(' ').map(|(_, n)| n.to_string()));
    std::fs::write(
        repo.path().join(".git/packed-refs"),
        format!("{}\n{}\n", packed.lines().next().unwrap(), lines.join("\n")),
    )
    .unwrap();
    assert_eq!(
        log_subjects(&repo, &LogScope::Refs(many), o),
        ["main work", "base"]
    );
}

#[test]
fn hiding_tags_leaves_out_what_only_a_tag_reaches() {
    let mut repo = TestRepo::new();
    let base = repo.commit("base");
    repo.commit("tagged");
    repo.tag("v1");
    repo.git(&["reset", "-q", "--hard", &base]);
    let all = |tags| LogScope::All {
        tags,
        remotes: true,
        hidden_remotes: Vec::new(),
        also: Vec::new(),
    };
    let o = LogOptions::default();
    assert_eq!(log_subjects(&repo, &all(true), o), ["tagged", "base"]);
    assert_eq!(log_subjects(&repo, &all(false), o), ["base"]);
}

/// `base`, then `side` (authored last, committed first) on a branch and
/// `main 1`, `main 2` on main, merged.
fn ordered_repo() -> TestRepo {
    let mut repo = TestRepo::new();
    repo.commit("base");
    repo.branch("side");
    repo.checkout("side");
    repo.set_author_clock(Some(ramal_test_support::EPOCH + 10_000));
    repo.commit("side");
    repo.set_author_clock(None);
    repo.checkout("main");
    repo.commit("main 1");
    repo.commit("main 2");
    repo.merge(&["side"], "merge");
    repo
}

#[test]
fn each_order_is_the_one_asked_for() {
    let repo = ordered_repo();
    let subjects = |order| {
        log_subjects(
            &repo,
            &LogScope::default(),
            LogOptions {
                order,
                first_parent: false,
            },
        )
    };
    assert_eq!(
        subjects(LogOrder::Date),
        ["merge", "main 2", "main 1", "side", "base"]
    );
    assert_eq!(
        subjects(LogOrder::AuthorDate),
        ["merge", "side", "main 2", "main 1", "base"]
    );
    assert_eq!(
        subjects(LogOrder::Topo),
        ["merge", "side", "main 2", "main 1", "base"]
    );
}

#[test]
fn first_parent_follows_only_the_first_parent_but_lists_them_all() {
    let repo = ordered_repo();
    let options = LogOptions {
        order: LogOrder::Date,
        first_parent: true,
    };
    let out = spawn_log(
        repo.git_exe(),
        repo.path(),
        &LogScope::Refs(vec!["HEAD".into()]),
        options,
    )
    .unwrap()
    .wait_with_output()
    .unwrap();
    let mut reader = LogReader::new(&out.stdout[..]);
    let mut found = Vec::new();
    while let Some(r) = reader.next_record().unwrap() {
        found.push((
            String::from_utf8_lossy(r.subject).into_owned(),
            r.parent_count(),
        ));
    }
    assert_eq!(
        found,
        [
            ("merge".to_string(), 2),
            ("main 2".to_string(), 1),
            ("main 1".to_string(), 1),
            ("base".to_string(), 0)
        ]
    );
}

#[test]
fn the_command_line_of_an_error_says_the_order_used() {
    let options = LogOptions {
        order: LogOrder::AuthorDate,
        first_parent: true,
    };
    assert_eq!(
        ramal_git::log_command_line(&LogScope::default(), options),
        "git log --author-date-order --first-parent --branches --tags --remotes"
    );
    assert_eq!(
        ramal_git::log_command_line(&refs(&["refs/heads/a", "HEAD"]), LogOptions::default()),
        "git log --date-order --stdin <refs/heads/a HEAD>"
    );
}
