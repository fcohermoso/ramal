//! The `.mailmap` of the repo is always applied (PRD 02, story 45): in the
//! log (the author column, the tooltip and the finder read it) and in the
//! detail (author and committer), even with `log.mailmap=false`.

use ramal_git::{
    LogOptions, LogReader, LogScope, ObjectId, commit_summary_command, log_command,
    parse_commit_summary,
};
use ramal_test_support::TestRepo;

fn mailmapped_repo() -> (TestRepo, String) {
    let mut r = TestRepo::new();
    r.write(
        ".mailmap",
        "Ana García <ana@new.example> <ana@old.example>\n\
         Ramal Test <test@ramal.invalid> Robot <robot@ci.example>\n",
    );
    r.commit_all("Add mailmap");
    let hash = r.commit_as("ana", "ana@old.example", "Old identity");
    (r, hash)
}

fn log_authors(r: &TestRepo) -> Vec<(String, String)> {
    let git = r.git_exe();
    let out = git
        .run(log_command(
            git,
            r.path(),
            &LogScope::default(),
            LogOptions::default(),
        ))
        .unwrap();
    let mut reader = LogReader::new(&out.stdout[..]);
    let mut authors = Vec::new();
    while let Some(rec) = reader.next_record().unwrap() {
        authors.push((
            String::from_utf8_lossy(rec.author_name).into_owned(),
            String::from_utf8_lossy(rec.author_email).into_owned(),
        ));
    }
    authors
}

#[test]
fn the_log_shows_the_canonical_author() {
    let (r, _) = mailmapped_repo();
    assert_eq!(
        log_authors(&r)[0],
        ("Ana García".to_string(), "ana@new.example".to_string())
    );
    // `log.mailmap` does not turn it off: the placeholder decides.
    r.git(&["config", "log.mailmap", "false"]);
    assert_eq!(log_authors(&r)[0].0, "Ana García");
}

#[test]
fn the_detail_shows_the_canonical_author_and_committer() {
    let (r, hash) = mailmapped_repo();
    // The committer is the robot of the second mailmap line.
    r.git(&["config", "user.name", "Robot"]);
    r.git(&["config", "user.email", "robot@ci.example"]);
    r.git(&["commit", "-q", "--amend", "--no-edit", "--allow-empty"]);
    let amended = r.rev_parse("HEAD");
    assert_ne!(amended, hash);
    let git = r.git_exe();
    let id = ObjectId::from_hex(amended.as_bytes()).unwrap();
    let out = git.run(commit_summary_command(git, r.path(), &id)).unwrap();
    let s = parse_commit_summary(&out.stdout).unwrap();
    assert_eq!(
        (s.author_name.as_str(), s.author_email.as_str()),
        ("Ana García", "ana@new.example")
    );
    assert_eq!(
        (s.committer_name.as_str(), s.committer_email.as_str()),
        ("Ramal Test", "test@ramal.invalid")
    );
}
