//! The section Issues of the repository settings (PRD 04, stories 15-17):
//! the regex and the URL that apply and where they come from, edited for
//! this repo, "Use Inherited", and a proposal when nothing applies.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use ramal_core::integrations::{IssueLinking, Proposal, Source, propose};

use super::{Opened, RepoSettings, Section};
use crate::RepoView;
use crate::i18n::tr;
use crate::issue_linking::{IssueFields, Typed, source_text};

pub(super) struct Issues {
    fields: IssueFields,
    /// What applied when the fields were filled last.
    shown: Option<IssueLinking>,
    /// From the loaded commits and `origin` (story 17), once known.
    proposal: Option<Proposal>,
    _task: Option<Task<()>>,
}

fn applied(view: &Entity<RepoView>, cx: &App) -> (Option<IssueLinking>, Source) {
    let (linking, source) = view.read(cx).applied_issue_linking();
    (linking.cloned(), source)
}

impl Issues {
    pub(super) fn new(
        opened: &Opened,
        window: &mut Window,
        cx: &mut Context<RepoSettings>,
    ) -> Self {
        let shown = opened.issue_linking.clone();
        let fields = IssueFields::new("repo-settings-issues", shown.as_ref(), changed, window, cx);
        Self {
            fields,
            shown,
            proposal: None,
            _task: None,
        }
    }
}

/// Works out the proposal in the background: the subjects loaded and the
/// URL of `origin`.
pub(super) fn read(this: &mut RepoSettings, subjects: Vec<String>, cx: &mut Context<RepoSettings>) {
    let repo = this.repo.clone();
    let work = cx.background_executor().spawn(async move {
        let origin = repo
            .read_config()
            .ok()
            .and_then(|c| c.applied("remote.origin.url").and_then(|e| e.value.clone()));
        propose(subjects.iter().map(String::as_str), origin.as_deref())
    });
    this.issues._task = Some(cx.spawn(async move |this, cx| {
        let proposal = work.await;
        let _ = this.update(cx, |this, cx| {
            this.issues.proposal = proposal;
            cx.notify();
        });
    }));
}

/// A key in the regex or the URL: saved in this repo once both are valid
/// and differ from what applies (story 16).
fn changed(this: &mut RepoSettings, _: &mut Window, cx: &mut Context<RepoSettings>) {
    if let Typed::Valid(linking) = this.issues.fields.check(cx)
        && applied(&this.view, cx).0.as_ref() != Some(&linking)
    {
        this.view
            .update(cx, |v, cx| v.set_issue_linking(Some(linking), cx));
    }
    cx.notify();
}

/// What applies changed (this repo, the preferences): the fields show it,
/// unless they hold something else being typed.
pub(super) fn view_changed(
    this: &mut RepoSettings,
    window: &mut Window,
    cx: &mut Context<RepoSettings>,
) {
    let now = applied(&this.view, cx).0;
    let issues = &mut this.issues;
    if now == issues.shown {
        return;
    }
    let typed = issues.fields.value(cx);
    let empty = IssueLinking::default();
    let was = issues.shown.as_ref().unwrap_or(&empty);
    if typed == *was {
        issues.fields.fill(now.as_ref(), window, cx);
    }
    issues.shown = now;
}

/// "Use Inherited": this repo goes back to the next layer.
fn inherit(this: &mut RepoSettings, _: &mut Window, cx: &mut Context<RepoSettings>) {
    this.view.update(cx, |v, cx| v.set_issue_linking(None, cx));
}

/// "Use the Proposal": into the fields, and saved if it is complete.
fn use_proposal(this: &mut RepoSettings, window: &mut Window, cx: &mut Context<RepoSettings>) {
    let Some(p) = this.issues.proposal.clone() else {
        return;
    };
    let linking = IssueLinking {
        regex: p.regex,
        url: p.url.unwrap_or_default(),
    };
    this.issues.fields.fill(Some(&linking), window, cx);
    changed(this, window, cx);
}

fn render_proposal(p: &Proposal, cx: &mut Context<RepoSettings>) -> impl IntoElement + use<> {
    let theme = cx.theme().clone();
    let url = match &p.url {
        Some(url) => url.clone(),
        None => tr!("issue_linking.proposal_no_url").to_string(),
    };
    v_flex()
        .id("repo-settings-issues-proposal")
        .test_support()
        .gap_1()
        .p_2()
        .rounded_md()
        .border_1()
        .border_color(theme.border)
        .child(
            div()
                .text_color(theme.muted_foreground)
                .child(tr!("issue_linking.proposal_note")),
        )
        .child(div().font_family("monospace").child(p.regex.clone()))
        .child(div().font_family("monospace").child(url))
        .child(
            h_flex().child(
                Button::new("repo-settings-issues-use-proposal")
                    .small()
                    .primary()
                    .label(tr!("issue_linking.use_proposal"))
                    .on_click(cx.listener(|this, _, window, cx| use_proposal(this, window, cx))),
            ),
        )
}

pub(super) fn render(this: &RepoSettings, cx: &mut Context<RepoSettings>) -> AnyElement {
    let theme = cx.theme().clone();
    let (_, source) = applied(&this.view, cx);
    let local = this.view.read(cx).local_issue_linking().is_some();
    let proposal = (source == Source::None)
        .then_some(this.issues.proposal.as_ref())
        .flatten()
        .map(|p| render_proposal(p, cx));
    let inherit = local.then(|| {
        h_flex().child(
            Button::new("repo-settings-issues-inherit")
                .small()
                .label(tr!("issue_linking.use_inherited"))
                .on_click(cx.listener(|this, _, window, cx| inherit(this, window, cx))),
        )
    });
    v_flex()
        .gap_4()
        .child(super::heading(
            Section::Issues.label(),
            Some(tr!("issue_linking.description")),
            cx,
        ))
        .child(
            div()
                .id("repo-settings-issues-source")
                .test_support()
                .child(tr!("issue_linking.applies", source = source_text(source))),
        )
        .children(super::share::warnings(
            this,
            Some(ramal_core::shared_config::Field::IssueLinking),
            cx,
        ))
        .child(this.issues.fields.render(cx))
        .child(
            div()
                .text_color(theme.muted_foreground)
                .child(tr!("issue_linking.inherited_hint")),
        )
        .children(inherit)
        .children(proposal)
        .into_any_element()
}
