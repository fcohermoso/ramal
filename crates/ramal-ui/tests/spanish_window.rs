//! The window in Spanish (PRD story 51), in its own process: the language
//! is one for all of it.

mod support;
use gpui_kit::AnyWindowHandle;
use ramal_core::settings::{LanguageChoice, SettingsFile};
use support::*;

fn open_in_spanish(cx: &mut TestAppContext, t: &TestRepo) -> Open {
    ramal_ui::i18n::set_language(LanguageChoice::Spanish);
    open(cx, t.path())
}

/// Right clicks `target` and looks for `labels` in its menu.
fn menu_has(cx: &mut TestAppContext, o: &Open, target: SharedString, labels: &[&'static str]) {
    settle(cx, o);
    act(cx, o, |w, cx| w.right_click(target.clone(), cx));
    let first = labels[0];
    wait_until(cx, o, first, |w, _| {
        w.try_find("popup-menu").is_some()
            && w.within("popup-menu").try_find_by_label(first).is_some()
    });
    act(cx, o, |w, _| {
        for l in labels {
            assert!(
                w.within("popup-menu").try_find_by_label(l).is_some(),
                "{l} in the menu of {target}"
            );
        }
    });
}

#[gpui_kit::test]
fn the_menus_of_the_app_are_in_spanish(_cx: &mut TestAppContext) {
    ramal_ui::i18n::set_language(LanguageChoice::Spanish);
    let names: Vec<String> = ramal_ui::menus()
        .iter()
        .map(|m| m.name.to_string())
        .filter(|n| n != "Ramal")
        .collect();
    assert_eq!(names, ["Archivo", "Ver", "Repositorio", "Ayuda"]);
}

#[gpui_kit::test]
fn the_menu_and_the_dialog_of_a_branch_are_in_spanish(cx: &mut TestAppContext) {
    let t = repo();
    let o = open_in_spanish(cx, &t);
    wait_for_label(cx, &o, "branch", "topic");
    menu_has(
        cx,
        &o,
        label("branch", "topic"),
        &[
            "Checkout de la rama",
            "Renombrar rama…",
            "Eliminar rama…",
            "Merge en la rama actual…",
            "Copiar nombre de la rama",
        ],
    );
    act(cx, &o, |w, cx| {
        let at = w.within("popup-menu").find_by_label("Eliminar rama…");
        let at = at.bounds().center();
        click_point(w, at, cx);
    });
    act(cx, &o, |w, _| {
        for l in ["Sí, eliminar", "Cancelar", "Forzar la eliminación"] {
            assert!(
                w.within("dialog").try_find_by_label(l).is_some(),
                "{l} in the dialog"
            );
        }
    });
}

#[gpui_kit::test]
fn the_language_is_chosen_in_preferences_and_asks_to_restart(cx: &mut TestAppContext) {
    let t = repo();
    let o = open_in_spanish(cx, &t);
    wait_for_label(cx, &o, "branch", "topic");
    let keys = if cfg!(target_os = "macos") {
        "cmd-,"
    } else {
        "ctrl-,"
    };
    act(cx, &o, |w, cx| w.press(keys, cx));
    let main: AnyWindowHandle = o.window.into();
    let p = cx.windows().into_iter().find(|w| *w != main).unwrap();
    let saved = || {
        let file = SettingsFile::at(o.store.path().with_file_name("settings.toml"));
        file.load().0.language
    };
    for (id, language, restart) in [
        ("pref-language:en", LanguageChoice::English, true),
        ("pref-language:es", LanguageChoice::Spanish, false),
    ] {
        cx.update_window(p, |_, w, cx| {
            w.render_frame(cx);
            w.click(id, cx);
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(saved(), language);
        assert_eq!(ramal_ui::i18n::language(), "es", "not before a restart");
        cx.update_window(p, |_, w, cx| {
            w.render_frame(cx);
            assert_eq!(w.try_find("pref-language-restart").is_some(), restart);
        })
        .unwrap();
    }
}

/// PRD 05, story 1: the texts of the note, with its three buttons inside.
/// Whether they fit in one row depends on the real font (manual test).
#[gpui_kit::test]
fn a_newer_version_is_told_in_spanish(cx: &mut TestAppContext) {
    ramal_ui::i18n::set_language(LanguageChoice::Spanish);
    cx.update(|cx| {
        gpui_kit::init(cx);
        ramal_ui::init(cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let store = StateFile::at(dir.path().join("state.json"));
    let config = WorkspaceConfig {
        updates: Some(fake_checker(Ok(Some(newer()))).0),
        ..WorkspaceConfig::default()
    };
    let window = cx.open_window(size(px(1200.), px(800.)), |window, cx| {
        let ws = cx.new(|cx| Workspace::new(store, config, window, cx));
        Root::new(ws, window, cx)
    });
    for secs in [5, 1] {
        cx.executor().advance_clock(Duration::from_secs(secs));
        cx.run_until_parked();
        cx.update_window(window.into(), |_, w, cx| w.render_frame(cx))
            .unwrap();
    }
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        let title = w.find("update-title");
        assert_eq!(title.label(), Some("Ramal 99.1.0 está disponible"));
        let buttons = [
            ("update-install", "Instalar y reiniciar"),
            ("update-notes", "Novedades"),
            ("update-later", "Más tarde"),
        ]
        .map(|(id, label)| {
            let button = w.find(id);
            assert_eq!(button.label(), Some(label));
            button.bounds()
        });
        for b in buttons {
            assert!(b.left() >= title.bounds().left(), "{b:?}");
            assert!(b.right() <= title.bounds().right(), "{b:?}");
        }
    })
    .unwrap();
}
