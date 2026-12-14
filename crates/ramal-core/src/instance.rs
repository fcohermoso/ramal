//! Single instance (PRD story 4): the first Ramal listens on a local socket
//! (a named pipe on Windows, a Unix socket elsewhere); a second one sends
//! it the paths to open, waits for the answer and ends.
//!
//! The message is one line of JSON with the paths; the answer is `ok`.

use std::io::{self, BufRead as _, BufReader, Write as _};
use std::path::PathBuf;
use std::thread::JoinHandle;

use interprocess::local_socket::{
    GenericFilePath, GenericNamespaced, Listener, ListenerOptions, Name, Stream, prelude::*,
};

pub enum Instance {
    /// No other Ramal is running: this one listens.
    Primary(Primary),
    /// Another Ramal took the paths; this one should end.
    Secondary,
}

pub struct Primary {
    listener: Listener,
}

impl Primary {
    /// Calls `on_paths` on a thread of its own for each later instance;
    /// with no paths, that instance only wants the window in front.
    pub fn serve(self, mut on_paths: impl FnMut(Vec<PathBuf>) + Send + 'static) -> JoinHandle<()> {
        std::thread::spawn(move || {
            for conn in self.listener.incoming().filter_map(Result::ok) {
                let mut conn = BufReader::new(conn);
                let mut line = String::new();
                if conn.read_line(&mut line).is_err() {
                    continue;
                }
                if let Ok(paths) = serde_json::from_str::<Vec<PathBuf>>(&line) {
                    let _ = conn.get_mut().write_all(b"ok\n");
                    on_paths(paths);
                }
            }
        })
    }
}

/// The socket name of the current user's Ramal.
pub fn default_name() -> String {
    let user = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_default();
    format!("ramal-{user}")
}

/// Becomes the instance that listens on `name`, or hands `paths` to the one
/// that already does.
pub fn acquire(name: &str, paths: &[PathBuf]) -> io::Result<Instance> {
    if send(name, paths).is_ok() {
        return Ok(Instance::Secondary);
    }
    match ListenerOptions::new()
        .name(socket_name(name)?)
        .try_overwrite(true)
        .create_sync()
    {
        Ok(listener) => Ok(Instance::Primary(Primary { listener })),
        // Another instance started listening in between.
        Err(e) if e.kind() == io::ErrorKind::AddrInUse => {
            send(name, paths)?;
            Ok(Instance::Secondary)
        }
        Err(e) => Err(e),
    }
}

fn send(name: &str, paths: &[PathBuf]) -> io::Result<()> {
    let mut conn = BufReader::new(Stream::connect(socket_name(name)?)?);
    let mut message = serde_json::to_string(paths).map_err(io::Error::other)?;
    message.push('\n');
    conn.get_mut().write_all(message.as_bytes())?;
    let mut answer = String::new();
    conn.read_line(&mut answer)?;
    if answer.trim() == "ok" {
        Ok(())
    } else {
        Err(io::Error::other("the running Ramal did not answer"))
    }
}

/// A namespaced name where the platform has them (Windows, Linux); a socket
/// file in the temporary folder otherwise (macOS).
fn socket_name(name: &str) -> io::Result<Name<'static>> {
    if GenericNamespaced::is_supported() {
        format!("{name}.sock").to_ns_name::<GenericNamespaced>()
    } else {
        std::env::temp_dir()
            .join(format!("{name}.sock"))
            .to_fs_name::<GenericFilePath>()
    }
}
