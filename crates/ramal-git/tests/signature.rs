//! The signature state (PRD 02, stories 43 and 44). The outputs are real:
//! git 2.39.1.windows.1 with its gpg 2.2.29 and ssh-keygen, on commits
//! signed for the occasion (see `docs/research/firmas-mailmap-gitmoji.md`).

use ramal_git::{
    ObjectId, Signature, SignatureStatus, Unverified, commit_object_command, is_signed,
    parse_signature, trust_bug,
};
use ramal_test_support::TestRepo;

const ANA_FPR: &str = "7AED16C1C13C9939CE7E6DC5B705B74107BFEBC1";
const SSH_FPR: &str = "SHA256:dXnLsfO6rVhyQj9fCd49jjD0+Ddj15ewFk+4w+LXHP0";

fn parse(stdout: &[u8], stderr: &[u8]) -> Signature {
    parse_signature(stdout, stderr).unwrap()
}

fn status(stdout: &[u8], stderr: &[u8]) -> SignatureStatus {
    parse(stdout, stderr).status
}

#[test]
fn good_gpg_signature() {
    let s = parse(
        b"G\0Ana Test <ana@example.com>\0B705B74107BFEBC1\x007AED16C1C13C9939CE7E6DC5B705B74107BFEBC1\0ultimate\n",
        b"",
    );
    assert_eq!(
        s,
        Signature {
            status: SignatureStatus::Good,
            signer: "Ana Test <ana@example.com>".into(),
            key: "B705B74107BFEBC1".into(),
            fingerprint: ANA_FPR.into(),
            trust: "ultimate".into(),
        }
    );
}

#[test]
fn good_ssh_signature() {
    let s = parse(
        format!("G\0ana@example.com\0{SSH_FPR}\0{SSH_FPR}\0fully\n").as_bytes(),
        b"",
    );
    assert_eq!(s.status, SignatureStatus::Good);
    assert_eq!(s.signer, "ana@example.com");
    assert_eq!(s.fingerprint, SSH_FPR);
    assert_eq!(s.trust, "fully");
}

#[test]
fn key_not_trusted_is_valid_with_unknown_validity() {
    // gpg with the public key imported but not trusted.
    let s = parse(
        b"U\0Ana Test <ana@example.com>\0B705B74107BFEBC1\x007AED16C1C13C9939CE7E6DC5B705B74107BFEBC1\0undefined\n",
        b"",
    );
    assert_eq!(s.status, SignatureStatus::GoodUnknownValidity);
    assert_eq!(s.trust, "undefined");
    // SSH with a key that is not among the allowed signers.
    let ssh = format!("U\0\0{SSH_FPR}\0{SSH_FPR}\0undefined\n");
    assert_eq!(
        status(ssh.as_bytes(), b""),
        SignatureStatus::GoodUnknownValidity
    );
}

#[test]
fn expired_signature_and_expired_key() {
    let sig = b"X\0Ana Test <ana@example.com>\0B705B74107BFEBC1\x007AED16C1C13C9939CE7E6DC5B705B74107BFEBC1\0ultimate\n";
    assert_eq!(status(sig, b""), SignatureStatus::Expired);
    // `%GT` of an expired key is git's bug; this is the run without it.
    let key = b"Y\0Old Key <old@example.com>\x007BDED629FD5E76BA\x00639AD50FD75F1F2AA62743137BDED629FD5E76BA\n";
    let s = parse(key, b"");
    assert_eq!(s.status, SignatureStatus::Expired);
    assert_eq!(s.trust, "");
}

#[test]
fn revoked_key() {
    let out = b"R\0Revoked Key <rev@example.com>\x005A0E2A6C6EBB529E\x0023B184FDD84C69EE958B37A35A0E2A6C6EBB529E\0undefined\n";
    assert_eq!(status(out, b""), SignatureStatus::Revoked);
}

#[test]
fn bad_signature() {
    // A signed commit whose message was changed afterwards.
    let out = b"B\0Ana Test <ana@example.com>\0B705B74107BFEBC1\0\n";
    let s = parse(out, b"");
    assert_eq!(s.status, SignatureStatus::Bad);
    assert_eq!(s.signer, "Ana Test <ana@example.com>");
}

#[test]
fn missing_key_is_unverified() {
    assert_eq!(
        status(b"E\0\x000498E44A9A47A1B6\0\n", b""),
        SignatureStatus::Unverified(Unverified::MissingKey)
    );
}

#[test]
fn gpg_that_cannot_be_started_is_unverified_not_unsigned() {
    let s = parse(
        b"N\0\0\0\n",
        b"error: cannot spawn C:/nonexistent/gpg.exe: No such file or directory\n",
    );
    assert_eq!(
        s.status,
        SignatureStatus::Unverified(Unverified::CannotSpawn("C:/nonexistent/gpg.exe".into()))
    );
}

#[test]
fn ssh_without_allowed_signers_is_unverified_not_unsigned() {
    assert_eq!(
        status(
            b"N\0\0\0\n",
            b"error: gpg.ssh.allowedSignersFile needs to be configured and exist for ssh signature verification\n",
        ),
        SignatureStatus::Unverified(Unverified::NoAllowedSigners)
    );
}

#[test]
fn ssh_keygen_that_cannot_be_started_is_unverified_not_bad() {
    let err = "error: cannot spawn C:/nonexistent/ssh-keygen.exe: No such file or directory\n";
    let s = parse(b"B\0\0\0\0never\n", format!("{err}{err}").as_bytes());
    assert_eq!(
        s.status,
        SignatureStatus::Unverified(Unverified::CannotSpawn(
            "C:/nonexistent/ssh-keygen.exe".into()
        ))
    );
    // `never` here is not a trust level: nothing was checked.
    assert_eq!(s.trust, "");
}

#[test]
fn n_with_another_error_keeps_what_git_said() {
    assert_eq!(
        status(b"N\0\0\0\n", b"error: something new\n"),
        SignatureStatus::Unverified(Unverified::Other("something new".into()))
    );
}

#[test]
fn the_trust_level_bug_of_git_2_39_is_recognised() {
    // `%GT` of a signature git could not check: exit 3, nothing on stdout.
    assert!(trust_bug(
        "BUG: gpg-interface.c:915: invalid trust level requested -1\n"
    ));
    assert!(trust_bug(
        "error: cannot spawn C:/nonexistent/gpg.exe: No such file or directory\nBUG: gpg-interface.c:915: invalid trust level requested -1\n"
    ));
    assert!(!trust_bug("fatal: bad object deadbeef\n"));
}

#[test]
fn unknown_code_is_a_parse_error() {
    assert!(parse_signature(b"Z\0\0\0\0\n", b"").is_err());
    assert!(parse_signature(b"", b"").is_err());
}

#[test]
fn signed_or_not_comes_from_the_commit_header() {
    let signed = b"tree 02439fb50f442f187d6db9a7b47287b9e3f5d49c\n\
parent df3d2ac42d0fd948f97bc1971499a6a5ce1baf44\n\
author Ana Test <ana@example.com> 1797681013 +0100\n\
committer Ana Test <ana@example.com> 1797681013 +0100\n\
gpgsig -----BEGIN PGP SIGNATURE-----\n \n iIYEABYIAC4WIQR67RbBwTyZOc5+bcW3BbdBB7/rwQUCayZvdRAcYW5hQGV4YW1w\n -----END PGP SIGNATURE-----\n\
\n\
gpg good\n";
    assert!(is_signed(signed));
    let sha256 =
        b"tree 1\nauthor A <a> 1 +0000\ngpgsig-sha256 -----BEGIN SSH SIGNATURE-----\n x\n\nmsg\n";
    assert!(is_signed(sha256));
    // A message that talks about gpgsig is not a header.
    let message = b"tree 1\nauthor A <a> 1 +0000\n\ngpgsig in the message\n";
    assert!(!is_signed(message));
}

#[test]
fn an_unsigned_commit_of_a_real_repo_has_no_signature_header() {
    let mut r = TestRepo::new();
    let hash = r.commit("unsigned");
    let git = r.git_exe();
    let id = ObjectId::from_hex(hash.as_bytes()).unwrap();
    let out = git.run(commit_object_command(git, r.path(), &id)).unwrap();
    assert!(!is_signed(&out.stdout));
}
