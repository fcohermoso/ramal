//! `git log -z --date-order` with a fixed format: one record per commit,
//! fields separated by US (0x1f), records terminated by NUL.

use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::Command;

use crate::{Git, ObjectId, ParseError};

/// Hash, parents, author name, author email, author time, commit time, subject.
/// `%aN` and `%aE` apply the `.mailmap` of the repo (PRD 02, story 45), whatever
/// `log.mailmap` says.
pub const LOG_FORMAT: &str = "%H%x1f%P%x1f%aN%x1f%aE%x1f%at%x1f%ct%x1f%s";
const FIELDS: usize = 7;
const SEP: u8 = 0x1f;

/// Which refs the history starts from (PRD story 12 and 22).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogScope {
    pub remotes: bool,
    /// Only what this ref reaches. Its full name (`refs/heads/main`), so
    /// that a tag with the same name is not taken for it.
    pub branch: Option<String>,
    /// Commits whose history is loaded too when all branches are: the bases
    /// of the stashes (PRD 01, story 38).
    pub also: Vec<ObjectId>,
}

/// `git log -z --date-order --format=… --branches --tags [--remotes]
/// [<also>…]`, or one branch instead of all of them.
pub fn log_command(git: &Git, repo: &Path, scope: LogScope) -> Command {
    let mut cmd = git.command(Some(repo));
    cmd.args(["log", "-z", "--date-order", "--no-show-signature"]);
    cmd.arg(format!("--format={LOG_FORMAT}"));
    match scope.branch {
        Some(branch) => {
            cmd.arg(branch);
        }
        None => {
            cmd.args(["--branches", "--tags"]);
            if scope.remotes {
                cmd.arg("--remotes");
            }
            cmd.args(scope.also.iter().map(ObjectId::to_string));
        }
    }
    cmd.arg("--");
    cmd
}

/// One commit of the log, borrowing from the read buffer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogRecord<'a> {
    pub hash: ObjectId,
    parents: &'a [u8],
    pub author_name: &'a [u8],
    pub author_email: &'a [u8],
    pub author_time: i64,
    pub commit_time: i64,
    pub subject: &'a [u8],
}

impl LogRecord<'_> {
    /// Parents in git's order (first parent first). Already validated.
    pub fn parents(&self) -> impl Iterator<Item = ObjectId> + '_ {
        self.parents
            .split(|b| *b == b' ')
            .filter(|p| !p.is_empty())
            .map(|p| ObjectId::from_hex(p).expect("validated when parsed"))
    }

    pub fn parent_count(&self) -> usize {
        self.parents
            .split(|b| *b == b' ')
            .filter(|p| !p.is_empty())
            .count()
    }
}

/// Parses one record (without its NUL terminator).
pub fn parse_log_record(raw: &[u8]) -> Result<LogRecord<'_>, ParseError> {
    let err = || ParseError::new("log record", raw);
    let mut f = raw.split(|b| *b == SEP);
    let mut next = || f.next().ok_or_else(err);
    let hash = ObjectId::from_hex(next()?).ok_or_else(err)?;
    let parents = next()?;
    if !parents
        .split(|b| *b == b' ')
        .filter(|p| !p.is_empty())
        .all(|p| ObjectId::from_hex(p).is_some())
    {
        return Err(err());
    }
    let author_name = next()?;
    let author_email = next()?;
    let author_time = parse_time(next()?).ok_or_else(err)?;
    let commit_time = parse_time(next()?).ok_or_else(err)?;
    let subject = next()?;
    if f.next().is_some() {
        return Err(err());
    }
    debug_assert_eq!(FIELDS, 7);
    Ok(LogRecord {
        hash,
        parents,
        author_name,
        author_email,
        author_time,
        commit_time,
        subject,
    })
}

fn parse_time(b: &[u8]) -> Option<i64> {
    std::str::from_utf8(b).ok()?.parse().ok()
}

/// Reads records one by one from the stdout of [`log_command`].
pub struct LogReader<R> {
    reader: BufReader<R>,
    buf: Vec<u8>,
}

impl<R: Read> LogReader<R> {
    pub fn new(inner: R) -> Self {
        Self {
            reader: BufReader::with_capacity(1 << 16, inner),
            buf: Vec::with_capacity(256),
        }
    }

    /// The next record, `Ok(None)` at the end of the stream.
    pub fn next_record(&mut self) -> Result<Option<LogRecord<'_>>, crate::GitError> {
        self.buf.clear();
        let n =
            self.reader
                .read_until(0, &mut self.buf)
                .map_err(|source| crate::GitError::Spawn {
                    command: "git log (reading output)".into(),
                    source,
                })?;
        if n == 0 {
            return Ok(None);
        }
        if self.buf.last() == Some(&0) {
            self.buf.pop();
        }
        // Git separates -z records with NUL but may still add a newline
        // between them; it is never part of a hash.
        let start = self.buf.iter().take_while(|b| **b == b'\n').count();
        if start == self.buf.len() {
            return Ok(None);
        }
        Ok(Some(parse_log_record(&self.buf[start..])?))
    }
}
