//! The integrations (PRD 04, ADR 0008): they only build URLs, without any
//! API, token or credential. Issue linking is a regex with
//! groups and a URL with `$1..$n` that turn the issue numbers of a message
//! or of a branch name into links, its proposal from the loaded commits,
//! the remote URL it reads `origin` with, the only door to the browser
//! ([`openable`]), the layers that say which linking applies and the
//! URLs of new pull requests from a template with `$1..$8`.

use std::fmt;
use std::ops::Range;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};

/// Steps of the backtracking engine of `fancy-regex` before a text gives
/// up: the default of the crate, set by hand so that it does not change
/// with it. A text that reaches it gives no link.
pub const STEP_LIMIT: usize = 1_000_000;

/// Issue linking (story 15): a regex with at least one group and an
/// `http(s)` URL whose `$n` take the groups of each match.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueLinking {
    pub regex: String,
    pub url: String,
}

/// Why an issue linking is not valid (story 16). `Display`, in English;
/// the UI says it in its language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IssueError {
    /// The regex does not compile: what the engine says.
    Regex(String),
    /// The regex has no capturing group.
    NoGroups,
    /// The URL does not start with `http://` or `https://`.
    NotHttp,
    /// The URL uses no `$n`.
    NoGroupInUrl,
    /// The URL uses `$n` and the regex has fewer groups.
    MissingGroup(usize),
}

impl IssueError {
    /// Whether it is said under the regex; if not, under the URL.
    pub fn in_regex(&self) -> bool {
        matches!(self, IssueError::Regex(_) | IssueError::NoGroups)
    }
}

impl fmt::Display for IssueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IssueError::Regex(why) => write!(f, "the regex does not compile: {why}"),
            IssueError::NoGroups => f.write_str("the regex has no capturing group"),
            IssueError::NotHttp => f.write_str("the URL must start with http:// or https://"),
            IssueError::NoGroupInUrl => f.write_str("the URL uses no $n"),
            IssueError::MissingGroup(n) => write!(f, "the regex has no group {n} for ${n}"),
        }
    }
}

impl std::error::Error for IssueError {}

/// A piece of the URL template: literal text or the number of a group.
#[derive(Clone, Debug)]
enum Piece {
    Text(String),
    Group(usize),
}

/// `$` and a number from 1 is a group; anything else stays as it is.
fn template(url: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut text = String::new();
    let mut rest = url;
    while let Some(at) = rest.find('$') {
        text.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        match after[..digits].parse::<usize>() {
            Ok(n) if n > 0 && !after.starts_with('0') => {
                pieces.push(Piece::Text(std::mem::take(&mut text)));
                pieces.push(Piece::Group(n));
                rest = &after[digits..];
            }
            _ => {
                text.push('$');
                rest = after;
            }
        }
    }
    text.push_str(rest);
    pieces.push(Piece::Text(text));
    pieces.retain(|p| !matches!(p, Piece::Text(t) if t.is_empty()));
    pieces
}

impl IssueLinking {
    /// The linker, or why it is not valid: the regex first, then the URL.
    pub fn compile(&self) -> Result<IssueLinker, IssueError> {
        let regex = fancy_regex::RegexBuilder::new(&self.regex)
            .backtrack_limit(STEP_LIMIT)
            .build()
            .map_err(|e| IssueError::Regex(e.to_string()))?;
        let groups = regex.captures_len() - 1;
        if groups == 0 {
            return Err(IssueError::NoGroups);
        }
        if openable(&self.url).is_none() {
            return Err(IssueError::NotHttp);
        }
        let pieces = template(&self.url);
        let mut used = false;
        for p in &pieces {
            if let Piece::Group(n) = p {
                if *n > groups {
                    return Err(IssueError::MissingGroup(*n));
                }
                used = true;
            }
        }
        if !used {
            return Err(IssueError::NoGroupInUrl);
        }
        Ok(IssueLinker {
            regex,
            pieces,
            linking: self.clone(),
        })
    }
}

/// A match of the regex in a text, and the URL it opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IssueLink {
    /// UTF-8 offsets in the text.
    pub range: Range<usize>,
    /// What matched: `#12`, `ABC-3`.
    pub text: String,
    pub url: String,
}

/// A valid issue linking, compiled.
#[derive(Clone, Debug)]
pub struct IssueLinker {
    regex: fancy_regex::Regex,
    pieces: Vec<Piece>,
    linking: IssueLinking,
}

impl IssueLinker {
    /// What it was compiled from.
    pub fn linking(&self) -> &IssueLinking {
        &self.linking
    }

    /// Every match of `text`, in order, with its URL (story 19). Empty
    /// matches give no link; a text that reaches [`STEP_LIMIT`] gives none
    /// at all.
    pub fn links(&self, text: &str) -> Vec<IssueLink> {
        let mut links = Vec::new();
        for caps in self.regex.captures_iter(text) {
            let Ok(caps) = caps else {
                return Vec::new();
            };
            let whole = caps.get(0).expect("group 0 is the match");
            if whole.as_str().is_empty() {
                continue;
            }
            let mut url = String::new();
            for p in &self.pieces {
                match p {
                    Piece::Text(t) => url.push_str(t),
                    Piece::Group(n) => {
                        url.push_str(&encode(caps.get(*n).map_or("", |m| m.as_str())));
                    }
                }
            }
            links.push(IssueLink {
                range: whole.range(),
                text: whole.as_str().to_string(),
                url,
            });
        }
        links
    }

    /// The issues a branch name names, for "View Issue" (story 20).
    pub fn matches(&self, branch: &str) -> Vec<IssueLink> {
        self.links(branch)
    }
}

/// What a substituted value keeps as it is: letters, digits and `-._~/:`.
/// The `/` stays because branches (`feat/x`) and subgroups have it.
const KEEP: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~')
    .remove(b'/')
    .remove(b':');

/// A value as it goes into a URL (story 21): the rest becomes `%XX`.
pub fn encode(value: &str) -> String {
    utf8_percent_encode(value, KEEP).to_string()
}

/// The URL, only if it starts with `http://` or `https://` (story 21): the
/// only door of the integrations to the browser, which on Windows would
/// open paths and programs too.
pub fn openable(url: &str) -> Option<&str> {
    let starts = |p: &str| {
        url.get(..p.len())
            .is_some_and(|s| s.eq_ignore_ascii_case(p))
    };
    let rest = ["https://", "http://"].into_iter().find(|p| starts(p))?;
    (url.len() > rest.len()).then_some(url)
}

/// The URL of a remote, as far as the web pages of its host care.
#[derive(Clone, PartialEq, Eq)]
pub struct RemoteUrl {
    pub host: String,
    pub port: Option<u16>,
    /// Everything between the host and the repo: `group/sub`.
    pub owner: String,
    /// Without `.git`.
    pub repo: String,
    /// `http` or `https`, when the remote was a web URL.
    web: Option<&'static str>,
}

/// Without the user and the token, which are never kept.
impl fmt::Debug for RemoteUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RemoteUrl")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("owner", &self.owner)
            .field("repo", &self.repo)
            .finish()
    }
}

impl RemoteUrl {
    /// HTTPS, `ssh://` with a port, the scp form (`git@host:owner/repo`),
    /// `user[:token]@` and subgroups. Local paths and `file://` give
    /// `None`, as does a URL without owner.
    pub fn parse(url: &str) -> Option<RemoteUrl> {
        let url = url.trim();
        let (web, rest) = match url.split_once("://") {
            Some((scheme, rest)) => {
                let scheme = scheme.to_ascii_lowercase();
                let web = match scheme.as_str() {
                    "https" => Some("https"),
                    "http" => Some("http"),
                    "file" => return None,
                    _ => None,
                };
                (web, rest)
            }
            None => {
                // The scp form: `[user@]host:path`, never `C:/…` nor a path.
                let (host, _) = url.split_once(':')?;
                if host.len() <= 1 || host.contains(['/', '\\']) {
                    return None;
                }
                let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
                let path = &url[url.find(':')? + 1..];
                return Self::from_parts(host, None, path, None);
            }
        };
        let (authority, path) = rest.split_once('/')?;
        let host_port = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
        let (host, port) = match host_port.rsplit_once(':') {
            Some((h, p)) => (h, Some(p.parse().ok()?)),
            None => (host_port, None),
        };
        Self::from_parts(host, port, path, web)
    }

    fn from_parts(
        host: &str,
        port: Option<u16>,
        path: &str,
        web: Option<&'static str>,
    ) -> Option<RemoteUrl> {
        let path = path.trim_matches('/');
        let path = path.strip_suffix(".git").unwrap_or(path);
        let (owner, repo) = path.rsplit_once('/')?;
        let owner = owner.trim_start_matches('/');
        if host.is_empty() || owner.is_empty() || repo.is_empty() {
            return None;
        }
        Some(RemoteUrl {
            host: host.to_string(),
            port,
            owner: owner.to_string(),
            repo: repo.to_string(),
            web,
        })
    }

    /// `https://host`; with the scheme and the port of the remote only
    /// when it was a web URL.
    pub fn host_root(&self) -> String {
        match (self.web, self.port) {
            (Some(scheme), Some(port)) => format!("{scheme}://{}:{port}", self.host),
            (Some(scheme), None) => format!("{scheme}://{}", self.host),
            (None, _) => format!("https://{}", self.host),
        }
    }
}

/// What the Issues section proposes without any linking (story 17).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposal {
    pub regex: String,
    /// Only for `#n` and an `origin` on GitHub, GitLab or Bitbucket.
    pub url: Option<String>,
}

/// The patterns tried, in the order that breaks a tie. The last one wants
/// capitals so that `utf-8` is not proposed.
const PATTERNS: [&str; 4] = [
    r"#(\d+)",
    r"^(\d+)\.(?=\s|$)",
    r"^(\d+):(?=\s|$)",
    r"([A-Z][A-Z0-9]+-\d+)",
];

/// The pattern that matches in most of `subjects`, if it matches in more
/// than a tenth of them, and its URL if `origin` says where issues live.
pub fn propose<'a>(
    subjects: impl IntoIterator<Item = &'a str>,
    origin: Option<&str>,
) -> Option<Proposal> {
    let regexes: Vec<_> = PATTERNS
        .iter()
        .map(|p| fancy_regex::Regex::new(p).expect("the patterns compile"))
        .collect();
    let mut counts = [0usize; PATTERNS.len()];
    let mut total = 0usize;
    for s in subjects {
        total += 1;
        for (count, r) in counts.iter_mut().zip(&regexes) {
            if r.is_match(s).unwrap_or(false) {
                *count += 1;
            }
        }
    }
    let (best, count) = counts
        .iter()
        .enumerate()
        .rev()
        .max_by_key(|(_, c)| **c)
        .map(|(i, c)| (i, *c))?;
    if count == 0 || count * 10 <= total {
        return None;
    }
    let url = (best == 0)
        .then(|| origin.and_then(RemoteUrl::parse))
        .flatten()
        .and_then(|r| {
            let host = r.host.to_ascii_lowercase();
            let issues = if host.contains("github") || host.contains("bitbucket") {
                "issues"
            } else if host.contains("gitlab") {
                "-/issues"
            } else {
                return None;
            };
            Some(format!(
                "{}/{}/{}/{issues}/$1",
                r.host_root(),
                r.owner,
                r.repo
            ))
        });
    Some(Proposal {
        regex: PATTERNS[best].to_string(),
        url,
    })
}

/// The shared file a layer comes from (story 27).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedFile {
    RamalToml,
    GitGraphJson,
}

/// Where what applies comes from (story 15).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// This repo, in `state.json`.
    Local,
    RamalToml,
    GitGraphJson,
    /// Preferences › Integrations.
    Global,
    None,
}

/// The layers of an integration (ADR 0008): this repo over the shared
/// file, and the shared file over the global one. A layer is taken whole.
/// The pull requests have no global layer.
#[derive(Clone, Copy, Debug)]
pub struct Layers<'a, T = IssueLinking> {
    pub local: Option<&'a T>,
    pub shared: Option<(SharedFile, &'a T)>,
    pub global: Option<&'a T>,
}

impl<T> Default for Layers<'_, T> {
    fn default() -> Self {
        Self {
            local: None,
            shared: None,
            global: None,
        }
    }
}

impl<'a, T> Layers<'a, T> {
    /// What applies, and where it comes from.
    pub fn resolve(&self) -> (Option<&'a T>, Source) {
        if let Some(l) = self.local {
            return (Some(l), Source::Local);
        }
        if let Some((file, l)) = self.shared {
            let source = match file {
                SharedFile::RamalToml => Source::RamalToml,
                SharedFile::GitGraphJson => Source::GitGraphJson,
            };
            return (Some(l), source);
        }
        match self.global {
            Some(l) => (Some(l), Source::Global),
            None => (None, Source::None),
        }
    }

    /// What "Export Repository Configuration" writes (story 31): what
    /// applies when it comes from this repo or from the shared file, never
    /// the global one.
    pub fn exportable(&self) -> Option<&'a T> {
        self.local.or(self.shared.map(|(_, v)| v))
    }
}

impl<'a> Layers<'a, IssueLinking> {
    /// The issue linking that applies, and where it comes from.
    pub fn issue_linking(&self) -> (Option<&'a IssueLinking>, Source) {
        self.resolve()
    }
}

/// Where a pull request is created (story 23): the three of the original
/// Git Graph, or one of the user's own with its template.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "kind")]
pub enum Provider {
    GitHub,
    GitLab,
    Bitbucket,
    Custom { name: String, template: String },
}

impl Provider {
    /// The provider whose name the host has, if any: never one blindly.
    pub fn guess(host: &str) -> Option<Provider> {
        let host = host.to_ascii_lowercase();
        if host.contains("github") {
            Some(Provider::GitHub)
        } else if host.contains("gitlab") {
            Some(Provider::GitLab)
        } else if host.contains("bitbucket") {
            Some(Provider::Bitbucket)
        } else {
            None
        }
    }

    /// What the user sees: `GitHub`, or the name of a custom one.
    pub fn name(&self) -> &str {
        match self {
            Provider::GitHub => "GitHub",
            Provider::GitLab => "GitLab",
            Provider::Bitbucket => "Bitbucket",
            Provider::Custom { name, .. } => name,
        }
    }

    /// Its template, as in the original Git Graph: `$1` the host, `$2` and
    /// `$3` the source owner and repo, `$4` the source branch, `$5` and
    /// `$6` the destination owner and repo, `$7` its project id and `$8`
    /// the destination branch. GitLab names the target project only when
    /// it has an id.
    pub fn template(&self, project_id: bool) -> String {
        match self {
            Provider::GitHub => "$1/$5/$6/compare/$8...$2:$4".to_string(),
            Provider::GitLab => {
                let mut t = "$1/$2/$3/-/merge_requests/new?merge_request[source_branch]=$4\
                             &merge_request[target_branch]=$8"
                    .to_string();
                if project_id {
                    t.push_str("&merge_request[target_project_id]=$7");
                }
                t
            }
            Provider::Bitbucket => {
                "$1/$2/$3/pull-requests/new?source=$2/$3::$4&dest=$5/$6::$8".to_string()
            }
            Provider::Custom { template, .. } => template.clone(),
        }
    }
}

/// A provider of the user's own, in Preferences › Integrations (story 24).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomProvider {
    pub name: String,
    pub template: String,
}

impl CustomProvider {
    pub fn provider(&self) -> Provider {
        Provider::Custom {
            name: self.name.clone(),
            template: self.template.clone(),
        }
    }
}

/// The creation of pull requests of a repo (story 23).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullRequestConfig {
    pub provider: Provider,
    pub source_remote: String,
    /// `None`: the destination is not a remote.
    pub dest_remote: Option<String>,
    /// `https://host`, as `$1`.
    pub host: String,
    pub source_owner: String,
    pub source_repo: String,
    pub dest_owner: String,
    pub dest_repo: String,
    /// Only for GitLab, only digits; empty without one.
    #[serde(default)]
    pub dest_project_id: String,
    pub dest_branch: String,
}

impl PullRequestConfig {
    /// Whether it names `remote` as its source or its destination.
    pub fn uses_remote(&self, remote: &str) -> bool {
        self.source_remote == remote || self.dest_remote.as_deref() == Some(remote)
    }

    /// The remote `from` is now `to` (story 11). Whether anything changed.
    pub fn rename_remote(&mut self, from: &str, to: &str) -> bool {
        let mut changed = false;
        if self.source_remote == from {
            self.source_remote = to.to_string();
            changed = true;
        }
        if let Some(d) = self.dest_remote.as_mut().filter(|d| *d == from) {
            *d = to.to_string();
            changed = true;
        }
        changed
    }
}

/// Why a pull request URL is not opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UrlError {
    /// What the template gives does not start with `http://` or
    /// `https://`.
    NotHttp,
}

impl fmt::Display for UrlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UrlError::NotHttp => f.write_str("the URL does not start with http:// or https://"),
        }
    }
}

impl std::error::Error for UrlError {}

/// The page of a new pull request of `source_branch` (story 25), with
/// every value but the host encoded. `source_is_dest`: the branch is of
/// the destination remote, so the request stays within that repo. `$9`
/// and above stay as they are.
pub fn pull_request_url(
    config: &PullRequestConfig,
    source_branch: &str,
    source_is_dest: bool,
) -> Result<String, UrlError> {
    let (owner, repo) = if source_is_dest {
        (&config.dest_owner, &config.dest_repo)
    } else {
        (&config.source_owner, &config.source_repo)
    };
    let host = config.host.trim().trim_end_matches('/');
    let values = [
        owner.as_str(),
        repo.as_str(),
        source_branch,
        config.dest_owner.as_str(),
        config.dest_repo.as_str(),
        config.dest_project_id.as_str(),
        config.dest_branch.as_str(),
    ];
    let pattern = config.provider.template(!config.dest_project_id.is_empty());
    let mut url = String::new();
    for p in template(&pattern) {
        match p {
            Piece::Text(t) => url.push_str(&t),
            Piece::Group(1) => url.push_str(host),
            Piece::Group(n) if n <= 8 => url.push_str(&encode(values[n - 2])),
            Piece::Group(n) => url.push_str(&format!("${n}")),
        }
    }
    match openable(&url) {
        Some(_) => Ok(url),
        None => Err(UrlError::NotHttp),
    }
}

/// The destination branch a remote suggests: `main`, then `master`, then
/// the first one; empty without branches.
pub fn default_branch(branches: &[String]) -> String {
    ["main", "master"]
        .iter()
        .find(|b| branches.iter().any(|x| x == *b))
        .map(|b| b.to_string())
        .or_else(|| branches.first().cloned())
        .unwrap_or_default()
}
