//! The Preferences window, the theme and the menus (PRD stories 49, 50, 52
//! and 53). A change is saved and applies at once to every tab.

mod support;
use gpui_kit::AnyWindowHandle;
use gpui_kit::component::{ActiveTheme as _, ThemeMode};
use ramal_core::settings::{DateFormat, DateType, GraphStyle, SettingsFile, ThemeChoice};
use support::*;

fn file(o: &Open) -> SettingsFile {
    SettingsFile::at(o.store.path().with_file_name("settings.toml"))
}

fn with_settings(cx: &mut TestAppContext, t: &TestRepo, text: &str) -> Open {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("settings.toml"), text).unwrap();
    let store = StateFile::at(dir.path().join("state.json"));
    open_with(cx, t.path(), store, dir)
}

fn shortcut() -> &'static str {
    if cfg!(target_os = "macos") {
        "cmd-,"
    } else {
        "ctrl-,"
    }
}

/// The windows open besides the one of the tabs.
fn others(cx: &mut TestAppContext, o: &Open) -> Vec<AnyWindowHandle> {
    let main: AnyWindowHandle = o.window.into();
    cx.windows().into_iter().filter(|w| *w != main).collect()
}

fn open_preferences(cx: &mut TestAppContext, o: &Open) -> AnyWindowHandle {
    act(cx, o, |w, cx| w.press(shortcut(), cx));
    let found = others(cx, o);
    assert_eq!(found.len(), 1, "one Preferences window");
    found[0]
}

fn in_window(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut Window, &mut App),
) {
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        f(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// Clicks `target`, first scrolling the window until it is in view: the
/// window is shorter than its contents.
fn click(cx: &mut TestAppContext, window: AnyWindowHandle, target: &'static str) {
    scroll_into_view(cx, window, target);
    in_window(cx, window, |w, cx| w.click(target, cx));
}

/// Scrolls the window by `y` pixels, over whichever setting is in view (the
/// scroll container itself is not a target).
fn scroll_by(cx: &mut TestAppContext, window: AnyWindowHandle, y: f32) {
    const ANY: [&str; 6] = [
        "pref-theme:system",
        "pref-graph-style:rounded",
        "pref-dim-merges",
        "pref-centre-detail",
        "pref-only-current-branch",
        "pref-markdown",
    ];
    in_window(cx, window, |w, cx| {
        let over = ANY
            .into_iter()
            .find(|id| w.try_find(*id).is_some_and(|e| e.visible()))
            .expect("some setting in view");
        let delta = gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(y)));
        w.scroll(over, delta, cx);
    });
}

fn scroll_into_view(cx: &mut TestAppContext, window: AnyWindowHandle, target: &'static str) {
    let visible = |cx: &mut TestAppContext| {
        let mut seen = false;
        in_window(cx, window, |w, _| {
            let e = w.find(target);
            // Wholly in view: half of it below the fold is not clicked.
            seen = e.visible() && e.bounds().bottom() <= w.viewport_size().height;
        });
        seen
    };
    if visible(cx) {
        return;
    }
    scroll_by(cx, window, 5000.);
    for _ in 0..60 {
        if visible(cx) {
            return;
        }
        scroll_by(cx, window, -100.);
    }
    panic!("{target} never came into view");
}

fn type_in(cx: &mut TestAppContext, window: AnyWindowHandle, target: &'static str, text: &str) {
    click(cx, window, target);
    in_window(cx, window, |w, cx| {
        w.press(select_all(), cx);
        w.input(text, cx);
    });
}

#[gpui_kit::test]
fn the_shortcut_opens_one_window_and_escape_closes_it(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    let p = open_preferences(cx, &o);
    assert_eq!(open_preferences(cx, &o), p, "the same one again");
    in_window(cx, p, |w, cx| w.press("escape", cx));
    assert!(others(cx, &o).is_empty());
}

#[gpui_kit::test]
fn a_change_is_saved_and_applies_to_every_tab(cx: &mut TestAppContext) {
    let (a, b) = (repo(), repo());
    a.write("new.txt", "x");
    let o = open(cx, a.path());
    wait_for_label(cx, &o, "branch", "topic");
    let paths = vec![b.path().to_path_buf()];
    let ws = o.ws.clone();
    act(cx, &o, |w, cx| {
        ws.update(cx, |ws, cx| ws.open_paths(paths, w, cx));
    });
    let (va, vb) =
        o.ws.read_with(cx, |w, _| (w.tab_view(0).unwrap(), w.tab_view(1).unwrap()));
    wait_until(cx, &o, "the uncommitted row", |_, cx| {
        va.read(cx).uncommitted() == Some(1)
    });

    let p = open_preferences(cx, &o);
    for id in [
        "pref-date-format:relative",
        "pref-date-type:commit",
        "pref-graph-style:angular",
        "pref-centre-detail",
        "pref-show-uncommitted",
        "pref-only-current-branch",
        "pref-column-author",
    ] {
        click(cx, p, id);
    }
    type_in(cx, p, "pref-initial-commits", "2");
    type_in(cx, p, "pref-more-commits", "7");
    type_in(cx, p, "pref-search-depth", "4");
    type_in(cx, p, "pref-graph-colours", "#112233, #445566");
    for id in ["pref-show-signature", "pref-shortcodes", "pref-markdown"] {
        click(cx, p, id);
    }

    let (s, warnings) = file(&o).load();
    assert!(warnings.is_empty());
    assert_eq!(s.date_format, DateFormat::Relative);
    assert_eq!(s.date_type, DateType::Commit);
    assert_eq!(s.graph_style, GraphStyle::Angular);
    assert!(!s.centre_detail && !s.show_uncommitted && s.only_current_branch);
    assert!(!s.columns.author && s.columns.date);
    assert_eq!((s.initial_commits, s.more_commits), (2, 7));
    assert_eq!(s.search_depth, 4);
    assert_eq!(s.graph_colours, [0x112233, 0x445566]);
    assert!(!s.messages.signature && !s.messages.shortcodes && !s.messages.markdown);

    for v in [va, vb] {
        v.read_with(cx, |v, _| {
            let c = v.config();
            assert_eq!(c.date_format, DateFormat::Relative);
            assert_eq!(c.graph_style, GraphStyle::Angular);
            assert_eq!(c.palette[..], [0x112233, 0x445566]);
            assert_eq!((c.history.initial, c.history.more), (2, 7));
            assert!(!c.messages.signature && !c.messages.markdown);
            assert_eq!(v.uncommitted(), None, "the row is hidden");
        });
    }
    act(cx, &o, |w, _| assert!(w.try_find("col-author").is_none()));
}

#[gpui_kit::test]
fn a_value_that_is_not_valid_is_not_saved(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    let p = open_preferences(cx, &o);
    for (id, bad, good) in [
        ("pref-initial-commits", "0", "25"),
        ("pref-graph-colours", "red", "#112233"),
    ] {
        type_in(cx, p, id, bad);
        in_window(cx, p, |w, _| {
            assert!(
                w.try_find(SharedString::from(format!("{id}-invalid")))
                    .is_some()
            );
        });
        let (s, _) = file(&o).load();
        assert_eq!((s.initial_commits, s.graph_colours.len()), {
            if id == "pref-initial-commits" {
                (300, 12)
            } else {
                (25, 12)
            }
        });
        type_in(cx, p, id, good);
        in_window(cx, p, |w, _| {
            assert!(
                w.try_find(SharedString::from(format!("{id}-invalid")))
                    .is_none()
            );
        });
    }
    let (s, _) = file(&o).load();
    assert_eq!((s.initial_commits, s.graph_colours), (25, vec![0x112233]));
}

#[gpui_kit::test]
fn the_theme_can_be_forced(cx: &mut TestAppContext) {
    let t = repo();
    let o = with_settings(cx, &t, "theme = \"dark\"\n");
    wait_for_label(cx, &o, "branch", "topic");
    cx.update(|cx| assert_eq!(cx.theme().mode, ThemeMode::Dark));
    let p = open_preferences(cx, &o);
    click(cx, p, "pref-theme:light");
    cx.update(|cx| assert_eq!(cx.theme().mode, ThemeMode::Light));
    assert_eq!(file(&o).load().0.theme, ThemeChoice::Light);
}

#[gpui_kit::test]
fn a_mistake_in_the_file_is_told(cx: &mut TestAppContext) {
    let t = repo();
    let o = with_settings(cx, &t, "initial_commits = \"lots\"\n");
    wait_for_label(cx, &o, "branch", "topic");
    act(cx, &o, |w, cx| {
        assert!(w.try_find("settings-warning").is_some());
        w.click("settings-warning-dismiss", cx);
    });
    act(cx, &o, |w, _| {
        assert!(w.try_find("settings-warning").is_none())
    });
}

#[gpui_kit::test]
fn the_menus_do_what_the_shortcuts_do(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    let names: Vec<String> = ramal_ui::menus()
        .iter()
        .map(|m| m.name.to_string())
        .collect();
    let expected: &[&str] = if cfg!(target_os = "macos") {
        &["Ramal", "File", "View", "Repository", "Help"]
    } else {
        &["File", "View", "Repository", "Help"]
    };
    assert_eq!(names, expected);

    // The bar in the window, for systems without one of their own.
    if cfg!(target_os = "macos") {
        act(cx, &o, |w, _| assert!(w.try_find("menu-bar").is_none()));
        return;
    }
    act(cx, &o, |w, cx| {
        let at = w.within("menu-bar").find_by_label("File").bounds();
        click_point(w, at.center(), cx);
    });
    act(cx, &o, |w, cx| {
        let at = w
            .within("popup-menu")
            .find_by_label("Preferences…")
            .bounds();
        click_point(w, at.center(), cx);
    });
    assert_eq!(others(cx, &o).len(), 1);
}

#[gpui_kit::test]
fn the_view_menu_turns_shortcodes_and_markdown_off_and_on(cx: &mut TestAppContext) {
    let t = repo();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    let ticked = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let menus = gpui_kit::base::GlobalState::global(cx).app_menus().to_vec();
            let view = &menus.iter().find(|m| m.name == "View").unwrap().items;
            view.iter()
                .filter_map(|i| match i {
                    gpui_kit::OwnedMenuItem::Action { name, checked, .. } => {
                        Some((name.to_string(), *checked))
                    }
                    _ => None,
                })
                .filter(|(n, _)| n.contains("Markdown") || n.contains("gitmoji"))
                .map(|(_, c)| c)
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(ticked(cx), [true, true]);
    act(cx, &o, |w, cx| {
        w.dispatch_action(Box::new(ramal_ui::ToggleMarkdown), cx)
    });
    cx.run_until_parked();
    let (s, _) = file(&o).load();
    assert!(!s.messages.markdown && s.messages.shortcodes);
    assert_eq!(ticked(cx), [true, false]);
    act(cx, &o, |w, cx| {
        w.dispatch_action(Box::new(ramal_ui::ToggleShortcodes), cx);
        w.dispatch_action(Box::new(ramal_ui::ToggleMarkdown), cx);
    });
    cx.run_until_parked();
    let (s, _) = file(&o).load();
    assert!(s.messages.markdown && !s.messages.shortcodes);
    assert_eq!(ticked(cx), [false, true]);
}

#[gpui_kit::test]
fn the_global_issue_linking_is_saved_once_valid(cx: &mut TestAppContext) {
    use ramal_core::integrations::IssueLinking;
    let t = repo();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    let p = open_preferences(cx, &o);
    let global = |cx: &mut TestAppContext| {
        o.ws.read_with(cx, |w, _| w.settings().integrations.issue_linking.clone())
    };
    type_in(cx, p, "pref-issues-regex", r"#(\d+)");
    // Without a URL it is not valid: nothing is saved, and it says why.
    in_window(cx, p, |w, _| {
        assert!(w.try_find("pref-issues-url-error").is_some());
    });
    assert_eq!(global(cx), None);
    type_in(cx, p, "pref-issues-url", "https://x.org/$1");
    let wanted = IssueLinking {
        regex: r"#(\d+)".to_string(),
        url: "https://x.org/$1".to_string(),
    };
    assert_eq!(global(cx), Some(wanted.clone()));
    assert_eq!(file(&o).load().0.integrations.issue_linking, Some(wanted));
    // Both empty: no global linking.
    for target in ["pref-issues-regex", "pref-issues-url"] {
        click(cx, p, target);
        in_window(cx, p, |w, cx| {
            w.press(select_all(), cx);
            w.press("backspace", cx);
        });
    }
    assert_eq!(global(cx), None);
    in_window(cx, p, |w, cx| w.press("escape", cx));
}

#[gpui_kit::test]
fn custom_providers_are_added_edited_and_deleted(cx: &mut TestAppContext) {
    use ramal_core::integrations::CustomProvider;
    let t = repo();
    let o = open(cx, t.path());
    wait_for_label(cx, &o, "branch", "topic");
    let p = open_preferences(cx, &o);
    let providers = |cx: &mut TestAppContext| {
        o.ws.read_with(cx, |w, _| w.settings().integrations.providers.clone())
    };
    let provider = |name: &str, template: &str| CustomProvider {
        name: name.to_string(),
        template: template.to_string(),
    };

    // Without a name or a template it says why and saves nothing.
    click(cx, p, "pref-provider-save");
    in_window(cx, p, |w, _| {
        assert!(w.try_find("pref-provider-error").is_some())
    });
    type_in(cx, p, "pref-provider-name", "Corp");
    click(cx, p, "pref-provider-save");
    in_window(cx, p, |w, _| {
        assert!(w.try_find("pref-provider-error").is_some())
    });
    assert!(providers(cx).is_empty());

    type_in(cx, p, "pref-provider-template", "https://c/$4");
    click(cx, p, "pref-provider-save");
    assert_eq!(providers(cx), [provider("Corp", "https://c/$4")]);
    assert_eq!(
        file(&o).load().0.integrations.providers,
        [provider("Corp", "https://c/$4")]
    );

    // A second one with the same name is refused.
    type_in(cx, p, "pref-provider-name", "Corp");
    type_in(cx, p, "pref-provider-template", "https://d/$4");
    click(cx, p, "pref-provider-save");
    in_window(cx, p, |w, _| {
        assert!(w.try_find("pref-provider-error").is_some())
    });
    assert_eq!(providers(cx).len(), 1);

    // Editing keeps its place; deleting takes it away.
    click(cx, p, "pref-provider-edit:Corp");
    type_in(cx, p, "pref-provider-template", "https://e/$4");
    click(cx, p, "pref-provider-save");
    assert_eq!(providers(cx), [provider("Corp", "https://e/$4")]);
    click(cx, p, "pref-provider-delete:Corp");
    assert!(providers(cx).is_empty());
    assert!(file(&o).load().0.integrations.providers.is_empty());
    in_window(cx, p, |w, cx| w.press("escape", cx));
}
