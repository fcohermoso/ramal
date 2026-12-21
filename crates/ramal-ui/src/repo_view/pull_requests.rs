//! Pull request creation in a tab (PRD 04, stories 22-26): the
//! configuration of this repo and "Create Pull Request…" on the menu of a
//! branch, which opens the page of a new pull request in the browser.

use ramal_core::integrations::{Layers, PullRequestConfig, Source, pull_request_url};

use super::commands::Selection;
use super::*;
use crate::commands::PullRequestFacts;
use crate::issue_linking::{not_openable, open_url};

impl RepoView {
    /// The configuration of pull requests that applies, and where it comes
    /// from (story 22). There is no global one.
    pub fn applied_pull_requests(&self) -> (Option<&PullRequestConfig>, Source) {
        Layers {
            local: self.pull_requests.as_ref(),
            shared: self
                .shared
                .as_ref()
                .and_then(ramal_core::shared_config::SharedConfig::pull_requests),
            global: None,
        }
        .resolve()
    }

    /// The configuration of pull requests of this repo, if it has one.
    pub fn local_pull_requests(&self) -> Option<&PullRequestConfig> {
        self.pull_requests.as_ref()
    }

    /// A new configuration for this repo, or `None` to inherit (story 22).
    /// The workspace saves it.
    pub fn set_pull_requests(&mut self, config: Option<PullRequestConfig>, cx: &mut Context<Self>) {
        if config == self.pull_requests {
            return;
        }
        self.pull_requests = config;
        cx.emit(RepoViewEvent::PullRequests);
        cx.notify();
    }

    /// What "Create Pull Request…" needs to know of `selection`.
    pub(super) fn pull_request_facts(&self, selection: Option<&Selection>) -> PullRequestFacts {
        let config = self.applied_pull_requests().0;
        let remote_applies = match selection {
            Some(Selection::Ref {
                remote: Some(r), ..
            }) => config.is_none_or(|c| c.uses_remote(&r.remote)),
            _ => false,
        };
        PullRequestFacts {
            configured: config.is_some(),
            remote_applies,
        }
    }

    /// The URL of a new pull request of the branch selected (story 25): a
    /// local branch by its name, a remote one by its name on the remote,
    /// within the destination repo when it is of the destination remote.
    pub fn pull_request_url(&self) -> Option<Result<String, ramal_core::integrations::UrlError>> {
        let config = self.applied_pull_requests().0?;
        let Some(Selection::Ref { label, remote }) = self.selection.as_ref() else {
            return None;
        };
        let (branch, in_dest) = match (label.kind, remote) {
            (LabelKind::Branch, _) => (label.text.as_str(), false),
            (LabelKind::Remote, Some(r)) => (
                r.branch.as_str(),
                config.dest_remote.as_deref() == Some(r.remote.as_str())
                    && config.source_remote != r.remote,
            ),
            _ => return None,
        };
        Some(pull_request_url(config, branch, in_dest))
    }

    /// "Create Pull Request…": the page opens in the browser at once; a
    /// template that gives no `http(s)` URL opens nothing and says why.
    pub(super) fn create_pull_request(&self, window: &mut Window, cx: &mut App) {
        match self.pull_request_url() {
            Some(Ok(url)) => open_url(&url, window, cx),
            Some(Err(_)) => not_openable(window, cx),
            None => {}
        }
    }

    /// A remote was renamed or removed (story 11): the configuration of
    /// this repo follows it, or goes with it.
    pub(super) fn pull_requests_follow(&mut self, change: &RemoteChange, cx: &mut Context<Self>) {
        let Some(config) = self.pull_requests.as_mut() else {
            return;
        };
        let changed = match change {
            RemoteChange::Renamed { from, to } => config.rename_remote(from, to),
            RemoteChange::Removed { name } if config.uses_remote(name) => {
                self.pull_requests = None;
                true
            }
            RemoteChange::Removed { .. } => false,
        };
        if changed {
            cx.emit(RepoViewEvent::PullRequests);
        }
    }
}

impl RepoView {
    /// The pull request providers of Preferences (story 24).
    pub fn custom_providers(&self) -> &[ramal_core::integrations::CustomProvider] {
        &self.config.providers
    }
}
