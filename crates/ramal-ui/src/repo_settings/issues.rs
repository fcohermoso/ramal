//! The section Issues of the repository settings (PRD 04, stories 15-21):
//! empty until its slice fills it.

use gpui_kit::*;

use super::{RepoSettings, Section};

pub(super) fn render(_: &RepoSettings, cx: &mut Context<RepoSettings>) -> AnyElement {
    super::empty(Section::Issues, cx)
}
