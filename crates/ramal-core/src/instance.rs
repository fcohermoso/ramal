//! Single instance (PRD story 4): the first Ramal listens on a local socket
//! (a named pipe on Windows, a Unix socket elsewhere); a second one sends
//! it the paths to open, waits for the answer and ends.
//!
//! The message is one line of JSON with the paths; the answer is `ok`.
//! The same socket carries the questions of Ramal's askpass (PRD 01,
//! "Credenciales"): `{"askpass":{"token":…,"prompt":…}}`, answered with
//! the JSON string typed, or `null` when cancelled ([`crate::askpass`]).

use std::io::{self, BufRead as _, BufReader, Write as _};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use interprocess::local_socket::{
    GenericFilePath, GenericNamespaced, Listener, ListenerOptions, Name, Stream, prelude::*,
};

use crate::askpass::{Askpass, Request};
use crate::channel::Channel;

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
    pub fn serve(self, on_paths: impl FnMut(Vec<PathBuf>) + Send + 'static) -> JoinHandle<()> {
        self.serve_with(on_paths, None)
    }

    /// Like [`Self::serve`], answering the questions of `askpass` too. Each
    /// connection has a thread of its own: a question waits for the user
    /// without keeping the others waiting.
    pub fn serve_with(
        self,
        on_paths: impl FnMut(Vec<PathBuf>) + Send + 'static,
        askpass: Option<Askpass>,
    ) -> JoinHandle<()> {
        let on_paths = Arc::new(Mutex::new(on_paths));
        std::thread::spawn(move || {
            for conn in self.listener.incoming().filter_map(Result::ok) {
                let on_paths = on_paths.clone();
                let askpass = askpass.clone();
                std::thread::spawn(move || {
                    let mut conn = BufReader::new(conn);
                    let mut line = String::new();
                    if conn.read_line(&mut line).is_err() {
                        return;
                    }
                    if let Ok(paths) = serde_json::from_str::<Vec<PathBuf>>(&line) {
                        let _ = conn.get_mut().write_all(b"ok\n");
                        let mut f = on_paths.lock().unwrap_or_else(|e| e.into_inner());
                        f(paths);
                    } else if let Ok(r) = serde_json::from_str::<Request>(&line) {
                        let answer =
                            askpass.and_then(|a| a.answer(&r.askpass.token, r.askpass.prompt));
                        if let Ok(mut reply) = serde_json::to_string(&answer) {
                            reply.push('\n');
                            let _ = conn.get_mut().write_all(reply.as_bytes());
                        }
                    }
                });
            }
        })
    }
}

/// The socket name of the current user's Ramal. The copy of the Store has
/// its own: opening one copy does not hand the repo to the other (PRD 05,
/// story 17).
pub fn default_name(channel: Channel) -> String {
    let user = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_default();
    match channel {
        Channel::Nsis => format!("ramal-{user}"),
        Channel::Packaged => format!("ramal-store-{user}"),
    }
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
pub(crate) fn socket_name(name: &str) -> io::Result<Name<'static>> {
    if GenericNamespaced::is_supported() {
        format!("{name}.sock").to_ns_name::<GenericNamespaced>()
    } else {
        std::env::temp_dir()
            .join(format!("{name}.sock"))
            .to_fs_name::<GenericFilePath>()
    }
}
