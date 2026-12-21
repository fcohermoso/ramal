use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use crate::locate::{Candidate, LocateEnv};
use crate::{GitError, GitVersion, MIN_GIT_VERSION};

/// A located git executable of a supported version.
#[derive(Clone, Debug)]
pub struct Git {
    path: PathBuf,
    version: GitVersion,
    /// Set on every command, after Ramal's own: tests point
    /// `GIT_CONFIG_GLOBAL` at a file of their own with it.
    env: Vec<(OsString, OsString)>,
}

impl Git {
    /// Finds git on this machine. `user_path` is the `git.path` setting.
    pub fn locate(user_path: Option<&Path>) -> Result<Self, GitError> {
        Self::locate_in(&LocateEnv::from_system(user_path))
    }

    /// Takes the first existing candidate and checks its version. A found git
    /// that is too old is an error: Ramal does not keep looking.
    pub fn locate_in(env: &LocateEnv) -> Result<Self, GitError> {
        let candidates = env.candidates();
        let found = candidates.iter().find(|c| c.path.is_file() && usable(c));
        let Some(found) = found else {
            return Err(GitError::NotFound {
                searched: candidates.into_iter().map(|c| c.path).collect(),
            });
        };
        Self::at(&found.path)
    }

    /// Uses the git at `path`, checking its version.
    pub fn at(path: &Path) -> Result<Self, GitError> {
        let mut cmd = command_for(path);
        cmd.arg("--version");
        let out = run(cmd)?;
        let version =
            GitVersion::parse(&out.stdout).ok_or_else(|| GitError::UnreadableVersion {
                path: path.to_path_buf(),
                output: String::from_utf8_lossy(&out.stdout).into_owned(),
            })?;
        if version < MIN_GIT_VERSION {
            return Err(GitError::TooOld {
                path: path.to_path_buf(),
                found: version,
            });
        }
        Ok(Self {
            path: path.to_path_buf(),
            version,
            env: Vec::new(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn version(&self) -> GitVersion {
        self.version
    }

    /// This git with `key=value` in the environment of every command it
    /// starts.
    pub fn with_env(mut self, key: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.env.push((key.into(), value.into()));
        self
    }

    /// The only way Ramal starts git. The environment makes the output
    /// parseable and stable: `LC_ALL=C` and an empty `LANGUAGE` (English
    /// messages, C collation), no terminal prompts, no pager, no colour,
    /// and no console window on Windows.
    pub fn command(&self, repo: Option<&Path>) -> Command {
        let mut cmd = command_for(&self.path);
        cmd.envs(self.env.iter().map(|(k, v)| (k, v)));
        if let Some(repo) = repo {
            cmd.arg("-C").arg(repo);
        }
        // log.showSignature=true puts gpg's output before any --format of
        // log and show, and nothing of Ramal parses that; %G? still works.
        cmd.args([
            "--no-pager",
            "-c",
            "color.ui=never",
            "-c",
            "log.showSignature=false",
        ]);
        cmd
    }

    /// Runs a command to completion and fails with git's own output if it
    /// exits with an error.
    pub fn run(&self, cmd: Command) -> Result<Output, GitError> {
        run(cmd)
    }

    /// Starts a command without waiting for it, such as an external tool
    /// with its own window. A thread reaps it when it ends.
    pub fn spawn(&self, mut cmd: Command) -> Result<(), GitError> {
        let mut child = cmd
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|source| GitError::Spawn {
                command: describe(&cmd),
                source,
            })?;
        std::thread::spawn(move || child.wait());
        Ok(())
    }
}

fn command_for(path: &Path) -> Command {
    let mut cmd = Command::new(path);
    cmd.env("LC_ALL", "C")
        .env("LANGUAGE", "")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Renders a command line for error messages.
pub(crate) fn describe(cmd: &Command) -> String {
    let mut s = cmd.get_program().to_string_lossy().into_owned();
    for a in cmd.get_args() {
        s.push(' ');
        s.push_str(&a.to_string_lossy());
    }
    s
}

fn run(mut cmd: Command) -> Result<Output, GitError> {
    let out = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|source| GitError::Spawn {
            command: describe(&cmd),
            source,
        })?;
    if !out.status.success() {
        return Err(GitError::Failed {
            command: describe(&cmd),
            code: out.status.code(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        });
    }
    Ok(out)
}

fn usable(c: &Candidate) -> bool {
    !c.requires_xcode_tools || xcode_tools_installed()
}

fn xcode_tools_installed() -> bool {
    Command::new("xcode-select")
        .arg("-p")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}
