//! The signature state of a commit (PRD 02, stories 43 and 44). Whether a
//! commit is signed comes from its `gpgsig` header, which launches nothing;
//! only a signed commit is verified, in a process of its own, because git
//! runs gpg or ssh-keygen for it (≈ 50 ms each).
//!
//! `%G?` is not enough by itself: git says `N` ("no signature") when it
//! cannot launch gpg or `allowedSignersFile` is missing, and `B` ("bad")
//! when it cannot launch ssh-keygen. Its stderr tells them apart.

use std::path::Path;
use std::process::Command;

use crate::{Git, ObjectId, ParseError};

/// `git cat-file commit <hash>`: the raw commit, to read its headers.
pub fn commit_object_command(git: &Git, repo: &Path, id: &ObjectId) -> Command {
    let mut cmd = git.command(Some(repo));
    cmd.args(["cat-file", "commit"]).arg(id.to_string());
    cmd
}

/// Whether a raw commit (`cat-file commit`) carries a signature: a
/// `gpgsig` header (SHA-1) or `gpgsig-sha256` before the blank line.
pub fn is_signed(raw: &[u8]) -> bool {
    raw.split(|b| *b == b'\n')
        .take_while(|line| !line.is_empty())
        .any(|line| line.starts_with(b"gpgsig ") || line.starts_with(b"gpgsig-sha256 "))
}

const FORMAT: &str = "--format=%G?%x00%GS%x00%GK%x00%GF%x00%GT";
/// Without the trust level: git 2.39 hits a `BUG` (exit 3, no output)
/// asking `%GT` of a signature it could not check.
const FORMAT_NO_TRUST: &str = "--format=%G?%x00%GS%x00%GK%x00%GF";

/// `git show -s --no-show-signature --format=%G?…`: verifies the
/// signature. Its stderr counts: see [`parse_signature`].
pub fn signature_command(git: &Git, repo: &Path, id: &ObjectId) -> Command {
    show(git, repo, id, FORMAT)
}

/// [`signature_command`] without `%GT`, for when that one fails with
/// [`trust_bug`].
pub fn signature_command_without_trust(git: &Git, repo: &Path, id: &ObjectId) -> Command {
    show(git, repo, id, FORMAT_NO_TRUST)
}

fn show(git: &Git, repo: &Path, id: &ObjectId, format: &str) -> Command {
    let mut cmd = git.command(Some(repo));
    cmd.args([
        "show",
        "-s",
        "--no-show-signature",
        "--encoding=UTF-8",
        format,
    ])
    .arg(id.to_string());
    cmd
}

/// Whether a failed [`signature_command`] is git's `%GT` bug, and must be
/// run again with [`signature_command_without_trust`].
pub fn trust_bug(stderr: &str) -> bool {
    stderr.contains("invalid trust level")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signature {
    pub status: SignatureStatus,
    /// `%GS`: the signer, `Name <email>` for gpg, the principal for SSH.
    pub signer: String,
    /// `%GK`: the key id.
    pub key: String,
    /// `%GF`: the fingerprint.
    pub fingerprint: String,
    /// `%GT`: `ultimate`, `fully`, `marginal`, `never` or `undefined`.
    /// Empty when git could not give it.
    pub trust: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignatureStatus {
    /// `G`.
    Good,
    /// `U`: good, but the validity of the key is unknown.
    GoodUnknownValidity,
    /// `X` (the signature) or `Y` (the key).
    Expired,
    /// `R`.
    Revoked,
    /// `B`, when git could run the program that checks it.
    Bad,
    /// Signed, but it could not be checked.
    Unverified(Unverified),
}

/// Why a signature could not be checked (story 44).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unverified {
    /// `E`: gpg does not have the key.
    MissingKey,
    /// SSH without `gpg.ssh.allowedSignersFile`.
    NoAllowedSigners,
    /// gpg, gpgsm or ssh-keygen could not be started: the program named.
    CannotSpawn(String),
    /// Something else, as git said it (its first error line), or empty.
    Other(String),
}

/// Parses the output of [`signature_command`] (or the one without trust)
/// for a commit that [`is_signed`]. Stderr goes first: with an error in it,
/// an `N` or a `B` means "could not check", never "unsigned" or "bad".
pub fn parse_signature(stdout: &[u8], stderr: &[u8]) -> Result<Signature, ParseError> {
    let err = || ParseError::new("signature", stdout);
    let out = stdout.strip_suffix(b"\n").unwrap_or(stdout);
    let mut f = out.split(|b| *b == 0);
    let code = f.next().ok_or_else(err)?;
    let mut text = || String::from_utf8_lossy(f.next().unwrap_or_default()).into_owned();
    let (signer, key, fingerprint, trust) = (text(), text(), text(), text());
    let stderr = String::from_utf8_lossy(stderr);
    let spawn = cannot_spawn(&stderr);
    let unverified = |why| SignatureStatus::Unverified(why);
    let status = match code {
        b"G" => SignatureStatus::Good,
        b"U" => SignatureStatus::GoodUnknownValidity,
        b"X" | b"Y" => SignatureStatus::Expired,
        b"R" => SignatureStatus::Revoked,
        b"B" => match spawn {
            Some(program) => unverified(Unverified::CannotSpawn(program)),
            None => SignatureStatus::Bad,
        },
        b"E" => unverified(Unverified::MissingKey),
        b"N" => unverified(if let Some(program) = spawn {
            Unverified::CannotSpawn(program)
        } else if stderr.contains("allowedSignersFile") {
            Unverified::NoAllowedSigners
        } else {
            Unverified::Other(first_error(&stderr))
        }),
        _ => return Err(err()),
    };
    // `never` is what git says of a signature it did not get to check.
    let trust = match status {
        SignatureStatus::Unverified(_) => String::new(),
        _ => trust,
    };
    Ok(Signature {
        status,
        signer,
        key,
        fingerprint,
        trust,
    })
}

/// `error: cannot spawn <program>: <why>`: the program.
fn cannot_spawn(stderr: &str) -> Option<String> {
    stderr.lines().find_map(|line| {
        let rest = line.split_once("cannot spawn ")?.1;
        let program = rest.rsplit_once(": ").map_or(rest, |(p, _)| p);
        Some(program.trim().to_string())
    })
}

fn first_error(stderr: &str) -> String {
    stderr
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("BUG:"))
        .map(|l| l.strip_prefix("error: ").unwrap_or(l).to_string())
        .unwrap_or_default()
}
