//! The identity of the commits, `user.name` and `user.email`, in the two
//! levels Ramal edits (PRD 04, stories 4-6): what this repo says, what the
//! global configuration says and which one applies, from where.

use std::path::{Path, PathBuf};

use ramal_git::{ConfigEntry, ConfigLevel, ConfigScope, GitError, Repo, RepoConfig};

/// The two keys of the identity.
pub const IDENTITY_KEYS: [&str; 2] = ["user.name", "user.email"];

/// `user.name` and `user.email` of a repo.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Identity {
    pub name: Levels,
    pub email: Levels,
}

/// One key in each level.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Levels {
    /// What `.git/config` says, or `None` ("Sin valor").
    pub local: Option<String>,
    /// What the global file says.
    pub global: Option<String>,
    /// What git applies, if anything.
    pub applied: Option<Applied>,
}

impl Levels {
    pub fn get(&self, level: ConfigLevel) -> Option<&str> {
        match level {
            ConfigLevel::Local => self.local.as_deref(),
            ConfigLevel::Global => self.global.as_deref(),
        }
    }
}

/// The value that applies and where it comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    pub value: String,
    pub from: Source,
}

/// Where the value that applies is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// The value of this repo shown in the panel.
    Local,
    /// The global value shown in the panel.
    Global,
    /// Somewhere the panel does not edit: an `include`, an `includeIf`,
    /// the system configuration, `config.worktree` or the command line.
    /// `file` is its path, when it comes from a file.
    Elsewhere {
        scope: ConfigScope,
        file: Option<PathBuf>,
    },
}

impl Identity {
    /// Reads it with git (two processes). Blocks.
    pub fn read(repo: &Repo) -> Result<Self, GitError> {
        Ok(Self::from_config(&repo.read_config()?, repo.root()))
    }

    /// From what [`Repo::read_config`] gave for the repo at `root`.
    pub fn from_config(config: &RepoConfig, root: &Path) -> Self {
        let levels = |key: &str| {
            let own = |level| {
                config
                    .own_value(level, key)
                    .map(|e| e.value.clone().unwrap_or_default())
            };
            Levels {
                local: own(ConfigLevel::Local),
                global: own(ConfigLevel::Global),
                applied: config.applied(key).map(|e| applied(e, config, key, root)),
            }
        };
        Self {
            name: levels(IDENTITY_KEYS[0]),
            email: levels(IDENTITY_KEYS[1]),
        }
    }

    pub fn key(&self, key: &str) -> &Levels {
        if key == IDENTITY_KEYS[1] {
            &self.email
        } else {
            &self.name
        }
    }
}

/// Where `e`, the value that applies, comes from: the own value of a level
/// if it is that very entry (same scope, file and value).
fn applied(e: &ConfigEntry, config: &RepoConfig, key: &str, root: &Path) -> Applied {
    let value = e.value.clone().unwrap_or_default();
    let is_own = |level: ConfigLevel| {
        config
            .own_value(level, key)
            .is_some_and(|o| o.scope == e.scope && o.origin == e.origin && o.value == e.value)
    };
    let from = if is_own(ConfigLevel::Local) {
        Source::Local
    } else if is_own(ConfigLevel::Global) {
        Source::Global
    } else {
        Source::Elsewhere {
            scope: e.scope,
            file: e.file().map(|f| resolve(root, f)),
        }
    };
    Applied { value, from }
}

/// The path of a file git names relative to the root of the repo, as a
/// whole path without `..`.
fn resolve(root: &Path, file: &str) -> PathBuf {
    let joined = root.join(file);
    dunce::canonicalize(&joined).unwrap_or(joined)
}

/// Whether a value can be saved (story 5): git would take a line break as
/// the end of it.
pub fn valid_value(value: &str) -> bool {
    !value.contains(['\n', '\r'])
}
