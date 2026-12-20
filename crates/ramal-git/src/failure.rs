//! Why a network action failed (PRD 01, "Errores de red"): git exits with
//! 128 in every case, so the cause is read from its output, which is in
//! English (`LC_ALL=C`). The first specific line decides; never `Could not
//! read from remote repository.`, which every ssh failure prints.

/// A failure that Ramal explains with its own message. The others are
/// shown as git says them, as in the MVP.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NetworkFailure {
    /// HTTPS credentials missing or refused, or a repository that does not
    /// exist (GitHub answers both the same).
    Auth { host: Option<String> },
    /// The server refused the ssh key.
    SshKey { host: Option<String> },
    /// The ssh host key is not the one in `known_hosts`. Never offered to
    /// accept.
    HostChanged { host: Option<String> },
    /// No DNS or no connection.
    Offline { host: Option<String> },
    /// The TLS certificate is not valid.
    Tls { host: Option<String> },
    /// The remote has commits the push would lose.
    NonFastForward,
    /// Force With Lease found the remote elsewhere than expected.
    StaleLease,
    /// A hook or a protected branch refused the push: what the remote
    /// said, as is.
    RemoteRejected { lines: Vec<String> },
    /// The branch the pull fetches is gone from the remote.
    UpstreamGone,
    /// The merge of a pull would overwrite local changes.
    LocalChanges,
}

impl NetworkFailure {
    /// Reads git's output; `None` when nothing specific is there.
    pub fn classify(output: &str) -> Option<Self> {
        output.lines().find_map(|line| line_failure(line, output))
    }

    /// The host the failure names, if it is about one.
    pub fn host(&self) -> Option<&str> {
        match self {
            Self::Auth { host }
            | Self::SshKey { host }
            | Self::HostChanged { host }
            | Self::Offline { host }
            | Self::Tls { host } => host.as_deref(),
            _ => None,
        }
    }

    /// Whether git asked for credentials, or would have, and got none: the
    /// periodic fetch, which may not ask, then waits for a manual fetch
    /// (story 14). An unknown ssh host that was not accepted counts too.
    pub fn needs_credentials(output: &str) -> bool {
        match Self::classify(output) {
            Some(Self::Auth { .. } | Self::SshKey { .. }) => true,
            Some(_) => false,
            None => output.contains("Host key verification failed."),
        }
    }
}

const TLS: &[&str] = &[
    "SSL certificate problem",
    "SSL: no alternative certificate subject name",
    "SSL: certificate subject name",
    "server certificate verification failed",
    "SEC_E_UNTRUSTED_ROOT",
    "SEC_E_CERT_EXPIRED",
    "SEC_E_WRONG_PRINCIPAL",
    "CERT_E_CN_NO_MATCH",
    "CRYPT_E_REVOCATION_OFFLINE",
];

const OFFLINE: &[&str] = &[
    "Could not resolve host",
    "Could not resolve hostname",
    "Could not resolve proxy",
    "Failed to connect to",
    "Couldn't connect to server",
    "Connection refused",
    "Connection timed out",
    "Network is unreachable",
    "No route to host",
];

const AUTH: &[&str] = &[
    "could not read Username for",
    "could not read Password for",
    "Authentication failed for",
    "Cannot prompt because",
    "Repository not found",
    "The requested URL returned error: 401",
    "The requested URL returned error: 403",
];

fn line_failure(line: &str, all: &str) -> Option<NetworkFailure> {
    use NetworkFailure::*;
    let l = line.trim();
    if l.contains("REMOTE HOST IDENTIFICATION HAS CHANGED") || changed_host(l).is_some() {
        let host = all.lines().find_map(changed_host);
        return Some(HostChanged { host });
    }
    if TLS.iter().any(|p| l.contains(p)) {
        return Some(Tls { host: url_host(l) });
    }
    if OFFLINE.iter().any(|p| l.contains(p)) {
        return Some(Offline {
            host: offline_host(l).or_else(|| url_host(l)),
        });
    }
    if AUTH.iter().any(|p| l.contains(p)) || not_found(l) {
        let host = url_host(l).or_else(|| all.lines().find_map(url_host));
        return Some(Auth { host });
    }
    if let Some(at) = l.find("Permission denied (") {
        let host = l[..at]
            .trim_end()
            .trim_end_matches(':')
            .rsplit('@')
            .next()
            .filter(|h| !h.is_empty())
            .map(str::to_string);
        return Some(SshKey { host });
    }
    if l.starts_with("! [rejected]") {
        if l.ends_with("(stale info)") {
            return Some(StaleLease);
        }
        if l.ends_with("(fetch first)") || l.ends_with("(non-fast-forward)") {
            return Some(NonFastForward);
        }
    }
    if l.starts_with("! [remote rejected]") {
        let mut lines: Vec<String> = all
            .lines()
            .filter_map(|l| l.trim_start().strip_prefix("remote:"))
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect();
        if lines.is_empty() {
            lines.push(l.to_string());
        }
        return Some(RemoteRejected { lines });
    }
    if l.contains("couldn't find remote ref") {
        return Some(UpstreamGone);
    }
    if l.contains("would be overwritten by merge") {
        return Some(LocalChanges);
    }
    None
}

/// `Host key for <host> has changed and you have requested strict checking.`
fn changed_host(l: &str) -> Option<String> {
    let rest = l.trim().strip_prefix("Host key for ")?;
    let (host, _) = rest.split_once(" has changed")?;
    Some(host.to_string())
}

/// `fatal: repository 'https://host/x.git/' not found`.
fn not_found(l: &str) -> bool {
    l.contains("fatal: repository '") && l.ends_with("' not found")
}

/// The host of the first URL quoted in the line (`'https://u@h:1/x'`).
fn url_host(l: &str) -> Option<String> {
    let start = l.find('\'')? + 1;
    let end = start + l[start..].find('\'')?;
    host_of(&l[start..end])
}

/// The host of a remote URL, `https://…` or `user@host:path`.
pub(crate) fn host_of(url: &str) -> Option<String> {
    let rest = match url.split_once("://") {
        Some((_, rest)) => rest.split('/').next()?,
        None => url.split(':').next()?,
    };
    let host = rest.rsplit('@').next()?;
    let host = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next()?,
        None => host.split(':').next()?,
    };
    (!host.is_empty()).then(|| host.to_string())
}

/// `Could not resolve host: h`, `ssh: Could not resolve hostname h: …`,
/// `Failed to connect to h port 443…`, `ssh: connect to host h port 22: …`.
fn offline_host(l: &str) -> Option<String> {
    let word = |rest: &str| {
        rest.split([' ', ':', '\''])
            .find(|w| !w.is_empty())
            .map(str::to_string)
    };
    for marker in [
        "Could not resolve hostname ",
        "Could not resolve host: ",
        "Failed to connect to ",
        "connect to host ",
    ] {
        if let Some(at) = l.find(marker) {
            return word(&l[at + marker.len()..]);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::host_of;

    #[test]
    fn hosts_of_urls() {
        assert_eq!(
            host_of("https://github.com/a/b.git").as_deref(),
            Some("github.com")
        );
        assert_eq!(
            host_of("http://u@127.0.0.1:8765").as_deref(),
            Some("127.0.0.1")
        );
        assert_eq!(
            host_of("git@github.com:a/b.git").as_deref(),
            Some("github.com")
        );
        assert_eq!(host_of("ssh://git@[::1]:22/x").as_deref(), Some("::1"));
        assert_eq!(host_of("").as_deref(), None);
    }
}
