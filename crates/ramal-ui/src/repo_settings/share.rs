//! The section Share of the repository settings (PRD 04, stories 27-32):
//! empty until its slice fills it.

use gpui_kit::*;

use super::{RepoSettings, Section};

pub(super) fn render(_: &RepoSettings, cx: &mut Context<RepoSettings>) -> AnyElement {
    super::empty(Section::Share, cx)
}
