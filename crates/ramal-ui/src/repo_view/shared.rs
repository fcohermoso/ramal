//! The shared configuration in a tab (PRD 04, stories 27-32): the layer
//! of `.ramal.toml` or `vscode-git-graph.json` between this repo and the
//! global one, read again when either file changes, and "Export
//! Repository Configuration", which writes `.ramal.toml`.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::notification::{Notification, NotificationType};
use ramal_core::integrations::Layers;
use ramal_core::shared_config::{self, RAMAL_TOML, SharedConfig};

use super::*;

impl RepoView {
    /// The shared configuration of the repo, if it has a shared file.
    pub fn shared_config(&self) -> Option<&SharedConfig> {
        self.shared.as_ref()
    }

    /// Reads the shared file again (story 28): the links of the detail,
    /// "View Issue" and "Create Pull Request…" use what it says now.
    pub(super) fn reload_shared(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.repo().map(|r| r.root().to_path_buf()) else {
            return;
        };
        let shared = SharedConfig::read(&root);
        if shared == self.shared {
            return;
        }
        self.shared = shared;
        self.linking_changed(cx);
        cx.notify();
    }

    /// What "Export Repository Configuration" writes (story 31): for each
    /// integration, what applies if it comes from this repo or from the
    /// shared file. `None` when there is nothing.
    pub(crate) fn exportable(
        &self,
    ) -> Option<(
        Option<ramal_core::integrations::IssueLinking>,
        Option<PullRequestConfig>,
    )> {
        let shared = self.shared.as_ref();
        let linking = Layers {
            local: self.issue_linking.as_ref(),
            shared: shared.and_then(SharedConfig::issue_linking),
            global: None,
        }
        .exportable()
        .cloned();
        let pulls = Layers {
            local: self.pull_requests.as_ref(),
            shared: shared.and_then(SharedConfig::pull_requests),
            global: None,
        }
        .exportable()
        .cloned();
        (linking.is_some() || pulls.is_some()).then_some((linking, pulls))
    }

    /// "Export Repository Configuration": writes `.ramal.toml`, asking
    /// first if it exists already.
    pub(crate) fn export_repo_config(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(repo) = self.repo() else { return };
        if self.exportable().is_none() {
            return;
        }
        if !shared_config::ramal_toml(repo.root()).exists() {
            self.export_now(window, cx);
            return;
        }
        let view = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (ok, cancel) = (view.clone(), view.clone());
            alert
                .title(tr!("share.export"))
                .description(
                    div()
                        .id("share-export-ask")
                        .test_support()
                        .child(tr!("share.export_ask")),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            Button::new("share-export-cancel")
                                .label(tr!("common.cancel"))
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let _ = cancel.update(cx, |v, cx| v.refocus(window, cx));
                                }),
                        )
                        .child(
                            Button::new("share-export-ok")
                                .primary()
                                .label(tr!("share.export_ok"))
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let _ = ok.update(cx, |v, cx| {
                                        v.export_now(window, cx);
                                        v.refocus(window, cx);
                                    });
                                }),
                        ),
                )
        });
    }

    /// Back to the tab, unless the panel is still open under the question.
    fn refocus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !window.has_active_dialog(cx) {
            window.focus(&self.focus, cx);
        }
    }

    /// Writes `.ramal.toml`, with the watcher silenced: the tab reads it
    /// again itself.
    fn export_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(repo), Some((linking, pulls))) = (self.repo(), self.exportable()) else {
            return;
        };
        let muter = self.watcher.as_ref().map(RepoWatcher::muter);
        if let Some(m) = &muter {
            m.mute();
        }
        let done = shared_config::export(repo.root(), linking.as_ref(), pulls.as_ref());
        if let Some(m) = &muter {
            m.unmute();
        }
        match done {
            Ok(_) => {
                self.reload_shared(cx);
                self.recount(cx);
                exported(window, cx);
            }
            Err(e) => export_failed(e.to_string(), window, cx),
        }
    }
}

struct Exported;

fn exported(window: &mut Window, cx: &mut App) {
    let note = Notification::new()
        .with_type(NotificationType::Success)
        .id::<Exported>()
        .content(|_, _, _| {
            div()
                .id("share-exported")
                .test_support()
                .text_sm()
                .child(tr!("share.exported", file = RAMAL_TOML))
                .into_any_element()
        });
    window.push_notification(note, cx);
}

fn export_failed(error: String, window: &mut Window, cx: &mut App) {
    let note = Notification::new()
        .with_type(NotificationType::Error)
        .id::<Exported>()
        .content(move |_, _, _| {
            div()
                .id("share-export-failed")
                .test_support()
                .text_sm()
                .child(tr!("share.export_failed", error = error.clone()))
                .into_any_element()
        });
    window.push_notification(note, cx);
}
