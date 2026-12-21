//! The section Remotes of the repository settings (PRD 04, stories 7-14):
//! empty until its slice fills it.

use gpui_kit::*;

use super::{RepoSettings, Section};

pub(super) fn render(_: &RepoSettings, cx: &mut Context<RepoSettings>) -> AnyElement {
    super::empty(Section::Remotes, cx)
}
