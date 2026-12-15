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
