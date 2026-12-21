//! The remotes of a repo as the repository settings list them (PRD 04,
//! stories 7-14): their URLs as written, which local branches follow each
//! one, and the names Ramal keeps of them (the eye of story 14).

use std::collections::BTreeSet;

use ramal_git::{GitError, Repo, RepoConfig};

/// A remote, from the configuration git applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remote {
    pub name: String,
    /// `remote.<name>.url` as written (before `insteadOf`): the first one.
    pub fetch: String,
    /// `remote.<name>.pushurl`, the first one; `None` pushes to `fetch`.
    pub push: Option<String>,
    /// The local branches whose `branch.<b>.remote` is this one, in the
    /// order git lists them (story 10).
    pub followers: Vec<String>,
}

impl Remote {
    /// The remotes of `repo`, in the order of their configuration. Blocks
    /// on git (two processes).
    pub fn read(repo: &Repo) -> Result<Vec<Self>, GitError> {
        Ok(Self::from_config(&repo.read_config()?))
    }

    /// From what [`Repo::read_config`] gave. A remote is a name with a
    /// `url`; a name may have dots (`remote.my.fork.url`).
    pub fn from_config(config: &RepoConfig) -> Vec<Self> {
        let mut remotes: Vec<Self> = Vec::new();
        for e in &config.effective {
            let Some(rest) = e.key.strip_prefix("remote.") else {
                continue;
            };
            let value = e.value.clone().unwrap_or_default();
            if let Some(name) = rest.strip_suffix(".url") {
                match remotes.iter_mut().find(|r| r.name == name) {
                    // A later `url` of the same remote: git fetches from the
                    // first one.
                    Some(_) => {}
                    None => remotes.push(Self {
                        name: name.to_string(),
                        fetch: value,
                        push: None,
                        followers: Vec::new(),
                    }),
                }
            }
        }
        for e in &config.effective {
            let Some(name) = e
                .key
                .strip_prefix("remote.")
                .and_then(|r| r.strip_suffix(".pushurl"))
            else {
                continue;
            };
            if let Some(r) = remotes.iter_mut().find(|r| r.name == name)
                && r.push.is_none()
            {
                r.push = Some(e.value.clone().unwrap_or_default());
            }
        }
        // The remote that applies to each branch is its last value.
        let mut follows: Vec<(String, String)> = Vec::new();
        for e in &config.effective {
            let Some(branch) = e
                .key
                .strip_prefix("branch.")
                .and_then(|r| r.strip_suffix(".remote"))
            else {
                continue;
            };
            let remote = e.value.clone().unwrap_or_default();
            match follows.iter_mut().find(|(b, _)| b == branch) {
                Some(f) => f.1 = remote,
                None => follows.push((branch.to_string(), remote)),
            }
        }
        for (branch, remote) in follows {
            if let Some(r) = remotes.iter_mut().find(|r| r.name == remote) {
                r.followers.push(branch);
            }
        }
        remotes
    }
}

/// Removes from `hidden` the names that are no longer remotes of the repo
/// (PRD 04, "Ocultar remotos"). Whether anything went.
pub fn forget_gone(hidden: &mut BTreeSet<String>, remotes: &[String]) -> bool {
    let before = hidden.len();
    hidden.retain(|h| remotes.contains(h));
    hidden.len() != before
}

/// A remote renamed from `from` to `to` keeps its eye (story 11).
pub fn rename_hidden(hidden: &mut BTreeSet<String>, from: &str, to: &str) {
    if hidden.remove(from) {
        hidden.insert(to.to_string());
    }
}
