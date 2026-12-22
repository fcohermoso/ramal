//! Looking for a newer version from the window (PRD 05, stories 1-6, 11, 13
//! and 15), with a checker that never leaves the test.

mod support;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gpui_kit::AnyWindowHandle;
use ramal_core::channel::Channel;
use ramal_core::settings::SettingsFile;
use ramal_core::update::{CheckError, Update};
use ramal_ui::commands::Command;
use support::*;

type Answer = Result<Option<Update>, CheckError>;

struct Fixture {
    o: Open,
    calls: Arc<AtomicUsize>,
}

/// A window without tabs, with this `settings.toml` and a checker that
/// answers `answer`.
fn window(cx: &mut TestAppContext, channel: Channel, settings: &str, answer: Answer) -> Fixture {
    cx.executor().allow_parking();
    cx.update(|cx| {
        gpui_kit::init(cx);
        ramal_ui::init(cx);
    });
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("settings.toml"), settings).unwrap();
    let store = StateFile::at(dir.path().join("state.json"));
    let (checker, calls) = fake_checker(answer);
    let config = WorkspaceConfig {
        channel,
        updates: Some(checker),
        ..WorkspaceConfig::default()
    };
    let (mut ws, s) = (None, store.clone());
    let window = cx.open_window(size(px(1200.), px(800.)), |window, cx| {
        let w = cx.new(|cx| Workspace::new(s, config, window, cx));
        ws = Some(w.clone());
        Root::new(w, window, cx)
    });
    cx.run_until_parked();
    let o = Open {
        window,
        ws: ws.unwrap(),
        store,
        _state: dir,
    };
    Fixture { o, calls }
}

fn nsis(cx: &mut TestAppContext, answer: Answer) -> Fixture {
    window(cx, Channel::Nsis, "", answer)
}

impl Fixture {
    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    fn wait(&self, cx: &mut TestAppContext, by: Duration) {
        cx.executor().advance_clock(by);
        cx.run_until_parked();
        settle(cx, &self.o);
    }

    /// Past the check at startup, and past the entrance of its note.
    fn start(&self, cx: &mut TestAppContext) {
        self.wait(cx, Duration::from_secs(5));
        self.wait(cx, Duration::from_secs(1));
    }

    fn ask(&self, cx: &mut TestAppContext) {
        act(cx, &self.o, |w, cx| {
            w.dispatch_action(Command::CheckForUpdates.action(), cx)
        });
        self.wait(cx, Duration::from_secs(1));
    }

    fn click(&self, cx: &mut TestAppContext, id: &'static str) {
        act(cx, &self.o, |w, cx| w.click(id, cx));
        self.wait(cx, Duration::from_secs(1));
    }

    fn shown(&self, cx: &mut TestAppContext, id: &'static str) -> Option<String> {
        let mut text = None;
        act(cx, &self.o, |w, _| {
            // `find_all`: a second note would show here.
            let all = w.find_all(id);
            assert!(all.len() <= 1, "{id} {} times", all.len());
            text = all
                .first()
                .map(|e| e.label().unwrap_or_default().to_string());
        });
        text
    }

    fn assert_nothing_shown(&self, cx: &mut TestAppContext) {
        assert_eq!(self.shown(cx, "update-title"), None);
        assert_eq!(self.shown(cx, "update-answer"), None);
    }
}

const THIS: &str = env!("CARGO_PKG_VERSION");

#[gpui_kit::test]
fn a_newer_version_is_told_after_the_window_opens_and_stays(cx: &mut TestAppContext) {
    let f = nsis(cx, Ok(Some(newer())));
    f.wait(cx, Duration::from_millis(4900));
    assert_eq!(f.calls(), 0, "the tabs go first");
    f.start(cx);
    assert_eq!(f.calls(), 1);
    assert_eq!(
        f.shown(cx, "update-title").as_deref(),
        Some("Ramal 99.1.0 is available")
    );
    let message = format!("You have {THIS}.");
    assert_eq!(f.shown(cx, "update-message"), Some(message));

    // Hours later it is still there, and nobody looked again.
    f.wait(cx, Duration::from_secs(3 * 3600));
    assert!(f.shown(cx, "update-title").is_some());
    assert_eq!(f.calls(), 1);

    // "What's New" opens the release and leaves the note.
    f.click(cx, "update-notes");
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.org/v99.1.0")
    );
    assert!(f.shown(cx, "update-title").is_some());

    // So does "Install and Restart", which for now only says it will come.
    f.click(cx, "update-install");
    let soon = f.shown(cx, "update-answer").unwrap();
    assert!(soon.contains("coming soon"), "{soon}");
    assert!(f.shown(cx, "update-title").is_some());

    // "Later" closes it for the session; asking brings it back.
    f.click(cx, "update-later");
    assert_eq!(f.shown(cx, "update-title"), None);
    f.wait(cx, Duration::from_secs(3 * 3600));
    assert_eq!(f.shown(cx, "update-title"), None);
    assert_eq!(f.calls(), 1);
    f.ask(cx);
    assert!(f.shown(cx, "update-title").is_some());
}

#[gpui_kit::test]
fn asking_twice_shows_one_note(cx: &mut TestAppContext) {
    let f = nsis(cx, Ok(Some(newer())));
    f.start(cx);
    f.ask(cx);
    f.ask(cx);
    assert_eq!(f.calls(), 3);
    assert!(f.shown(cx, "update-title").is_some(), "one, or it panics");
}

#[gpui_kit::test]
fn asking_before_the_check_at_startup_replaces_it(cx: &mut TestAppContext) {
    let f = nsis(cx, Ok(Some(newer())));
    f.ask(cx);
    f.click(cx, "update-later");
    f.start(cx);
    assert_eq!(f.calls(), 1);
    f.assert_nothing_shown(cx);
}

#[gpui_kit::test]
fn a_failure_is_only_told_to_who_asks(cx: &mut TestAppContext) {
    for (e, why) in [
        (CheckError::Connection, "No connection to GitHub."),
        (CheckError::Timeout, "GitHub took too long to answer."),
        (
            CheckError::Http(404),
            "GitHub answered with HTTP error 404.",
        ),
        (
            CheckError::Manifest,
            "The information about the latest version is not valid.",
        ),
        (
            CheckError::Signature,
            "The signature of the latest version is not valid.",
        ),
    ] {
        let f = nsis(cx, Err(e));
        f.start(cx);
        assert_eq!(f.calls(), 1);
        f.assert_nothing_shown(cx);
        f.ask(cx);
        assert_eq!(f.calls(), 2);
        assert_eq!(f.shown(cx, "update-answer").as_deref(), Some(why));
        assert_eq!(
            f.shown(cx, "update-answer-title").as_deref(),
            Some("Could not check for updates")
        );
    }
}

#[gpui_kit::test]
fn the_latest_version_is_only_told_to_who_asks_and_goes_away(cx: &mut TestAppContext) {
    let f = nsis(cx, Ok(None));
    f.start(cx);
    assert_eq!(f.calls(), 1);
    f.assert_nothing_shown(cx);
    f.ask(cx);
    let latest = format!("You have the latest version ({THIS})");
    assert_eq!(f.shown(cx, "update-answer"), Some(latest));
    // Its time, and then the way out.
    f.wait(cx, Duration::from_secs(10));
    f.wait(cx, Duration::from_secs(1));
    f.assert_nothing_shown(cx);
}

/// The Preferences window.
fn preferences(cx: &mut TestAppContext, o: &Open) -> AnyWindowHandle {
    act(cx, o, |w, cx| {
        w.dispatch_action(Command::OpenPreferences.action(), cx)
    });
    let main: AnyWindowHandle = o.window.into();
    cx.windows().into_iter().find(|w| *w != main).unwrap()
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

#[gpui_kit::test]
fn unticked_it_only_looks_when_asked(cx: &mut TestAppContext) {
    let f = window(
        cx,
        Channel::Nsis,
        "check_for_updates = false\n",
        Ok(Some(newer())),
    );
    f.start(cx);
    assert_eq!(f.calls(), 0);
    f.ask(cx);
    assert_eq!(f.calls(), 1);
    assert!(f.shown(cx, "update-title").is_some());
}

#[gpui_kit::test]
fn the_preference_is_ticked_saved_and_says_what_is_sent(cx: &mut TestAppContext) {
    let f = nsis(cx, Ok(Some(newer())));
    let p = preferences(cx, &f.o);
    in_window(cx, p, |w, cx| {
        assert_eq!(w.find("pref-check-for-updates").checked(), Some(true));
        w.click("pref-what-is-sent", cx);
    });
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://github.com/fcohermoso/ramal/blob/main/PRIVACY.md")
    );
    in_window(cx, p, |w, cx| w.click("pref-check-for-updates", cx));
    let file = SettingsFile::at(f.o.store.path().with_file_name("settings.toml"));
    assert!(!file.load().0.check_for_updates);
    // Unticked in time, the check at startup does not run either.
    f.start(cx);
    assert_eq!(f.calls(), 0);
}

/// The entries of Help.
fn help(cx: &mut TestAppContext) -> Vec<String> {
    cx.update(|cx| {
        let menus = gpui_kit::base::GlobalState::global(cx).app_menus().to_vec();
        let help = &menus.iter().find(|m| m.name == "Help").unwrap().items;
        help.iter()
            .filter_map(|i| match i {
                gpui_kit::OwnedMenuItem::Action { name, .. } => Some(name.to_string()),
                _ => None,
            })
            .collect()
    })
}

#[gpui_kit::test]
fn help_and_the_palette_offer_it(cx: &mut TestAppContext) {
    let f = nsis(cx, Ok(None));
    let entries = help(cx);
    let at = entries.iter().position(|e| e == "Check for Updates");
    let at = at.expect("in Help");
    if !cfg!(target_os = "macos") {
        assert_eq!(entries[at + 1], "About Ramal");
    }
    let facts = f.o.ws.read_with(cx, |w, cx| w.command_facts(cx));
    assert!(facts.updates);
}

/// Story 15: the Store updates its own copy.
#[gpui_kit::test]
fn the_copy_of_the_store_has_nothing_of_this(cx: &mut TestAppContext) {
    let f = window(
        cx,
        Channel::Packaged,
        "check_for_updates = true\n",
        Ok(Some(newer())),
    );
    f.start(cx);
    // Not even if its action arrived.
    f.ask(cx);
    assert_eq!(f.calls(), 0);
    f.assert_nothing_shown(cx);
    assert!(!help(cx).iter().any(|e| e == "Check for Updates"));
    let facts = f.o.ws.read_with(cx, |w, cx| w.command_facts(cx));
    assert!(!facts.updates);
    let p = preferences(cx, &f.o);
    in_window(cx, p, |w, _| {
        assert!(w.try_find("pref-theme:system").is_some());
        assert!(w.try_find("pref-check-for-updates").is_none());
        assert!(w.try_find("pref-what-is-sent").is_none());
    });
}
