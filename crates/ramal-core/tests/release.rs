//! The signed files of a release, before anyone sees them (PRD 05, "Release
//! y CI"): what the copies already installed will read, with the code and
//! the keys they read it with. A signature of a key that Ramal does not
//! carry would leave them all without updates.
//!
//! Only `instaladores.yml` has those files, and it runs this with
//! `--include-ignored` and their folder in `RAMAL_RELEASE_DIR`.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use ramal_core::update::install::download;
use ramal_core::update::{Endpoint, MANIFEST, PUBLIC_KEYS, Update, check, current_version};
use ramal_test_support::http::{Answer, serve};
use regex::Regex;
use semver::Version;

#[test]
#[ignore = "needs the signed files of a release in RAMAL_RELEASE_DIR"]
fn the_installed_copies_accept_this_release() {
    let folder = PathBuf::from(
        std::env::var_os("RAMAL_RELEASE_DIR").expect("RAMAL_RELEASE_DIR: the folder of the files"),
    );
    let read = |name: &str| {
        let path = folder.join(name);
        fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    let version = current_version();
    let name = format!("ramal_{version}_x64-setup.exe");
    let manifest = read(MANIFEST);
    let installer = read(&name);

    let (port, _) = serve(vec![
        ("/latest.json", Answer::ok(&manifest)),
        ("/latest.json.sig", Answer::ok(&read("latest.json.sig"))),
        ("/setup.exe", Answer::ok(&installer)),
    ]);
    let endpoint = Endpoint::loopback(port, &PUBLIC_KEYS, Duration::from_secs(60));
    let update = check(&endpoint, &Version::new(0, 0, 0))
        .expect("the manifest is good")
        .expect("it is a stable version");
    let releases = "https://github.com/fcohermoso/ramal/releases";
    assert_eq!(
        update,
        Update {
            url: format!("{releases}/download/v{version}/{name}"),
            signature: String::from_utf8(read(&format!("{name}.sig"))).unwrap(),
            notes: format!("{releases}/tag/v{version}"),
            version,
        }
    );

    // The same installer, from here: its release does not exist yet.
    let update = Update {
        url: format!("http://127.0.0.1:{port}/setup.exe"),
        ..update
    };
    let updates = tempfile::tempdir().unwrap();
    let downloaded = download(&endpoint, &update, updates.path(), &mut |_| {})
        .expect("the installer is signed for this version");
    assert!(fs::read(downloaded.path()).unwrap() == installer);

    // Ramal does not read it, but the format of the manifest has it.
    let manifest: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
    let date = manifest["pub_date"].as_str().expect("pub_date");
    let rfc3339 = Regex::new(r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$").unwrap();
    assert!(rfc3339.is_match(date), "pub_date: {date}");
}
