//! The folder of the copy of the Store and its only import from the NSIS
//! copy (PRD 05, story 16), with temporary folders instead of a package.

use std::path::PathBuf;

use ramal_core::channel::Channel;
use ramal_core::paths::{self, IMPORTED_MARK, SETTINGS_FILE, STATE_FILE, import};
use ramal_core::settings::SettingsFile;
use ramal_core::state::StateFile;

struct Dirs {
    root: tempfile::TempDir,
    nsis: PathBuf,
    package: PathBuf,
}

/// The folder of the NSIS copy with `files`, and that of the package, which
/// does not exist yet.
fn dirs(files: &[(&str, &str)]) -> Dirs {
    let root = tempfile::tempdir().unwrap();
    let nsis = root.path().join("Roaming").join("Ramal");
    let package = root.path().join("LocalState");
    std::fs::create_dir_all(&nsis).unwrap();
    for (name, text) in files {
        std::fs::write(nsis.join(name), text).unwrap();
    }
    Dirs {
        root,
        nsis,
        package,
    }
}

impl Dirs {
    fn imported(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.package.join(name)).ok()
    }

    /// The names in the folder of the package, sorted.
    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.package)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

#[test]
fn both_files_are_imported_and_the_originals_stay() {
    let d = dirs(&[
        (SETTINGS_FILE, "theme = \"dark\" # mine\n"),
        // Not a state: it is copied as it is, and set aside at the start.
        (STATE_FILE, "{ broken"),
        ("state.json.bad", "old"),
    ]);
    import(&d.nsis, &d.package).unwrap();
    assert_eq!(
        d.imported(SETTINGS_FILE).unwrap(),
        "theme = \"dark\" # mine\n"
    );
    assert_eq!(d.imported(STATE_FILE).unwrap(), "{ broken");
    assert_eq!(d.names(), [IMPORTED_MARK, SETTINGS_FILE, STATE_FILE]);
    assert!(d.nsis.join(SETTINGS_FILE).exists());
    assert!(d.nsis.join(STATE_FILE).exists());
}

#[test]
fn only_the_files_there_are_get_imported() {
    let d = dirs(&[(STATE_FILE, "{}")]);
    import(&d.nsis, &d.package).unwrap();
    assert_eq!(d.names(), [IMPORTED_MARK, STATE_FILE]);

    let d = dirs(&[(SETTINGS_FILE, "")]);
    import(&d.nsis, &d.package).unwrap();
    assert_eq!(d.names(), [IMPORTED_MARK, SETTINGS_FILE]);
}

#[test]
fn without_an_nsis_copy_only_the_mark_is_left() {
    let d = dirs(&[]);
    import(&d.nsis, &d.package).unwrap();
    assert_eq!(d.names(), [IMPORTED_MARK]);

    // Its folder may not even exist.
    let d = dirs(&[]);
    import(&d.root.path().join("nowhere"), &d.package).unwrap();
    assert_eq!(d.names(), [IMPORTED_MARK]);
}

#[test]
fn with_the_mark_nothing_is_imported_again() {
    let d = dirs(&[(SETTINGS_FILE, "theme = \"dark\"")]);
    import(&d.nsis, &d.package).unwrap();
    std::fs::remove_file(d.package.join(SETTINGS_FILE)).unwrap();
    import(&d.nsis, &d.package).unwrap();
    assert_eq!(d.names(), [IMPORTED_MARK]);
}

#[test]
fn a_folder_with_a_file_of_its_own_is_left_alone() {
    for own in [SETTINGS_FILE, STATE_FILE] {
        let d = dirs(&[(SETTINGS_FILE, "theirs"), (STATE_FILE, "theirs")]);
        std::fs::create_dir_all(&d.package).unwrap();
        std::fs::write(d.package.join(own), "mine").unwrap();
        import(&d.nsis, &d.package).unwrap();
        assert_eq!(d.imported(own).unwrap(), "mine");
        assert_eq!(d.names(), [IMPORTED_MARK, own]);
        // And it stays so once the user deletes it.
        std::fs::remove_file(d.package.join(own)).unwrap();
        import(&d.nsis, &d.package).unwrap();
        assert_eq!(d.names(), [IMPORTED_MARK]);
    }
}

#[test]
fn a_failure_leaves_the_mark_and_imports_the_rest() {
    let d = dirs(&[(STATE_FILE, "{}")]);
    // A folder cannot be read as a file.
    std::fs::create_dir(d.nsis.join(SETTINGS_FILE)).unwrap();
    assert!(import(&d.nsis, &d.package).is_err());
    assert_eq!(d.names(), [IMPORTED_MARK, STATE_FILE]);
}

/// The tests do not run inside a package.
#[test]
fn without_a_package_the_folder_is_the_usual_one() {
    assert_eq!(Channel::current(), Channel::Nsis);
    let Some(dir) = paths::config_dir() else {
        return; // No home folder.
    };
    assert!(dir.ends_with("Ramal"));
    assert_eq!(
        SettingsFile::default_location().unwrap().path(),
        dir.join("settings.toml")
    );
    assert_eq!(
        StateFile::default_location().unwrap().path(),
        dir.join("state.json")
    );
}
