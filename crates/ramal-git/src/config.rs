//! Reading the configuration of git that the repository settings show
//! (PRD 04, "Git"): the identity of each level and, for later, the
//! remotes and the branches that follow them. Everything through
//! `git config`, never by reading the files.

use crate::{Git, GitError, ParseError, Repo};

/// The keys the repository settings read, as `git config --get-regexp`
/// matches them (section and variable in lower case).
pub const CONFIG_KEYS: &str =
    r"^(user\.(name|email)|remote\..*|branch\..*\.(remote|merge|pushremote)|remote\.pushdefault)$";

/// Where a value of the configuration was read, as `--show-scope` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigScope {
    System,
    Global,
    Local,
    /// `config.worktree`, with `extensions.worktreeConfig`.
    Worktree,
    /// `-c` or `GIT_CONFIG_*`.
    Command,
    /// A scope this version of Ramal does not know.
    Unknown,
}

impl ConfigScope {
    fn parse(s: &str) -> Self {
        match s {
            "system" => Self::System,
            "global" => Self::Global,
            "local" => Self::Local,
            "worktree" => Self::Worktree,
            "command" => Self::Command,
            _ => Self::Unknown,
        }
    }
}

/// The level that Ramal writes: `--local` or `--global`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConfigLevel {
    Local,
    Global,
}

impl ConfigLevel {
    pub fn flag(self) -> &'static str {
        match self {
            Self::Local => "--local",
            Self::Global => "--global",
        }
    }

    pub fn scope(self) -> ConfigScope {
        match self {
            Self::Local => ConfigScope::Local,
            Self::Global => ConfigScope::Global,
        }
    }
}

/// One value, as git lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigEntry {
    pub scope: ConfigScope,
    /// As `--show-origin` says it: `file:<path>`, with the path relative to
    /// the root of the repo for its own file (`file:.git/config`).
    pub origin: String,
    /// In lower case but for the subsection (`remote.Origin.url`).
    pub key: String,
    /// `None` for a key without `=`, which git reads as true.
    pub value: Option<String>,
}

impl ConfigEntry {
    /// The file it was read from, if it comes from one.
    pub fn file(&self) -> Option<&str> {
        self.origin.strip_prefix("file:")
    }
}

/// The configuration of a repo, in the order git reads it: the last value
/// of a key is the one that applies.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RepoConfig {
    /// Every level, includes followed: what git applies.
    pub effective: Vec<ConfigEntry>,
    /// The same, without following `include` and `includeIf`: only what
    /// the files of each level say themselves, which is what `--local` and
    /// `--global` write.
    pub own: Vec<ConfigEntry>,
}

impl RepoConfig {
    /// The value that applies for `key`, and where it comes from.
    pub fn applied(&self, key: &str) -> Option<&ConfigEntry> {
        self.effective.iter().rev().find(|e| e.key == key)
    }

    /// The value the file of `level` itself has for `key`: the last one, as
    /// git would read it from that file alone.
    pub fn own_value(&self, level: ConfigLevel, key: &str) -> Option<&ConfigEntry> {
        self.own
            .iter()
            .rev()
            .find(|e| e.key == key && e.scope == level.scope())
    }
}

/// The records of `git config -z --show-scope --show-origin --get-regexp`:
/// `scope NUL origin NUL key LF value NUL`, or `… key NUL` without a value.
pub fn parse_config(out: &[u8]) -> Result<Vec<ConfigEntry>, ParseError> {
    let err = || ParseError::new("git config -z --show-scope --show-origin", out);
    let text = std::str::from_utf8(out).map_err(|_| err())?;
    let mut fields = text.split('\0');
    let mut entries = Vec::new();
    while let Some(scope) = fields.next() {
        if scope.is_empty() {
            // The NUL that ends the last record.
            break;
        }
        let origin = fields.next().ok_or_else(err)?;
        let rest = fields.next().ok_or_else(err)?;
        let (key, value) = match rest.split_once('\n') {
            Some((k, v)) => (k, Some(v.to_string())),
            None => (rest, None),
        };
        entries.push(ConfigEntry {
            scope: ConfigScope::parse(scope),
            origin: origin.to_string(),
            key: key.to_string(),
            value,
        });
    }
    Ok(entries)
}

impl Repo {
    /// The identity, the remotes and what follows them, as git applies them
    /// and as each file says (PRD 04, "Git"). Two processes, one with the
    /// includes and one without. Blocks on git.
    pub fn read_config(&self) -> Result<RepoConfig, GitError> {
        let read = |includes: &str| -> Result<Vec<ConfigEntry>, GitError> {
            let git: &Git = self.git();
            let mut cmd = git.command(Some(self.root()));
            cmd.args([
                "config",
                "-z",
                "--show-scope",
                "--show-origin",
                includes,
                "--get-regexp",
                CONFIG_KEYS,
            ]);
            match git.run(cmd) {
                Ok(out) => Ok(parse_config(&out.stdout)?),
                // Nothing matches.
                Err(GitError::Failed { code: Some(1), .. }) => Ok(Vec::new()),
                Err(e) => Err(e),
            }
        };
        Ok(RepoConfig {
            effective: read("--includes")?,
            own: read("--no-includes")?,
        })
    }
}
