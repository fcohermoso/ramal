use std::fmt;

/// Version of the git executable, as reported by `git --version`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GitVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

/// Oldest git Ramal accepts: the first one whose commit-graph uses corrected
/// commit dates for topological walks (docs/research/backend-git.md).
pub const MIN_GIT_VERSION: GitVersion = GitVersion::new(2, 31, 0);

impl GitVersion {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Parses `git version X.Y[.Z][suffix]`, e.g. `2.39.1.windows.1` or
    /// `2.39.5 (Apple Git-154)`. Only the first three numbers count.
    pub fn parse(output: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(output).ok()?;
        let rest = text.trim().strip_prefix("git version ")?;
        let numbers = rest.split_whitespace().next()?;
        let mut parts = numbers.split('.').map(|p| p.parse::<u32>());
        let major = parts.next()?.ok()?;
        let minor = parts.next()?.ok()?;
        let patch = parts.next().and_then(Result::ok).unwrap_or(0);
        Some(Self::new(major, minor, patch))
    }
}

impl fmt::Display for GitVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}
