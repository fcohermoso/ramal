//! Where Ramal keeps `settings.toml` and `state.json` (PRD 05, "Carpeta de
//! datos de la copia empaquetada"): the user's configuration folder, or the
//! package's own in the copy of the Store, which starts with what the NSIS
//! copy had.

use std::io;
use std::path::{Path, PathBuf};

use crate::channel::Channel;

pub const SETTINGS_FILE: &str = "settings.toml";
pub const STATE_FILE: &str = "state.json";
/// Its presence says that the import is over, whatever came out of it.
pub const IMPORTED_MARK: &str = "imported";

/// The folder of this copy of Ramal. `None` when the system gives none.
pub fn config_dir() -> Option<PathBuf> {
    match Channel::current() {
        Channel::Nsis => nsis_dir(),
        Channel::Packaged => package_dir(),
    }
}

/// Where the NSIS copy downloads its updates (PRD 05, "Instalar y
/// reiniciar"): `%LOCALAPPDATA%\Ramal\updates`, inside its own folder.
pub fn updates_dir() -> Option<PathBuf> {
    Some(dirs::data_local_dir()?.join("Ramal").join("updates"))
}

/// `%APPDATA%\Ramal`, `~/Library/Application Support/Ramal`.
fn nsis_dir() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("Ramal"))
}

/// `%LOCALAPPDATA%\Packages\<family name>\LocalState`: Windows never
/// redirects it, and deletes it with the package.
#[cfg(windows)]
fn package_dir() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt as _;

    let path = windows::Storage::ApplicationData::Current()
        .and_then(|data| data.LocalFolder())
        .and_then(|folder| folder.Path())
        .ok()?;
    Some(std::ffi::OsString::from_wide(&path).into())
}

#[cfg(not(windows))]
fn package_dir() -> Option<PathBuf> {
    None
}

/// The first start of the copy of the Store takes the preferences and the
/// state of the NSIS copy. To be called before anything reads them, and only
/// by the instance that opens the window. Without them Ramal starts all the
/// same, so a failure is nobody's concern.
pub fn import_from_nsis() {
    if Channel::current() == Channel::Packaged
        && let (Some(from), Some(to)) = (nsis_dir(), package_dir())
    {
        let _ = import(&from, &to);
    }
}

/// Copies the files of `from` to `to`, once: not if `to` has the mark or a
/// file of its own. The mark is left even if a copy fails, not to try again
/// at every start. The first error, after having done all that could be done.
pub fn import(from: &Path, to: &Path) -> io::Result<()> {
    // What cannot be looked at counts as there: nothing is overwritten.
    let has = |name: &str| to.join(name).try_exists().unwrap_or(true);
    if has(IMPORTED_MARK) {
        return Ok(());
    }
    std::fs::create_dir_all(to)?;
    let copied = if has(SETTINGS_FILE) || has(STATE_FILE) {
        Ok(())
    } else {
        // Both are tried, whatever happens to the first.
        let settings = copy(from, to, SETTINGS_FILE);
        settings.and(copy(from, to, STATE_FILE))
    };
    copied.and(std::fs::write(to.join(IMPORTED_MARK), ""))
}

/// Copies the bytes as they are, through a temporary file: a copy cut short
/// does not pass for the real one. A file that is not there is no failure.
fn copy(from: &Path, to: &Path, name: &str) -> io::Result<()> {
    let bytes = match std::fs::read(from.join(name)) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let tmp = to.join(format!("{name}.tmp"));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, to.join(name))
}
