//! The shared configuration (PRD 04, stories 27-32, ADR 0008): the
//! integrations a repo carries with it, as a layer between this repo's
//! own and the global one.
//!
//! - `.ramal.toml`, at the root of the repo, read and written with
//!   `toml_edit` like `settings.toml`: a warning per key, only what
//!   changes is written, its comments stay.
//! - Without it, the `.vscode/vscode-git-graph.json` of the original Git
//!   Graph, read only: Ramal never writes it.
//!
//! Each holds the issue linking and the pull requests. The file comes
//! with the repo and nobody on this machine wrote it, so an integration
//! that does not hold (a regex that does not compile, a URL or a host that
//! is not `http(s)`) is left out alone, with a warning; the rest applies.

use std::fmt;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use serde_json::Value as Json;
use toml_edit::{DocumentMut, Item, Table, TableLike, Value};

use crate::integrations::{IssueLinking, Provider, PullRequestConfig, SharedFile, openable};

/// The file of Ramal, relative to the root of the repo.
pub const RAMAL_TOML: &str = ".ramal.toml";
/// The file of the original Git Graph, relative to the root of the repo.
pub const GIT_GRAPH_JSON: &str = ".vscode/vscode-git-graph.json";
/// A shared file larger than this is not read: it is not a configuration.
pub const MAX_SIZE: u64 = 1 << 20;

impl SharedFile {
    /// Where it lives, relative to the root of the repo.
    pub fn rel_path(self) -> &'static str {
        match self {
            SharedFile::RamalToml => RAMAL_TOML,
            SharedFile::GitGraphJson => GIT_GRAPH_JSON,
        }
    }
}

/// Whether `rel`, relative to the root of the repo, is one of the shared
/// files (story 28).
pub fn is_shared_file(rel: &Path) -> bool {
    [RAMAL_TOML, GIT_GRAPH_JSON]
        .iter()
        .any(|f| rel == Path::new(f))
}

/// An integration of the shared file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    IssueLinking,
    PullRequests,
}

/// Something of the shared file that was not used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    /// `issues`, `pull_requests.colour`, `issueLinkingConfig`; empty when
    /// the whole file is wrong.
    pub key: String,
    /// The integration it belongs to, if any.
    pub field: Option<Field>,
    pub problem: Problem,
}

/// Why. The UI says it in its language; `Display`, in English.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The integration does not hold: it is left out.
    NotValid,
    /// Ramal has no such key: it is ignored.
    Unknown,
    /// The whole file cannot be read: nothing of it applies.
    Unreadable(String),
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.problem {
            Problem::NotValid => write!(f, "{}: not valid; left out", self.key),
            Problem::Unknown => write!(f, "{}: unknown key; ignored", self.key),
            Problem::Unreadable(why) => write!(f, "the file cannot be read: {why}"),
        }
    }
}

/// The shared layer of a repo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedConfig {
    /// The file it comes from.
    pub file: SharedFile,
    pub issue_linking: Option<IssueLinking>,
    pub pull_requests: Option<PullRequestConfig>,
    pub warnings: Vec<Warning>,
}

impl SharedConfig {
    fn empty(file: SharedFile) -> Self {
        Self {
            file,
            issue_linking: None,
            pull_requests: None,
            warnings: Vec::new(),
        }
    }

    /// The shared layer of the repo at `root`: `.ramal.toml` if it exists,
    /// even without either integration, or else `vscode-git-graph.json`;
    /// `None` without either. Writes nothing.
    pub fn read(root: &Path) -> Option<SharedConfig> {
        for file in [SharedFile::RamalToml, SharedFile::GitGraphJson] {
            let text = match read_limited(&root.join(file.rel_path())) {
                Ok(Some(text)) => text,
                Ok(None) => continue,
                Err(why) => {
                    let mut config = Self::empty(file);
                    config.warnings.push(unreadable(why));
                    return Some(config);
                }
            };
            return Some(match file {
                SharedFile::RamalToml => from_toml(&text),
                SharedFile::GitGraphJson => from_json(&text),
            });
        }
        None
    }

    /// The issue linking of the layer, for [`crate::integrations::Layers`].
    pub fn issue_linking(&self) -> Option<(SharedFile, &IssueLinking)> {
        self.issue_linking.as_ref().map(|l| (self.file, l))
    }

    /// The pull requests of the layer, for [`crate::integrations::Layers`].
    pub fn pull_requests(&self) -> Option<(SharedFile, &PullRequestConfig)> {
        self.pull_requests.as_ref().map(|p| (self.file, p))
    }

    /// The warnings of one integration (story 30).
    pub fn warnings_of(&self, field: Field) -> impl Iterator<Item = &Warning> {
        self.warnings.iter().filter(move |w| w.field == Some(field))
    }
}

/// The text of a file, `None` if it does not exist; an error with why it
/// cannot be read, or if it is larger than [`MAX_SIZE`].
fn read_limited(path: &Path) -> Result<Option<String>, String> {
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_SIZE + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_SIZE {
        return Err(format!("larger than {} KiB", MAX_SIZE / 1024));
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| "not UTF-8".to_string())
}

fn unreadable(why: impl Into<String>) -> Warning {
    Warning {
        key: String::new(),
        field: None,
        problem: Problem::Unreadable(why.into().trim().to_string()),
    }
}

fn not_valid(key: &str, field: Field) -> Warning {
    Warning {
        key: key.to_string(),
        field: Some(field),
        problem: Problem::NotValid,
    }
}

// `.ramal.toml`.

const ISSUES: &str = "issues";
const PULL_REQUESTS: &str = "pull_requests";

/// The keys of `[issues]`.
const ISSUE_KEYS: [&str; 2] = ["regex", "url"];
/// The keys of `[pull_requests]`, in the order they are written.
const PULL_REQUEST_KEYS: [&str; 12] = [
    "provider",
    "custom_name",
    "template",
    "host",
    "source_remote",
    "source_owner",
    "source_repo",
    "dest_remote",
    "dest_owner",
    "dest_repo",
    "dest_project_id",
    "dest_branch",
];

fn from_toml(text: &str) -> SharedConfig {
    let mut config = SharedConfig::empty(SharedFile::RamalToml);
    let doc = match text.parse::<DocumentMut>() {
        Ok(doc) => doc,
        Err(e) => {
            config.warnings.push(unreadable(e.to_string()));
            return config;
        }
    };
    for (name, item) in doc.iter() {
        let (field, keys): (Field, &[&str]) = match name {
            ISSUES => (Field::IssueLinking, &ISSUE_KEYS),
            PULL_REQUESTS => (Field::PullRequests, &PULL_REQUEST_KEYS),
            _ => {
                config.warnings.push(Warning {
                    key: name.to_string(),
                    field: None,
                    problem: Problem::Unknown,
                });
                continue;
            }
        };
        let Some(table) = item.as_table_like() else {
            config.warnings.push(not_valid(name, field));
            continue;
        };
        match field {
            Field::IssueLinking => match toml_issue_linking(table) {
                Some(l) => config.issue_linking = Some(l),
                None => config.warnings.push(not_valid(name, field)),
            },
            Field::PullRequests => match toml_pull_requests(table) {
                Some(p) => config.pull_requests = Some(p),
                None => config.warnings.push(not_valid(name, field)),
            },
        }
        config.warnings.extend(
            table
                .iter()
                .filter(|(k, _)| !keys.contains(k))
                .map(|(k, _)| Warning {
                    key: format!("{name}.{k}"),
                    field: Some(field),
                    problem: Problem::Unknown,
                }),
        );
    }
    config
}

/// A valid issue linking: a table with `regex` and `url` that compile.
fn toml_issue_linking(t: &dyn TableLike) -> Option<IssueLinking> {
    let text = |k: &str| t.get(k)?.as_str().map(str::to_string);
    checked_linking(IssueLinking {
        regex: text("regex")?,
        url: text("url")?,
    })
}

/// An issue linking that compiles, with the step limit and an `http(s)`
/// URL: the only kind a shared file can bring.
fn checked_linking(linking: IssueLinking) -> Option<IssueLinking> {
    linking.compile().ok()?;
    Some(linking)
}

fn toml_pull_requests(t: &dyn TableLike) -> Option<PullRequestConfig> {
    // A key that is there must be a string; one that is not is "".
    let text = |k: &str| -> Option<String> {
        match t.get(k) {
            None => Some(String::new()),
            Some(item) => item.as_str().map(|s| s.trim().to_string()),
        }
    };
    let dest_remote = match t.get("dest_remote") {
        None => None,
        Some(_) => Some(text("dest_remote")?),
    };
    checked_pull_requests(Fields {
        provider: text("provider")?,
        custom_name: text("custom_name")?,
        template: text("template")?,
        host: text("host")?,
        source_remote: text("source_remote")?,
        source_owner: text("source_owner")?,
        source_repo: text("source_repo")?,
        dest_remote,
        dest_owner: text("dest_owner")?,
        dest_repo: text("dest_repo")?,
        dest_project_id: text("dest_project_id")?,
        dest_branch: text("dest_branch")?,
    })
}

/// What a shared file says of the pull requests, before it is checked.
struct Fields {
    provider: String,
    custom_name: String,
    template: String,
    host: String,
    source_remote: String,
    source_owner: String,
    source_repo: String,
    dest_remote: Option<String>,
    dest_owner: String,
    dest_repo: String,
    dest_project_id: String,
    dest_branch: String,
}

/// The pull requests, if they hold: a known provider, or a custom one
/// with its name and template; an `http(s)` host; every remote, owner,
/// repo and branch; a project id of digits, if any.
fn checked_pull_requests(f: Fields) -> Option<PullRequestConfig> {
    let provider = match f.provider.as_str() {
        "github" => Provider::GitHub,
        "gitlab" => Provider::GitLab,
        "bitbucket" => Provider::Bitbucket,
        "custom" if !f.custom_name.is_empty() && !f.template.is_empty() => Provider::Custom {
            name: f.custom_name,
            template: f.template,
        },
        _ => return None,
    };
    openable(&f.host)?;
    let filled = [
        &f.source_remote,
        &f.source_owner,
        &f.source_repo,
        &f.dest_owner,
        &f.dest_repo,
        &f.dest_branch,
    ]
    .iter()
    .all(|v| !v.is_empty());
    let id = f.dest_project_id.bytes().all(|b| b.is_ascii_digit());
    let remote = f.dest_remote.as_ref().is_none_or(|r| !r.is_empty());
    (filled && id && remote).then_some(PullRequestConfig {
        provider,
        source_remote: f.source_remote,
        dest_remote: f.dest_remote,
        host: f.host,
        source_owner: f.source_owner,
        source_repo: f.source_repo,
        dest_owner: f.dest_owner,
        dest_repo: f.dest_repo,
        dest_project_id: f.dest_project_id,
        dest_branch: f.dest_branch,
    })
}

// `.vscode/vscode-git-graph.json`.

const JSON_ISSUES: &str = "issueLinkingConfig";
const JSON_PULL_REQUESTS: &str = "pullRequestConfig";

/// Only its two integrations are read; `exportedAt` and the rest of the
/// keys of the original are ignored without a warning.
fn from_json(text: &str) -> SharedConfig {
    let mut config = SharedConfig::empty(SharedFile::GitGraphJson);
    let doc = match serde_json::from_str::<Json>(text) {
        Ok(Json::Object(doc)) => doc,
        Ok(_) => {
            config
                .warnings
                .push(unreadable("it is not a JSON object".to_string()));
            return config;
        }
        Err(e) => {
            config.warnings.push(unreadable(e.to_string()));
            return config;
        }
    };
    match doc.get(JSON_ISSUES) {
        None | Some(Json::Null) => {}
        Some(v) => match json_issue_linking(v) {
            Some(l) => config.issue_linking = Some(l),
            None => config
                .warnings
                .push(not_valid(JSON_ISSUES, Field::IssueLinking)),
        },
    }
    match doc.get(JSON_PULL_REQUESTS) {
        None | Some(Json::Null) => {}
        Some(v) => match json_pull_requests(v) {
            Some(p) => config.pull_requests = Some(p),
            None => config
                .warnings
                .push(not_valid(JSON_PULL_REQUESTS, Field::PullRequests)),
        },
    }
    config
}

/// `{ "issue": regex, "url": url }`.
fn json_issue_linking(v: &Json) -> Option<IssueLinking> {
    checked_linking(IssueLinking {
        regex: v.get("issue")?.as_str()?.to_string(),
        url: v.get("url")?.as_str()?.to_string(),
    })
}

/// The `pullRequestConfig` of the original: the provider in lower case, a
/// custom one in `custom: { name, templateUrl }`, `destRemote: null` when
/// the destination is not a remote.
fn json_pull_requests(v: &Json) -> Option<PullRequestConfig> {
    let v = v.as_object()?;
    // A key that is there must be a string; one that is not is "".
    let text = |o: &serde_json::Map<String, Json>, k: &str| -> Option<String> {
        match o.get(k) {
            None | Some(Json::Null) => Some(String::new()),
            Some(Json::String(s)) => Some(s.trim().to_string()),
            Some(_) => None,
        }
    };
    let (custom_name, template) = match v.get("custom") {
        None | Some(Json::Null) => (String::new(), String::new()),
        Some(Json::Object(c)) => (text(c, "name")?, text(c, "templateUrl")?),
        Some(_) => return None,
    };
    let dest_remote = match v.get("destRemote") {
        None | Some(Json::Null) => None,
        Some(_) => Some(text(v, "destRemote")?),
    };
    checked_pull_requests(Fields {
        provider: text(v, "provider")?,
        custom_name,
        template,
        host: text(v, "hostRootUrl")?,
        source_remote: text(v, "sourceRemote")?,
        source_owner: text(v, "sourceOwner")?,
        source_repo: text(v, "sourceRepo")?,
        dest_remote,
        dest_owner: text(v, "destOwner")?,
        dest_repo: text(v, "destRepo")?,
        dest_project_id: text(v, "destProjectId")?,
        dest_branch: text(v, "destBranch")?,
    })
}

// Exporting (story 31).

/// `.ramal.toml` of the repo at `root`.
pub fn ramal_toml(root: &Path) -> PathBuf {
    root.join(RAMAL_TOML)
}

/// Writes in `.ramal.toml` the integrations given; `None` leaves its
/// section as it is. A section that already says the same is not
/// touched, and the comments and the keys Ramal does not know stay.
/// Whether the file changed. A `.ramal.toml` that is not TOML is not
/// overwritten: that is an error.
pub fn export(
    root: &Path,
    issue_linking: Option<&IssueLinking>,
    pull_requests: Option<&PullRequestConfig>,
) -> io::Result<bool> {
    let path = ramal_toml(root);
    let mut doc = match std::fs::read_to_string(&path) {
        Ok(text) => text.parse::<DocumentMut>().map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{RAMAL_TOML}: {}", e.to_string().trim()),
            )
        })?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => DocumentMut::new(),
        Err(e) => return Err(e),
    };
    let now = from_toml(&doc.to_string());
    let mut changed = false;
    if let Some(l) = issue_linking
        && now.issue_linking.as_ref() != Some(l)
    {
        let values = [
            ("regex", Some(l.regex.as_str())),
            ("url", Some(l.url.as_str())),
        ];
        write_section(&mut doc, ISSUES, &values);
        changed = true;
    }
    if let Some(p) = pull_requests
        && now.pull_requests.as_ref() != Some(p)
    {
        write_section(&mut doc, PULL_REQUESTS, &pull_request_values(p));
        changed = true;
    }
    if !changed {
        return Ok(false);
    }
    let tmp = root.join(format!("{RAMAL_TOML}.tmp"));
    std::fs::write(&tmp, doc.to_string())?;
    std::fs::rename(&tmp, &path)?;
    Ok(true)
}

/// The keys of `[pull_requests]` and their values; `None` takes the key
/// away.
fn pull_request_values(p: &PullRequestConfig) -> Vec<(&'static str, Option<&str>)> {
    let (provider, custom_name, template) = match &p.provider {
        Provider::GitHub => ("github", None, None),
        Provider::GitLab => ("gitlab", None, None),
        Provider::Bitbucket => ("bitbucket", None, None),
        Provider::Custom { name, template } => {
            ("custom", Some(name.as_str()), Some(template.as_str()))
        }
    };
    let project_id = (!p.dest_project_id.is_empty()).then_some(p.dest_project_id.as_str());
    let values = [
        Some(provider),
        custom_name,
        template,
        Some(p.host.as_str()),
        Some(p.source_remote.as_str()),
        Some(p.source_owner.as_str()),
        Some(p.source_repo.as_str()),
        p.dest_remote.as_deref(),
        Some(p.dest_owner.as_str()),
        Some(p.dest_repo.as_str()),
        project_id,
        Some(p.dest_branch.as_str()),
    ];
    PULL_REQUEST_KEYS.into_iter().zip(values).collect()
}

/// Sets each key of the table `name`, keeping the comment at the end of
/// its line, and takes away those with `None`. The other keys stay.
fn write_section(doc: &mut DocumentMut, name: &str, values: &[(&str, Option<&str>)]) {
    let item = doc.entry(name).or_insert_with(|| Item::Table(Table::new()));
    if item.as_table_like().is_none() {
        *item = Item::Table(Table::new());
    }
    let table = item.as_table_like_mut().expect("just made a table");
    for (key, value) in values {
        let Some(v) = value else {
            table.remove(key);
            continue;
        };
        match table.get_mut(key).and_then(Item::as_value_mut) {
            Some(old) if old.as_str() == Some(v) => {}
            Some(old) => {
                let decor = old.decor().clone();
                *old = Value::from(*v);
                *old.decor_mut() = decor;
            }
            None => {
                table.insert(key, Item::Value(Value::from(*v)));
            }
        }
    }
}
