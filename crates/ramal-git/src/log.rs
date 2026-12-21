//! `git log -z` in one of three orders with a fixed format: one record per
//! commit, fields separated by US (0x1f), records terminated by NUL.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};

use crate::{Git, GitError, ObjectId, ParseError};

/// Hash, parents, author name, author email, author time, commit time, subject.
/// `%aN` and `%aE` apply the `.mailmap` of the repo (PRD 02, story 45), whatever
/// `log.mailmap` says.
pub const LOG_FORMAT: &str = "%H%x1f%P%x1f%aN%x1f%aE%x1f%at%x1f%ct%x1f%s";
const FIELDS: usize = 7;
const SEP: u8 = 0x1f;

/// The order of the history (PRD 02, story 21). All three show no parent
/// before all of its children, which the graph layout needs (ADR 0001).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LogOrder {
    /// `--date-order`: by commit date.
    #[default]
    Date,
    /// `--author-date-order`: by author date. Slow to start even with a
    /// commit-graph, which does not store the author date.
    AuthorDate,
    /// `--topo-order`: each line of history shown in one piece.
    Topo,
}

impl LogOrder {
    pub fn flag(self) -> &'static str {
        match self {
            Self::Date => "--date-order",
            Self::AuthorDate => "--author-date-order",
            Self::Topo => "--topo-order",
        }
    }
}

/// Which refs the history starts from (PRD story 12 and 22; PRD 02,
/// stories 16-20).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogScope {
    /// `--branches`, plus the tags and the remote branches unless hidden.
    All {
        tags: bool,
        remotes: bool,
        /// Remotes whose branches are left out even with `remotes`: one
        /// `--exclude=<remote>/*` each before `--remotes` (PRD 04, story 14).
        hidden_remotes: Vec<String>,
        /// Commits whose history is loaded too: the bases of the stashes
        /// (PRD 01, story 38).
        also: Vec<ObjectId>,
    },
    /// Only what these refs reach, by their full names (`refs/heads/main`,
    /// so a tag with the same name is not taken for it) or `HEAD`. Passed
    /// on the standard input: no limit of the command line, and no rules of
    /// `--exclude` to follow.
    Refs(Vec<String>),
}

impl Default for LogScope {
    fn default() -> Self {
        Self::All {
            tags: true,
            remotes: true,
            hidden_remotes: Vec::new(),
            also: Vec::new(),
        }
    }
}

/// How the log is read besides its refs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LogOptions {
    pub order: LogOrder,
    /// `--first-parent`: from each merge, only its first parent is
    /// followed. `%P` still lists all the parents (PRD 02, story 23).
    pub first_parent: bool,
}

/// `git log -z <order> [--first-parent] --format=… <refs> --`. With
/// [`LogScope::Refs`] the refs go on the standard input: start it with
/// [`spawn_log`], which writes them.
pub fn log_command(git: &Git, repo: &Path, scope: &LogScope, options: LogOptions) -> Command {
    let mut cmd = git.command(Some(repo));
    cmd.args(["log", "-z", options.order.flag(), "--no-show-signature"]);
    if options.first_parent {
        cmd.arg("--first-parent");
    }
    cmd.arg(format!("--format={LOG_FORMAT}"));
    match scope {
        LogScope::All {
            tags,
            remotes,
            hidden_remotes,
            also,
        } => {
            cmd.arg("--branches");
            if *tags {
                cmd.arg("--tags");
            }
            if *remotes {
                // A remote name has no `*`, `?` or `[`: git refuses them.
                for r in hidden_remotes {
                    cmd.arg(format!("--exclude={r}/*"));
                }
                cmd.arg("--remotes");
            }
            cmd.args(also.iter().map(ObjectId::to_string));
        }
        LogScope::Refs(_) => {
            cmd.arg("--stdin").stdin(Stdio::piped());
        }
    }
    cmd.arg("--");
    cmd
}

/// The log as said in an error: with the order that was used, and its refs.
pub fn log_command_line(scope: &LogScope, options: LogOptions) -> String {
    let mut s = format!("git log {}", options.order.flag());
    if options.first_parent {
        s.push_str(" --first-parent");
    }
    match scope {
        LogScope::All {
            tags,
            remotes,
            hidden_remotes,
            ..
        } => {
            s.push_str(" --branches");
            if *tags {
                s.push_str(" --tags");
            }
            if *remotes {
                for r in hidden_remotes {
                    s.push_str(&format!(" --exclude={r}/*"));
                }
                s.push_str(" --remotes");
            }
        }
        LogScope::Refs(refs) => {
            s.push_str(" --stdin <");
            s.push_str(&refs.join(" "));
            s.push('>');
        }
    }
    s
}

/// Starts [`log_command`] with its output piped and, for
/// [`LogScope::Refs`], writes the refs on its input and closes it. git
/// reads all of them before it writes anything, so this does not block.
pub fn spawn_log(
    git: &Git,
    repo: &Path,
    scope: &LogScope,
    options: LogOptions,
) -> Result<Child, GitError> {
    let mut cmd = log_command(git, repo, scope, options);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let spawn_error = |source| GitError::Spawn {
        command: log_command_line(scope, options),
        source,
    };
    let mut child = cmd.spawn().map_err(spawn_error)?;
    if let LogScope::Refs(refs) = scope {
        let mut input = String::with_capacity(refs.iter().map(|r| r.len() + 1).sum());
        for r in refs {
            input.push_str(r);
            input.push('\n');
        }
        let mut stdin = child.stdin.take().expect("piped");
        if let Err(e) = stdin.write_all(input.as_bytes()) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(spawn_error(e));
        }
    }
    Ok(child)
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
