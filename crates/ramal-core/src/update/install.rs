//! The installer of a newer version (PRD 05, "Instalar y reiniciar"): its
//! download to `updates\`, which only keeps what is signed, what is left of
//! it at the next start, and its launch.
//!
//! A file with a lock says that a Ramal is using the folder, so that another
//! one does not delete what it downloads.

use std::fmt;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::{CheckError, Endpoint, Update, verify};

const LOCK: &str = "lock";

/// How long a download waits for the folder: a clean-up is over at once.
const LOCK_PATIENCE: Duration = Duration::from_secs(2);

/// Why there is no installer. The UI says it in its language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DownloadError {
    /// The server or the connection.
    Network(CheckError),
    /// Larger than any installer of Ramal.
    TooLarge,
    /// Not signed with a key of the [`Endpoint`] under the name of its
    /// version.
    Signature,
    /// Another Ramal is downloading.
    Busy,
    /// It could not be written, in the words of the system.
    File(String),
}

impl From<ureq::Error> for DownloadError {
    fn from(e: ureq::Error) -> Self {
        Self::Network(e.into())
    }
}

impl From<io::Error> for DownloadError {
    fn from(e: io::Error) -> Self {
        Self::File(e.to_string())
    }
}

/// An installer on disk whose signature is good: only [`download`] makes
/// one. Nobody cleans its folder while it lives.
#[derive(Debug)]
pub struct Installer {
    path: PathBuf,
    _lock: File,
}

impl Installer {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Leaves the installer of `update` in `folder`, verified. One that is
/// already there and is good is not downloaded again. `progress` gets the
/// percent each time it changes, if the server says the size.
///
/// Until its signature is verified it is called `.part`; a download that is
/// cut leaves that, for [`clean`] or the next one.
pub fn download(
    endpoint: &Endpoint,
    update: &Update,
    folder: &Path,
    progress: &mut dyn FnMut(u8),
) -> Result<Installer, DownloadError> {
    let lock = lock(folder)?;
    let name = update.installer_name();
    let signed = |content: &[u8]| verify(content, &update.signature, &endpoint.keys, &name).is_ok();
    let path = folder.join(&name);
    if !fs::read(&path).is_ok_and(|content| signed(&content)) {
        let part = folder.join(format!("{name}.part"));
        match fetch(endpoint, &update.url, &part, progress) {
            Err(DownloadError::TooLarge) => {
                let _ = fs::remove_file(&part);
                return Err(DownloadError::TooLarge);
            }
            other => other?,
        }
        // What is on disk, which is what will run.
        if !signed(&fs::read(&part)?) {
            let _ = fs::remove_file(&part);
            return Err(DownloadError::Signature);
        }
        fs::rename(&part, &path)?;
    }
    Ok(Installer { path, _lock: lock })
}

fn fetch(
    endpoint: &Endpoint,
    url: &str,
    to: &Path,
    progress: &mut dyn FnMut(u8),
) -> Result<(), DownloadError> {
    let mut response = endpoint.download_agent().get(url).call()?;
    let body = response.body_mut();
    let total = body.content_length();
    if total.is_some_and(|t| t > endpoint.max_installer) {
        return Err(DownloadError::TooLarge);
    }
    let mut file = File::create(to)?;
    let mut reader = body.as_reader();
    let mut buffer = vec![0; 64 * 1024];
    let (mut received, mut told) = (0, None);
    loop {
        let n = match reader.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(ureq::Error::from(e).into()),
        };
        // What arrives, whatever the server said.
        received += n as u64;
        if received > endpoint.max_installer {
            return Err(DownloadError::TooLarge);
        }
        file.write_all(&buffer[..n])?;
        let percent = total
            .filter(|t| *t > 0)
            .map(|t| (received * 100 / t).min(100) as u8);
        if let Some(p) = percent
            && told != percent
        {
            told = percent;
            progress(p);
        }
    }
}

/// Deletes what is left in `folder`, and the folder, unless a Ramal is using
/// it. What cannot be deleted, such as the installer that has just started
/// this Ramal and is still open, waits for the next start.
pub fn clean(folder: &Path) {
    // Without the folder there is no lock either, and nothing to do.
    let Ok(Some(lock)) = try_lock(folder) else {
        return;
    };
    if let Ok(entries) = fs::read_dir(folder) {
        for entry in entries.flatten().filter(|e| e.file_name() != LOCK) {
            let _ = fs::remove_file(entry.path());
        }
    }
    // While it is still held: nobody takes one that is about to go.
    let _ = fs::remove_file(folder.join(LOCK));
    drop(lock);
    let _ = fs::remove_dir(folder);
}

/// The folder for this Ramal alone, until the file is closed; also if the
/// process dies.
fn lock(folder: &Path) -> Result<File, DownloadError> {
    let start = Instant::now();
    loop {
        // Inside: a clean-up takes the folder with it.
        let taken = fs::create_dir_all(folder).and_then(|()| try_lock(folder));
        match taken {
            Ok(Some(lock)) => return Ok(lock),
            _ if start.elapsed() < LOCK_PATIENCE => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Ok(None) => return Err(DownloadError::Busy),
            Err(e) => return Err(e.into()),
        }
    }
}

/// `None` if another one has it.
fn try_lock(folder: &Path) -> io::Result<Option<File>> {
    let path = folder.join(LOCK);
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)?;
    match file.try_lock() {
        // Unless a clean-up deleted it between the two.
        Ok(()) => Ok(path.exists().then_some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(e),
    }
}

/// What runs an installer. The tests have one that runs nothing.
pub trait Launcher: fmt::Debug + Send + Sync {
    /// Starts it and returns: it goes on once Ramal has closed.
    fn launch(&self, installer: &Installer) -> io::Result<()>;
}

/// Runs the NSIS installer over this copy of Ramal.
#[derive(Clone, Copy, Debug)]
pub struct NsisLauncher;

impl Launcher for NsisLauncher {
    fn launch(&self, installer: &Installer) -> io::Result<()> {
        command(installer.path()).spawn().map(drop)
    }
}

fn command(installer: &Path) -> Command {
    let mut command = Command::new(installer);
    command
        // Only its progress bar, no new shortcuts, and Ramal again at the
        // end. The template of cargo-packager 0.11.8 knows them.
        .args(["/P", "/NS", "/R"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without running it: the CI installs for real (corte 5).
    #[test]
    fn the_installer_runs_in_passive_mode_and_opens_ramal_again() {
        let path = Path::new("ramal_0.7.0_x64-setup.exe");
        let command = command(path);
        assert_eq!(command.get_program(), path);
        assert_eq!(command.get_args().collect::<Vec<_>>(), ["/P", "/NS", "/R"]);
    }
}
