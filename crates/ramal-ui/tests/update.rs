//! Looking for a newer version from the window (PRD 05, stories 1-6, 11, 13
//! and 15), with a checker that never leaves the test; and installing it
//! (stories 7-10), from a server on 127.0.0.1 to a temporary folder, with a
//! launcher that runs nothing.

mod support;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

use gpui_kit::AnyWindowHandle;
use gpui_kit::component::WindowExt as _;
use ramal_core::channel::Channel;
use ramal_core::settings::SettingsFile;
use ramal_core::update::install::{Installer, Launcher};
use ramal_core::update::{CheckError, Endpoint, Update};
use ramal_test_support::http::{Answer as Reply, serve};
use ramal_ui::UpdateInstaller;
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
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("settings.toml"), settings).unwrap();
    window_in(cx, channel, dir, answer, None)
}

fn window_in(
    cx: &mut TestAppContext,
    channel: Channel,
    dir: tempfile::TempDir,
    answer: Answer,
    installer: Option<UpdateInstaller>,
) -> Fixture {
    cx.executor().allow_parking();
    cx.update(|cx| {
        gpui_kit::init(cx);
        ramal_ui::init(cx);
    });
    let store = StateFile::at(dir.path().join("state.json"));
    let (checker, calls) = fake_checker(answer);
    let config = WorkspaceConfig {
        channel,
        updates: Some(checker),
        installer,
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

/// The keys and the signatures of `ramal-core/tests/fixtures/update`.
const KEYS: [&str; 2] = [
    "RWTgLWl28kmlW144T3IjyVmOWK3HDBYsWP6MeSeFp+Td0nqT5waBUplp",
    "RWTICGdEPBUJFxpARLazdfrtA0YjfohiCBTVzu0cti0OAATKblIQhMKa",
];
const INSTALLER: &[u8] = include_bytes!("../../ramal-core/tests/fixtures/update/installer.txt");
const SIGNED: &str = include_str!("../../ramal-core/tests/fixtures/update/installer.a.sig");
const OLD: &str = include_str!("../../ramal-core/tests/fixtures/update/installer.old.sig");
const NAME: &str = "ramal_0.7.0_x64-setup.exe";

/// Runs nothing: writes down what it was asked to run, and the tabs that
/// `state.json` had by then.
#[derive(Debug)]
struct FakeLauncher {
    store: StateFile,
    fails: AtomicBool,
    launched: Mutex<Vec<(PathBuf, usize)>>,
}

impl Launcher for FakeLauncher {
    fn launch(&self, installer: &Installer) -> std::io::Result<()> {
        assert_eq!(std::fs::read(installer.path()).unwrap(), INSTALLER);
        let tabs = self.store.load().tabs.len();
        let launched = (installer.path().to_path_buf(), tabs);
        self.launched.lock().unwrap().push(launched);
        if self.fails.load(Ordering::SeqCst) {
            return Err(std::io::Error::other("blocked"));
        }
        Ok(())
    }
}

struct Install {
    f: Fixture,
    launcher: Arc<FakeLauncher>,
    requests: Receiver<Vec<String>>,
    updates: PathBuf,
}

/// A window that knows of the 0.7.0, whose installer the server answers with
/// `reply`.
fn installs(cx: &mut TestAppContext, channel: Channel, reply: Reply, signature: &str) -> Install {
    let dir = tempfile::tempdir().unwrap();
    let updates = dir.path().join("updates");
    // What another update left.
    std::fs::create_dir(&updates).unwrap();
    std::fs::write(updates.join("ramal_0.6.0_x64-setup.exe"), "old").unwrap();
    let launcher = Arc::new(FakeLauncher {
        store: StateFile::at(dir.path().join("state.json")),
        fails: AtomicBool::new(false),
        launched: Mutex::default(),
    });
    let (port, requests) = serve(vec![("/setup.exe", reply)]);
    let update = Update {
        version: "0.7.0".parse().unwrap(),
        url: format!("http://127.0.0.1:{port}/setup.exe"),
        signature: signature.to_string(),
        notes: "https://example.org/v0.7.0".to_string(),
    };
    let endpoint = Endpoint::loopback(port, &KEYS, Duration::from_secs(30));
    let installer = UpdateInstaller::new(endpoint, updates.clone(), launcher.clone());
    let f = window_in(cx, channel, dir, Ok(Some(update)), Some(installer));
    Install {
        f,
        launcher,
        requests,
        updates,
    }
}

impl Install {
    fn launched(&self) -> Vec<(PathBuf, usize)> {
        self.launcher.launched.lock().unwrap().clone()
    }

    fn press_install(&self, cx: &mut TestAppContext) {
        act(cx, &self.f.o, |w, cx| {
            w.dispatch_action(Command::InstallUpdate.action(), cx)
        });
    }

    /// Waits for `done`, also while an action runs.
    fn until(
        &self,
        cx: &mut TestAppContext,
        what: &str,
        mut done: impl FnMut(&mut TestAppContext) -> bool,
    ) {
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            self.f.wait(cx, Duration::from_millis(50));
            if done(cx) {
                return;
            }
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Opens a repo whose fetch from `origin` never ends, and starts it.
    fn endless_fetch(&self, cx: &mut TestAppContext) -> [TestRepo; 2] {
        let (t, origin) = (repo(), repo());
        let url = origin.path().to_string_lossy().replace('\\', "/");
        let url = format!("file:///{}", url.trim_start_matches('/'));
        t.git(&["remote", "add", "origin", &url]);
        let endless = "while true; do sleep 0.1; done; git-upload-pack";
        t.git(&["config", "remote.origin.uploadpack", endless]);
        let (ws, paths) = (self.f.o.ws.clone(), vec![t.path().to_path_buf()]);
        act(cx, &self.f.o, |w, cx| {
            ws.update(cx, |ws, cx| ws.open_paths(paths, w, cx))
        });
        wait_for_label(cx, &self.f.o, "branch", "main");
        self.fetch(cx);
        [t, origin]
    }

    /// As a command: the note is over its button.
    fn fetch(&self, cx: &mut TestAppContext) {
        act(cx, &self.f.o, |w, cx| {
            w.dispatch_action(Command::Fetch.action(), cx)
        });
        self.until(cx, "the fetch", |cx| self.fetching(cx));
    }

    fn fetching(&self, cx: &mut TestAppContext) -> bool {
        view(&self.f.o, cx).read_with(cx, |v, _| v.is_busy())
    }
}

#[gpui_kit::test]
fn installing_downloads_once_saves_the_state_and_launches(cx: &mut TestAppContext) {
    let rest = Arc::new(AtomicBool::new(false));
    let half = Reply::Half(INSTALLER.to_vec(), rest.clone());
    let i = installs(cx, Channel::Nsis, half, SIGNED);
    i.f.start(cx);
    let t = repo();
    let (ws, paths) = (i.f.o.ws.clone(), vec![t.path().to_path_buf()]);
    act(cx, &i.f.o, |w, cx| {
        ws.update(cx, |ws, cx| ws.open_paths(paths, w, cx))
    });
    std::fs::remove_file(i.f.o.store.path()).unwrap();

    i.f.click(cx, "update-install");
    i.until(cx, "the progress", |cx| {
        i.f.shown(cx, "update-percent").as_deref() == Some("50 %")
    });
    let downloading = Some("Downloading Ramal 0.7.0…".to_string());
    assert_eq!(i.f.shown(cx, "update-download"), downloading);
    assert!(i.f.shown(cx, "update-title").is_some(), "its note stays");

    // Closing the progress does not stop it, and asking again shows it.
    act(cx, &i.f.o, |w, cx| {
        let note = w.notifications(cx).last().unwrap().clone();
        note.update(cx, |note, cx| note.dismiss(w, cx));
    });
    i.f.wait(cx, Duration::from_secs(1));
    assert_eq!(i.f.shown(cx, "update-download"), None);
    i.press_install(cx);
    i.f.wait(cx, Duration::from_secs(1));
    assert_eq!(i.f.shown(cx, "update-download"), downloading);
    assert_eq!(i.launched(), []);

    rest.store(true, Ordering::SeqCst);
    i.until(cx, "the installer", |_| !i.launched().is_empty());
    assert!(!cx.has_pending_prompt());
    // Asked while it quits, nothing runs twice.
    i.press_install(cx);
    i.f.wait(cx, Duration::from_secs(1));
    // With the tab, although the file was not there.
    assert_eq!(i.launched(), [(i.updates.join(NAME), 1)]);
    assert_eq!(i.requests.try_iter().count(), 1);
    assert_eq!(i.f.shown(cx, "update-download"), None);
}

#[gpui_kit::test]
fn what_ramal_did_not_sign_is_not_installed(cx: &mut TestAppContext) {
    let i = installs(cx, Channel::Nsis, Reply::ok(INSTALLER), OLD);
    i.f.start(cx);
    i.f.click(cx, "update-install");
    i.until(cx, "the answer", |cx| {
        i.f.shown(cx, "update-answer").is_some()
    });
    let why = "The download is not signed by Ramal. It has not been installed.";
    assert_eq!(i.f.shown(cx, "update-answer").as_deref(), Some(why));
    // Until it is closed: the user may not be looking.
    i.f.wait(cx, Duration::from_secs(3600));
    assert_eq!(i.f.shown(cx, "update-answer").as_deref(), Some(why));
    assert!(i.f.shown(cx, "update-title").is_some());
    assert_eq!(i.f.shown(cx, "update-download"), None);
    assert_eq!(i.launched(), []);
    assert!(!i.updates.join(NAME).exists());
}

#[gpui_kit::test]
fn with_a_fetch_running_it_asks_and_no_installs_nothing(cx: &mut TestAppContext) {
    let i = installs(cx, Channel::Nsis, Reply::ok(INSTALLER), SIGNED);
    i.f.start(cx);
    let _repos = i.endless_fetch(cx);
    i.f.click(cx, "update-install");
    i.until(cx, "the question", |cx| cx.has_pending_prompt());
    // Not a second question.
    i.press_install(cx);
    cx.simulate_prompt_answer("Cancel");
    i.f.wait(cx, Duration::from_secs(1));
    assert!(!cx.has_pending_prompt());
    assert_eq!(i.launched(), []);
    assert!(i.fetching(cx), "still running");
    assert!(i.f.shown(cx, "update-title").is_some());

    // Later, yes: with the same download.
    i.f.click(cx, "update-install");
    i.until(cx, "the question", |cx| cx.has_pending_prompt());
    assert_eq!(i.launched(), []);
    cx.simulate_prompt_answer("Cancel it and close");
    i.until(cx, "the installer", |_| !i.launched().is_empty());
    assert_eq!(i.launched(), [(i.updates.join(NAME), 1)]);
    assert_eq!(i.requests.try_iter().count(), 1);
    i.until(cx, "the end of the fetch", |cx| !i.fetching(cx));
}

#[gpui_kit::test]
fn if_the_installer_does_not_start_ramal_goes_on(cx: &mut TestAppContext) {
    let i = installs(cx, Channel::Nsis, Reply::ok(INSTALLER), SIGNED);
    i.launcher.fails.store(true, Ordering::SeqCst);
    i.f.start(cx);
    let _repos = i.endless_fetch(cx);
    i.f.click(cx, "update-install");
    i.until(cx, "the question", |cx| cx.has_pending_prompt());
    cx.simulate_prompt_answer("Cancel it and close");
    i.until(cx, "the answer", |cx| {
        i.f.shown(cx, "update-answer").is_some()
    });
    let why = "The installer could not be opened: blocked";
    assert_eq!(i.f.shown(cx, "update-answer").as_deref(), Some(why));
    assert!(i.f.shown(cx, "update-title").is_some());
    assert_eq!(i.launched().len(), 1);

    // As if nothing had closed: with a fetch, it asks again.
    i.until(cx, "the end of the fetch", |cx| !i.fetching(cx));
    i.fetch(cx);
    i.launcher.fails.store(false, Ordering::SeqCst);
    i.f.click(cx, "update-install");
    i.until(cx, "the question", |cx| cx.has_pending_prompt());
    cx.simulate_prompt_answer("Cancel it and close");
    i.until(cx, "the installer", |_| i.launched().len() == 2);
    assert_eq!(i.requests.try_iter().count(), 1);
}

#[gpui_kit::test]
fn what_an_update_left_is_deleted_after_the_window_opens(cx: &mut TestAppContext) {
    let i = installs(cx, Channel::Nsis, Reply::ok(INSTALLER), SIGNED);
    assert!(i.updates.exists(), "the installer may still be open");
    i.f.start(cx);
    assert!(!i.updates.exists());
    assert_eq!(i.f.shown(cx, "update-answer"), None);
}

#[gpui_kit::test]
fn the_copy_of_the_store_neither_installs_nor_cleans(cx: &mut TestAppContext) {
    let i = installs(cx, Channel::Packaged, Reply::ok(INSTALLER), SIGNED);
    i.f.start(cx);
    i.press_install(cx);
    i.f.wait(cx, Duration::from_secs(1));
    assert!(i.updates.exists());
    assert_eq!(i.requests.try_iter().count(), 0);
    assert_eq!(i.launched(), []);
    i.f.assert_nothing_shown(cx);
}

/// Without a folder to download to.
#[gpui_kit::test]
fn without_an_installer_it_opens_the_page_of_the_release(cx: &mut TestAppContext) {
    let f = nsis(cx, Ok(Some(newer())));
    f.start(cx);
    f.click(cx, "update-install");
    let page = cx.opened_url();
    assert_eq!(page.as_deref(), Some("https://example.org/v99.1.0"));
}
