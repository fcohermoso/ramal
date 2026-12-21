//! The section General (PRD 04, stories 2 and 3): the options of the View
//! menu for this repo, which are the same state, and the display name.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::radio::Radio;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use ramal_core::LogOrder;

use super::{Opened, RepoSettings};
use crate::commands::Command;
use crate::i18n::tr;

pub(super) struct General {
    name: Entity<InputState>,
    _sub: Subscription,
}

impl General {
    pub(super) fn new(
        opened: &Opened,
        window: &mut Window,
        cx: &mut Context<RepoSettings>,
    ) -> Self {
        let folder = opened.folder.clone();
        let shown = opened.display_name.clone().unwrap_or_default();
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(folder)
                .default_value(shown)
        });
        // Saved at every key, as in Preferences: any text is a name.
        let sub = cx.subscribe(
            &name,
            |this: &mut RepoSettings, input, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    let text = input.read(cx).value().to_string();
                    this.view.update(cx, |v, cx| v.set_display_name(&text, cx));
                }
            },
        );
        Self { name, _sub: sub }
    }
}

/// A box of the View menu: it runs the same command, so both show the
/// same and the graph reloads.
fn check(
    id: &'static str,
    label: SharedString,
    on: bool,
    command: Command,
    cx: &mut Context<RepoSettings>,
) -> Checkbox {
    Checkbox::new(id)
        .label(label)
        .checked(on)
        .on_click(cx.listener(move |this, _: &bool, window, cx| {
            this.view.update(cx, |v, cx| v.command(command, window, cx));
        }))
}

fn row(title: SharedString, control: impl IntoElement, cx: &App) -> Div {
    h_flex()
        .w_full()
        .items_start()
        .gap_4()
        .child(
            div()
                .flex_none()
                .w(px(150.))
                .text_color(cx.theme().muted_foreground)
                .child(title),
        )
        .child(div().flex_1().min_w_0().child(control))
}

pub(super) fn render(this: &RepoSettings, cx: &mut Context<RepoSettings>) -> AnyElement {
    let v = this.view.read(cx).view_checks();
    let shows = v_flex()
        .gap_2()
        .child(check(
            "repo-settings-remotes",
            tr!("repo_settings.general.remotes"),
            v.remotes,
            Command::ToggleRemotes,
            cx,
        ))
        .child(check(
            "repo-settings-tags",
            tr!("repo_settings.general.tags"),
            v.tags,
            Command::ToggleTags,
            cx,
        ))
        .child(check(
            "repo-settings-stashes",
            tr!("repo_settings.general.stashes"),
            v.stashes,
            Command::ToggleStashes,
            cx,
        ))
        .child(check(
            "repo-settings-remote-head",
            tr!("repo_settings.general.remote_head"),
            v.remote_head,
            Command::ToggleRemoteHead,
            cx,
        ));
    let orders = [
        (
            LogOrder::Date,
            "date",
            tr!("menu.order_date"),
            Command::OrderByCommitDate,
        ),
        (
            LogOrder::AuthorDate,
            "author-date",
            tr!("menu.order_author_date"),
            Command::OrderByAuthorDate,
        ),
        (
            LogOrder::Topo,
            "topo",
            tr!("menu.order_topo"),
            Command::OrderTopologically,
        ),
    ];
    let order = h_flex()
        .flex_wrap()
        .gap_x_4()
        .gap_y_1()
        .children(orders.into_iter().map(|(order, id, label, command)| {
            Radio::new(SharedString::from(format!("repo-settings-order:{id}")))
                .label(label)
                .checked(v.order == order)
                .on_click(cx.listener(move |this, _: &bool, window, cx| {
                    this.view.update(cx, |v, cx| v.command(command, window, cx));
                }))
        }));
    let first_parent = check(
        "repo-settings-first-parent",
        tr!("repo_settings.general.first_parent"),
        v.first_parent,
        Command::ToggleFirstParent,
        cx,
    );
    let name = v_flex()
        .gap_1()
        .child(Input::new(&this.general.name).id("repo-settings-display-name"))
        .child(
            div()
                .text_color(cx.theme().muted_foreground)
                .child(tr!("repo_settings.general.display_name_hint")),
        );
    v_flex()
        .gap_4()
        .child(super::heading(
            tr!("repo_settings.section.general"),
            Some(tr!("repo_settings.general.description")),
            cx,
        ))
        .child(row(tr!("repo_settings.general.display_name"), name, cx))
        .child(row(tr!("repo_settings.general.shows"), shows, cx))
        .child(row(tr!("menu.order"), order, cx))
        .child(row(tr!("menu.first_parent"), first_parent, cx))
        .into_any_element()
}
