//! `git status --porcelain=v2 -z`: the files that differ from HEAD.

use std::path::Path;
use std::process::Command;

use crate::Git;

pub fn status_command(git: &Git, repo: &Path) -> Command {
    let mut cmd = git.command(Some(repo));
    // -uall: untracked files one by one, not their folders.
    cmd.args(["status", "--porcelain=v2", "-z", "-uall"]);
    cmd
}

/// Number of files in the output of [`status_command`]. A rename (`2`)
/// carries its original path as one more NUL-terminated field.
pub fn count_status_entries(out: &[u8]) -> usize {
    let mut fields = out.split(|b| *b == 0).filter(|f| !f.is_empty());
    let mut n = 0;
    while let Some(f) = fields.next() {
        match f.first() {
            Some(b'1' | b'u' | b'?') => n += 1,
            Some(b'2') => {
                n += 1;
                fields.next();
            }
            _ => {}
        }
    }
    n
}

/// Untracked files (`?`) in the output of [`status_command`], one by one.
pub fn count_untracked(out: &[u8]) -> usize {
    let mut fields = out.split(|b| *b == 0).filter(|f| !f.is_empty());
    let mut n = 0;
    while let Some(f) = fields.next() {
        match f.first() {
            Some(b'?') => n += 1,
            // The original path of a rename is a field of its own.
            Some(b'2') => {
                fields.next();
            }
            _ => {}
        }
    }
    n
}
