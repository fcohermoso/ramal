use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Windows,
    MacOs,
    Other,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Other
        }
    }
}

/// A place where git may live.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub path: PathBuf,
    /// `/usr/bin/git` on macOS is a shim: running it without the Xcode
    /// Command Line Tools opens the system install dialog, so `xcode-select -p`
    /// must succeed before it is run.
    pub requires_xcode_tools: bool,
}

/// What the search depends on, so it can be tested on any OS.
#[derive(Clone, Debug)]
pub struct LocateEnv {
    pub platform: Platform,
    /// `git.path` from the user's settings.
    pub user_path: Option<PathBuf>,
    pub path_var: Option<OsString>,
    pub program_files: Option<PathBuf>,
    pub program_files_x86: Option<PathBuf>,
    pub local_app_data: Option<PathBuf>,
}

const MACOS_SHIM: &str = "/usr/bin/git";

impl LocateEnv {
    pub fn from_system(user_path: Option<&Path>) -> Self {
        let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
        Self {
            platform: Platform::current(),
            user_path: user_path.map(Path::to_path_buf),
            path_var: std::env::var_os("PATH"),
            program_files: var("ProgramFiles"),
            program_files_x86: var("ProgramFiles(x86)"),
            local_app_data: var("LOCALAPPDATA"),
        }
    }

    /// Candidates in search order, without duplicates: the user's setting,
    /// the `PATH`, then the usual install locations of the platform.
    pub fn candidates(&self) -> Vec<Candidate> {
        let exe = if self.platform == Platform::Windows {
            "git.exe"
        } else {
            "git"
        };
        let mut out: Vec<Candidate> = Vec::new();
        let mut push = |path: PathBuf| {
            if !out.iter().any(|c| c.path == path) {
                let requires_xcode_tools =
                    self.platform == Platform::MacOs && path == Path::new(MACOS_SHIM);
                out.push(Candidate {
                    path,
                    requires_xcode_tools,
                });
            }
        };
        if let Some(p) = &self.user_path {
            push(p.clone());
        }
        if let Some(path_var) = &self.path_var {
            for dir in split_path(path_var, self.platform) {
                push(dir.join(exe));
            }
        }
        match self.platform {
            Platform::Windows => {
                for base in [&self.program_files, &self.program_files_x86]
                    .into_iter()
                    .flatten()
                {
                    push(base.join(r"Git\cmd\git.exe"));
                }
                if let Some(local) = &self.local_app_data {
                    push(local.join(r"Programs\Git\cmd\git.exe"));
                }
            }
            Platform::MacOs => {
                push(PathBuf::from("/opt/homebrew/bin/git"));
                push(PathBuf::from("/usr/local/bin/git"));
                push(PathBuf::from(MACOS_SHIM));
            }
            Platform::Other => {}
        }
        out
    }
}

/// Splits a `PATH` value with the separator of `platform` (not of the host,
/// so the tests behave the same everywhere). Empty entries are skipped.
fn split_path(value: &OsString, platform: Platform) -> Vec<PathBuf> {
    let sep = if platform == Platform::Windows {
        ';'
    } else {
        ':'
    };
    value
        .to_string_lossy()
        .split(sep)
        .filter(|s| !s.is_empty())
        .map(|s| PathBuf::from(s.trim_matches('"')))
        .collect()
}
