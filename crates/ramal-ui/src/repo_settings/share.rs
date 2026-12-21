//! The section Share of the repository settings (PRD 04, stories 27-32):
//! which shared file applies, what of it was left out, and "Export
//! Repository Configuration".

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ramal_core::integrations::SharedFile;
use ramal_core::shared_config::{Field, Problem, Warning};

use super::{RepoSettings, Section};
use crate::commands::{Blocked, Command};
use crate::i18n::tr;

/// What a warning of the shared file says (story 30).
fn warning_text(file: SharedFile, w: &Warning) -> SharedString {
    match &w.problem {
        Problem::NotValid => tr!("share.warning.not_valid", key = w.key.as_str()),
        Problem::Unknown => tr!("share.warning.unknown", key = w.key.as_str()),
        Problem::Unreadable(why) => tr!(
            "share.warning.unreadable",
            file = file.rel_path(),
            error = why.as_str()
        ),
    }
}

fn warning_line(id: SharedString, text: SharedString, colour: Hsla) -> AnyElement {
    h_flex()
        .id(id)
        .test_support()
        .gap_1()
        .text_color(colour)
        .child(Icon::new(IconName::TriangleAlert).xsmall())
        .child(text)
        .into_any_element()
}

/// The warnings of the shared file, all of them or those of one
/// integration, in yellow: the sections Issues and Pull requests say
/// theirs too (story 30).
pub(super) fn warnings(this: &RepoSettings, field: Option<Field>, cx: &App) -> Vec<AnyElement> {
    let view = this.view.read(cx);
    let Some(shared) = view.shared_config() else {
        return Vec::new();
    };
    let colour = cx.theme().warning;
    let prefix = field.map_or("share", |f| match f {
        Field::IssueLinking => "issues",
        Field::PullRequests => "pull-requests",
    });
    shared
        .warnings
        .iter()
        .filter(|w| field.is_none() || w.field == field)
        .enumerate()
        .map(|(i, w)| {
            let id = SharedString::from(format!("repo-settings-{prefix}-warning:{i}"));
            warning_line(id, warning_text(shared.file, w), colour)
        })
        .collect()
}

/// "Export Repository Configuration": through the tab, which asks if
/// `.ramal.toml` exists already.
fn export(this: &mut RepoSettings, window: &mut Window, cx: &mut Context<RepoSettings>) {
    this.view
        .update(cx, |v, cx| v.command(Command::ExportRepoConfig, window, cx));
}

pub(super) fn render(this: &RepoSettings, cx: &mut Context<RepoSettings>) -> AnyElement {
    let theme = cx.theme().clone();
    let view = this.view.read(cx);
    let file = view.shared_config().map(|s| s.file);
    let nothing = view.exportable().is_none();
    let applies = match file {
        Some(SharedFile::RamalToml) => tr!("share.file_ramal_toml"),
        Some(SharedFile::GitGraphJson) => tr!("share.file_git_graph"),
        None => tr!("share.file_none"),
    };
    let reason = Blocked::NothingToExport.reason();
    let export = Button::new("repo-settings-share-export")
        .small()
        .primary()
        .label(tr!("share.export"))
        .disabled(nothing)
        .when(nothing, |b| b.tooltip(reason))
        .on_click(cx.listener(|this, _, window, cx| export(this, window, cx)));
    v_flex()
        .gap_4()
        .child(super::heading(
            Section::Share.label(),
            Some(tr!("share.description")),
            cx,
        ))
        .child(
            div()
                .id("repo-settings-share-file")
                .test_support()
                .child(applies),
        )
        .children(warnings(this, None, cx))
        .child(h_flex().child(export))
        .child(
            div()
                .text_color(theme.muted_foreground)
                .child(tr!("share.export_hint")),
        )
        .into_any_element()
}
