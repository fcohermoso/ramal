//! "About Ramal" says where the copy comes from (PRD 05, "Interfaz"), in
//! both languages. In its own process: the language is one for all of it.

mod support;
use ramal_core::channel::Channel;
use ramal_core::settings::LanguageChoice;
use support::*;

/// What "About Ramal" says in a copy of `channel`.
fn about(cx: &mut TestAppContext, channel: Channel) -> (String, String) {
    let dir = tempfile::tempdir().unwrap();
    let store = StateFile::at(dir.path().join("state.json"));
    let config = WorkspaceConfig {
        channel,
        ..WorkspaceConfig::default()
    };
    let window = cx.open_window(size(px(1200.), px(800.)), |window, cx| {
        let ws = cx.new(|cx| Workspace::new(store, config, window, cx));
        Root::new(ws, window, cx)
    });
    cx.run_until_parked();
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.dispatch_action(Box::new(ramal_ui::About), cx);
    })
    .unwrap();
    cx.run_until_parked();
    let shown = cx.pending_prompt().expect("the dialog is open");
    cx.simulate_prompt_answer(match ramal_ui::i18n::language().as_str() {
        "es" => "Aceptar",
        _ => "OK",
    });
    cx.run_until_parked();
    shown
}

#[gpui_kit::test]
fn about_says_where_ramal_was_installed_from(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    cx.update(|cx| {
        gpui_kit::init(cx);
        ramal_ui::init(cx);
    });
    for (language, channel, line) in [
        (
            LanguageChoice::English,
            Channel::Nsis,
            "Installed from GitHub",
        ),
        (
            LanguageChoice::English,
            Channel::Packaged,
            "Installed from Microsoft Store",
        ),
        (
            LanguageChoice::Spanish,
            Channel::Nsis,
            "Instalado desde GitHub",
        ),
        (
            LanguageChoice::Spanish,
            Channel::Packaged,
            "Instalado desde Microsoft Store",
        ),
    ] {
        ramal_ui::i18n::set_language(language);
        let (title, detail) = about(cx, channel);
        assert_eq!(title, format!("Ramal {}", env!("CARGO_PKG_VERSION")));
        assert_eq!(detail.lines().next(), Some(line));
    }
}
