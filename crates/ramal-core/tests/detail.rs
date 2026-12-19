//! The commit detail of a session (PRD stories 27-31): summary and changed
//! files of a commit, read with three git processes in parallel and kept in
//! an LRU cache of 50; and the detail of the uncommitted changes.

use std::sync::Arc;

use ramal_core::{CommitDetail, RepoSession};
use ramal_git::{ChangeKind, Lines, ObjectId, Repo};
use ramal_test_support::TestRepo;

fn open(repo: &TestRepo) -> RepoSession {
    RepoSession::new(Repo::open(repo.git_exe(), repo.path()).unwrap())
}

fn id(hex: &str) -> ObjectId {
    ObjectId::from_hex(hex.as_bytes()).unwrap()
}

fn paths(d: &CommitDetail) -> Vec<&str> {
    d.files.iter().map(|f| f.path.as_str()).collect()
}

#[test]
fn a_commit_detail_has_its_summary_and_files() {
    let mut r = TestRepo::new();
    r.write("a.txt", "1\n");
    let root = r.commit_all("root");
    r.write("a.txt", "1\n2\n");
    r.write("b/c.txt", "c\n");
    let second = r.commit_all("Second\n\nBody line.");

    let reader = open(&r).details();
    let d = reader.commit(id(&second)).unwrap();
    assert_eq!(d.summary.parents, [id(&root)]);
    assert_eq!(d.summary.author_email, "test@ramal.invalid");
    assert_eq!(d.summary.message, "Second\n\nBody line.");
    assert_eq!(paths(&d), ["a.txt", "b/c.txt"]);
    assert_eq!(
        d.files[0].lines,
        Lines::Counted {
            added: 1,
            deleted: 0
        }
    );

    let root = reader.commit(id(&root)).unwrap();
    assert!(root.summary.parents.is_empty());
    assert_eq!(root.files[0].kind, ChangeKind::Added);
}

#[test]
fn details_come_from_an_lru_cache_of_50() {
    let mut r = TestRepo::new();
    let hashes: Vec<String> = (0..52).map(|i| r.commit(&format!("c{i}"))).collect();
    let reader = open(&r).details();
    let first = reader.commit(id(&hashes[0])).unwrap();
    assert!(Arc::ptr_eq(&first, &reader.commit(id(&hashes[0])).unwrap()));

    // 50 other commits push the first one out.
    for h in &hashes[1..51] {
        reader.commit(id(h)).unwrap();
    }
    assert!(!Arc::ptr_eq(
        &first,
        &reader.commit(id(&hashes[0])).unwrap()
    ));
}

#[test]
fn readers_of_one_session_share_the_cache() {
    let mut r = TestRepo::new();
    let h = r.commit("c");
    let session = open(&r);
    let a = session.details().commit(id(&h)).unwrap();
    let b = session.details().commit(id(&h)).unwrap();
    assert!(Arc::ptr_eq(&a, &b));
}

#[test]
fn an_unknown_commit_is_an_error() {
    let mut r = TestRepo::new();
    r.commit("c");
    let missing = id("1234567890123456789012345678901234567890");
    assert!(open(&r).details().commit(missing).is_err());
}

#[test]
fn the_uncommitted_detail_lists_untracked_files_as_added() {
    let mut r = TestRepo::new();
    r.write("tracked.txt", "a\n");
    r.commit_all("base");
    r.write("tracked.txt", "a\nb\n");
    r.write("new.txt", "n\n");
    let files = open(&r).details().uncommitted().unwrap();
    let got: Vec<(&str, ChangeKind, Lines)> = files
        .iter()
        .map(|f| (f.path.as_str(), f.kind, f.lines))
        .collect();
    assert_eq!(
        got,
        [
            (
                "tracked.txt",
                ChangeKind::Modified,
                Lines::Counted {
                    added: 1,
                    deleted: 0
                }
            ),
            ("new.txt", ChangeKind::Added, Lines::Unknown),
        ]
    );
}

#[test]
fn the_uncommitted_detail_works_without_commits() {
    let r = TestRepo::new();
    r.write("first.txt", "f\n");
    let files = open(&r).details().uncommitted().unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].kind, ChangeKind::Added);
}

#[test]
fn an_unsigned_commit_has_no_signature() {
    let mut r = TestRepo::new();
    let hash = r.commit("unsigned");
    assert_eq!(open(&r).details().signature(id(&hash)).unwrap(), None);
}

/// An SSH key made for the test, or `None` without ssh-keygen.
fn ssh_key(dir: &std::path::Path) -> Option<std::path::PathBuf> {
    let key = dir.join("id");
    let made = std::process::Command::new("ssh-keygen")
        .args([
            "-q",
            "-t",
            "ed25519",
            "-N",
            "",
            "-C",
            "test@ramal.invalid",
            "-f",
        ])
        .arg(&key)
        .stdin(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    made.then_some(key)
}

#[test]
fn an_ssh_signature_is_unverified_without_allowed_signers_and_good_with_them() {
    use ramal_git::{SignatureStatus, Unverified};
    let keys = tempfile::tempdir().unwrap();
    let Some(key) = ssh_key(keys.path()) else {
        eprintln!("ssh-keygen is not available: skipped");
        return;
    };
    let r = TestRepo::new();
    // SSH signatures came in git 2.34; CI also runs 2.31.
    if r.git_exe().version() < ramal_git::GitVersion::new(2, 34, 0) {
        eprintln!("git without SSH signatures: skipped");
        return;
    }
    let public = key.with_extension("pub");
    let public = public.to_str().unwrap().replace('\\', "/");
    r.git(&["config", "gpg.format", "ssh"]);
    r.git(&["config", "user.signingkey", &public]);
    r.write("a.txt", "1\n");
    r.git(&["add", "."]);
    r.git(&["commit", "-q", "-S", "-m", "signed"]);
    let hash = r.rev_parse("HEAD");
    let details = open(&r).details();

    let s = details.signature(id(&hash)).unwrap().expect("signed");
    assert_eq!(
        s.status,
        SignatureStatus::Unverified(Unverified::NoAllowedSigners)
    );

    let allowed = keys.path().join("allowed");
    let line = std::fs::read_to_string(key.with_extension("pub")).unwrap();
    std::fs::write(&allowed, format!("test@ramal.invalid {line}")).unwrap();
    let allowed = allowed.to_str().unwrap().replace('\\', "/");
    r.git(&["config", "gpg.ssh.allowedSignersFile", &allowed]);
    let s = details.signature(id(&hash)).unwrap().expect("signed");
    assert_eq!(s.status, SignatureStatus::Good);
    assert_eq!(s.signer, "test@ramal.invalid");
    assert!(s.fingerprint.starts_with("SHA256:"), "{s:?}");
}
