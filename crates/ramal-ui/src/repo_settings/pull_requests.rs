//! The section Pull requests of the repository settings (PRD 04, stories 22-26):
//! empty until its slice fills it.

use gpui_kit::*;

use super::{RepoSettings, Section};

pub(super) fn render(_: &RepoSettings, cx: &mut Context<RepoSettings>) -> AnyElement {
    super::empty(Section::PullRequests, cx)
}
