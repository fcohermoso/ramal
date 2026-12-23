//! The installer of a newer version (PRD 05, "Decisiones de tests"): its
//! download from a server on 127.0.0.1 to a temporary folder, and what is
//! left there. The fixtures are those of `update.rs`: a text signed as if it
//! were an installer. Nothing here runs one.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ramal_core::update::install::{DownloadError, Installer, clean, download};
use ramal_core::update::{CheckError, Endpoint, Update};
use ramal_test_support::http::{Answer, serve};
use tempfile::TempDir;

const KEYS: [&str; 2] = [
    "RWTgLWl28kmlW144T3IjyVmOWK3HDBYsWP6MeSeFp+Td0nqT5waBUplp",
    "RWTICGdEPBUJFxpARLazdfrtA0YjfohiCBTVzu0cti0OAATKblIQhMKa",
];

/// Long enough for a busy machine.
const PATIENCE: Duration = Duration::from_secs(30);

const INSTALLER: &[u8] = include_bytes!("fixtures/update/installer.txt");
const SIGNED: &str = include_str!("fixtures/update/installer.a.sig");
const NAME: &str = "ramal_0.7.0_x64-setup.exe";

fn update(port: u16, signature: &str) -> Update {
    Update {
        version: "0.7.0".parse().unwrap(),
        url: format!("http://127.0.0.1:{port}/setup.exe"),
        signature: signature.to_string(),
        notes: String::new(),
    }
}

/// The folder does not exist until something is downloaded.
fn folder() -> (TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let updates = dir.path().join("Ramal").join("updates");
    (dir, updates)
}

fn endpoint(port: u16) -> Endpoint {
    Endpoint::loopback(port, &KEYS, PATIENCE)
}

/// Downloads the 0.7.0 with this answer and this signature.
fn get(answer: Answer, signature: &str, folder: &Path) -> Result<Installer, DownloadError> {
    let (port, _) = serve(vec![("/setup.exe", answer)]);
    download(
        &endpoint(port),
        &update(port, signature),
        folder,
        &mut |_| {},
    )
}

/// What is in the folder, without the lock.
fn files(folder: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut names: Vec<_> = entries
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n != "lock")
        .collect();
    names.sort();
    names
}

#[test]
fn a_signed_installer_gets_its_name_and_tells_its_progress() {
    let (_dir, updates) = folder();
    let (port, _) = serve(vec![
        ("/setup.exe", Answer::Redirect("/cdn/setup.exe")),
        ("/cdn/setup.exe", Answer::ok(INSTALLER)),
    ]);
    let mut told = Vec::new();
    let installer = download(
        &endpoint(port),
        &update(port, SIGNED),
        &updates,
        &mut |percent| told.push(percent),
    )
    .unwrap();
    assert_eq!(installer.path(), updates.join(NAME));
    assert_eq!(fs::read(installer.path()).unwrap(), INSTALLER);
    assert_eq!(files(&updates), [NAME]);
    assert_eq!(told.last(), Some(&100));
    assert!(told.is_sorted_by(|a, b| a < b), "{told:?}");
}

#[test]
fn what_is_not_signed_for_this_version_never_gets_the_name() {
    for (what, body, signature) in [
        (
            "another key",
            INSTALLER,
            include_str!("fixtures/update/installer.other.sig"),
        ),
        (
            "an older installer, well signed",
            INSTALLER,
            include_str!("fixtures/update/installer.old.sig"),
        ),
        ("another content", b"something else".as_slice(), SIGNED),
        ("no signature", INSTALLER, ""),
    ] {
        let (_dir, updates) = folder();
        let answer = get(Answer::ok(body), signature, &updates);
        assert_eq!(answer.unwrap_err(), DownloadError::Signature, "{what}");
        assert_eq!(files(&updates), [""; 0], "{what}");
    }
}

#[test]
fn a_download_cut_halfway_only_leaves_the_part() {
    let (_dir, updates) = folder();
    let cut = get(Answer::Cut(INSTALLER.to_vec()), SIGNED, &updates);
    let offline = DownloadError::Network(CheckError::Connection);
    assert_eq!(cut.unwrap_err(), offline);
    let part = format!("{NAME}.part");
    assert_eq!(files(&updates), [part.as_str()]);

    // The next download starts again, and the next start deletes it.
    drop(get(Answer::ok(INSTALLER), SIGNED, &updates).unwrap());
    assert_eq!(files(&updates), [NAME]);
    fs::write(updates.join(&part), "half").unwrap();
    clean(&updates);
    assert!(!updates.exists(), "nothing for the uninstaller to leave");
}

#[test]
fn a_download_that_stalls_is_cut() {
    let (_dir, updates) = folder();
    let never = Arc::new(AtomicBool::new(false));
    for answer in [
        Answer::Silence,
        Answer::Half(INSTALLER.to_vec(), never.clone()),
    ] {
        let (port, _) = serve(vec![("/setup.exe", answer)]);
        let endpoint = Endpoint::loopback(port, &KEYS, Duration::from_millis(300));
        let start = Instant::now();
        let stalled = download(&endpoint, &update(port, SIGNED), &updates, &mut |_| {});
        let timeout = DownloadError::Network(CheckError::Timeout);
        assert_eq!(stalled.unwrap_err(), timeout);
        assert!(start.elapsed() < PATIENCE);
    }
}

#[test]
fn the_status_of_the_server_is_told() {
    let (_dir, updates) = folder();
    let (port, _) = serve(vec![]);
    let missing = download(
        &endpoint(port),
        &update(port, SIGNED),
        &updates,
        &mut |_| {},
    );
    let missing = missing.unwrap_err();
    assert_eq!(missing, DownloadError::Network(CheckError::Http(404)));
}

/// Told by the server, or counted when it does not say.
#[test]
fn one_byte_over_the_limit_is_too_large() {
    let max = INSTALLER.len() as u64;
    let with_max = |answer, max, folder: &Path| {
        let (port, _) = serve(vec![("/setup.exe", answer)]);
        let endpoint = endpoint(port).with_max_installer(max);
        download(&endpoint, &update(port, SIGNED), folder, &mut |_| {})
    };
    let (_dir, updates) = folder();
    for answer in [
        Answer::ok(INSTALLER),
        Answer::Endless(INSTALLER.len()),
        Answer::Endless(1024 * 1024),
    ] {
        let large = with_max(answer, max - 1, &updates);
        assert_eq!(large.unwrap_err(), DownloadError::TooLarge);
        assert_eq!(files(&updates), [""; 0]);
    }
    assert!(with_max(Answer::ok(INSTALLER), max, &updates).is_ok());
}

/// The user said no, and asks again.
#[test]
fn an_installer_already_there_is_only_downloaded_again_if_it_is_not_good() {
    let (_dir, updates) = folder();
    let (port, requests) = serve(vec![("/setup.exe", Answer::ok(INSTALLER))]);
    let get = || {
        download(
            &endpoint(port),
            &update(port, SIGNED),
            &updates,
            &mut |_| {},
        )
        .map(drop)
    };
    get().unwrap();
    get().unwrap();
    assert_eq!(requests.try_iter().count(), 1);

    fs::write(updates.join(NAME), "changed since").unwrap();
    get().unwrap();
    assert_eq!(requests.try_iter().count(), 1);
    assert_eq!(fs::read(updates.join(NAME)).unwrap(), INSTALLER);
}

#[test]
fn a_folder_in_use_is_neither_cleaned_nor_shared() {
    let (_dir, updates) = folder();
    let rest = Arc::new(AtomicBool::new(false));
    let half = Answer::Half(INSTALLER.to_vec(), rest.clone());
    let (port, requests) = serve(vec![("/setup.exe", half)]);
    let part = format!("{NAME}.part");
    std::thread::scope(|s| {
        let other = s.spawn(|| {
            download(
                &endpoint(port),
                &update(port, SIGNED),
                &updates,
                &mut |_| {},
            )
        });
        requests.recv_timeout(PATIENCE).unwrap();
        let start = Instant::now();
        while files(&updates).is_empty() {
            assert!(start.elapsed() < PATIENCE);
            std::thread::sleep(Duration::from_millis(5));
        }
        // Another Ramal starts, and its user updates too.
        clean(&updates);
        assert_eq!(files(&updates), [part.as_str()]);
        let second = get(Answer::ok(INSTALLER), SIGNED, &updates);
        assert_eq!(second.unwrap_err(), DownloadError::Busy);

        rest.store(true, Ordering::SeqCst);
        let installer = other.join().unwrap().unwrap();
        // Nor while the first one asks whether to close.
        clean(&updates);
        assert!(installer.path().exists());
        drop(installer);
        clean(&updates);
        assert!(!updates.exists());
    });
}

#[test]
fn cleaning_leaves_what_it_cannot_delete_and_never_makes_the_folder() {
    let (_dir, updates) = folder();
    clean(&updates);
    assert!(!updates.parent().unwrap().exists());

    // As the installer that has just started Ramal and is still open. Here
    // another folder stands for it, which is not deleted either.
    fs::create_dir_all(updates.join("not ours")).unwrap();
    fs::write(updates.join(NAME), "old").unwrap();
    #[cfg(windows)]
    let open = {
        use std::os::windows::fs::OpenOptionsExt as _;
        const FILE_SHARE_READ: u32 = 1;
        let running = updates.join("running.exe");
        fs::write(&running, "running").unwrap();
        let mut options = fs::OpenOptions::new();
        options.read(true).share_mode(FILE_SHARE_READ);
        options.open(running).unwrap()
    };
    clean(&updates);
    #[cfg(windows)]
    {
        assert_eq!(files(&updates), ["not ours", "running.exe"]);
        // Once it has ended, the next start does.
        drop(open);
        clean(&updates);
    }
    assert_eq!(files(&updates), ["not ours"]);
}
