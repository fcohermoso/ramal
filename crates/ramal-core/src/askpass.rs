//! Ramal's askpass (PRD 01, "Credenciales"; stories 25-28). Git and ssh run
//! the program in `GIT_ASKPASS` / `SSH_ASKPASS` with the question as its
//! only argument and read the answer from its stdout. That program is
//! Ramal itself: with [`TOKEN_VAR`] in its environment it does not open a
//! window but sends the question to the running Ramal over the
//! single-instance socket ([`crate::instance`]), waits, prints the answer
//! and ends, with a code other than 0 when the user cancels. Nothing is
//! written to disk.
//!
//! The running Ramal gives each action a token of its own ([`Ticket`]),
//! so that each question reaches the tab that started the action.

use std::collections::HashMap;
use std::hash::{BuildHasher as _, Hasher as _, RandomState};
use std::io::{self, BufRead as _, BufReader, Write as _};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard};

use interprocess::local_socket::{Stream, prelude::*};
use ramal_git::AskpassProgram;
use serde::{Deserialize, Serialize};

/// The token of the action that asks.
pub const TOKEN_VAR: &str = "RAMAL_ASKPASS_TOKEN";
/// The name of the socket of the Ramal that asks.
pub const SOCKET_VAR: &str = "RAMAL_ASKPASS_SOCKET";
/// The flag that runs the askpass mode explicitly: `ramal --askpass <q>`.
pub const FLAG: &str = "--askpass";

/// What git or ssh asks, as Ramal shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Prompt {
    /// `Username for 'https://host': `, typed in the clear.
    Username { url: String },
    /// `Password for 'https://user@host': `, hidden.
    Password { url: String },
    /// `Enter passphrase for key '/path': `, hidden.
    Passphrase { key: String },
    /// An unknown ssh host: accepted (`yes`) or not, with its fingerprint
    /// in sight.
    HostKey {
        host: Option<String>,
        fingerprint: Option<String>,
        text: String,
    },
    /// Anything else, as is; hidden if it looks like a secret.
    Other { text: String, secret: bool },
}

impl Prompt {
    pub fn parse(prompt: &str) -> Self {
        let quoted = |rest: &str| rest.split('\'').next().unwrap_or_default().to_string();
        let p = prompt.trim();
        if let Some(rest) = p.strip_prefix("Username for '") {
            return Self::Username { url: quoted(rest) };
        }
        if let Some(rest) = p.strip_prefix("Password for '") {
            return Self::Password { url: quoted(rest) };
        }
        if let Some(rest) = p.strip_prefix("Enter passphrase for key '") {
            return Self::Passphrase { key: quoted(rest) };
        }
        if p.contains("(yes/no") {
            let host = p
                .split_once("authenticity of host '")
                .map(|(_, rest)| quoted(rest));
            let fingerprint = p.lines().find_map(|l| {
                let (kind, rest) = l.split_once(" key fingerprint is ")?;
                let print = rest.trim().trim_end_matches('.');
                Some(format!("{} {print}", kind.trim()))
            });
            return Self::HostKey {
                host,
                fingerprint,
                text: p.to_string(),
            };
        }
        let lower = p.to_lowercase();
        let secret = lower
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| ["password", "passphrase", "pin", "token"].contains(&w));
        Self::Other {
            text: p.to_string(),
            secret,
        }
    }

    /// Whether what is typed is hidden.
    pub fn is_secret(&self) -> bool {
        match self {
            Self::Password { .. } | Self::Passphrase { .. } => true,
            Self::Other { secret, .. } => *secret,
            Self::Username { .. } | Self::HostKey { .. } => false,
        }
    }
}

/// A question waiting for the user. Dropped without an answer, it is
/// cancelled.
pub struct Question {
    pub prompt: String,
    reply: SyncSender<Option<String>>,
}

impl std::fmt::Debug for Question {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Question")
            .field("prompt", &self.prompt)
            .finish_non_exhaustive()
    }
}

impl Question {
    /// A question and where its answer arrives: `None` if cancelled.
    pub fn new(prompt: impl Into<String>) -> (Self, Receiver<Option<String>>) {
        let (reply, rx) = mpsc::sync_channel(1);
        (
            Self {
                prompt: prompt.into(),
                reply,
            },
            rx,
        )
    }

    pub fn kind(&self) -> Prompt {
        Prompt::parse(&self.prompt)
    }

    pub fn answer(self, answer: String) {
        let _ = self.reply.send(Some(answer));
    }

    pub fn cancel(self) {
        let _ = self.reply.send(None);
    }
}

/// Where the questions of an action go.
pub type OnQuestion = Arc<dyn Fn(Question) + Send + Sync>;

enum Entry {
    Ask(OnQuestion),
    /// The periodic fetch: every question is cancelled (story 14).
    Refuse,
}

/// The askpass of the running Ramal: the program git runs, the socket it
/// talks to and the actions that may ask. Clones share the actions.
#[derive(Clone)]
pub struct Askpass {
    program: PathBuf,
    socket: String,
    entries: Arc<Mutex<HashMap<String, Entry>>>,
    seed: RandomState,
    count: Arc<AtomicU64>,
}

impl std::fmt::Debug for Askpass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Askpass")
            .field("program", &self.program)
            .field("socket", &self.socket)
            .finish_non_exhaustive()
    }
}

impl Askpass {
    /// `program` is Ramal's executable; `socket` the name the instance
    /// listens on.
    pub fn new(program: PathBuf, socket: String) -> Self {
        Self {
            program,
            socket,
            entries: Arc::default(),
            seed: RandomState::new(),
            count: Arc::default(),
        }
    }

    /// A ticket whose questions go to `on`.
    pub fn ask(&self, on: OnQuestion) -> Ticket {
        self.register(Entry::Ask(on))
    }

    /// A ticket whose questions are all cancelled, for the periodic fetch.
    pub fn refuse(&self) -> Ticket {
        self.register(Entry::Refuse)
    }

    /// Answers a question that arrived on the socket; blocks until the
    /// user does. An unknown token, or a ticket already gone, cancels.
    pub fn answer(&self, token: &str, prompt: String) -> Option<String> {
        let on = match self.lock().get(token)? {
            Entry::Ask(on) => on.clone(),
            Entry::Refuse => return None,
        };
        let (question, rx) = Question::new(prompt);
        on(question);
        rx.recv().ok().flatten()
    }

    fn register(&self, entry: Entry) -> Ticket {
        let token = self.token();
        self.lock().insert(token.clone(), entry);
        Ticket {
            token,
            askpass: self.clone(),
        }
    }

    /// 128 bits that no other process can guess: the hasher's random keys
    /// over a counter, the process and the time.
    fn token(&self) -> String {
        let n = self.count.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let part = |salt: u64| {
            let mut h = self.seed.build_hasher();
            h.write_u64(salt);
            h.write_u64(n);
            h.write_u32(std::process::id());
            h.write_u128(nanos);
            h.finish()
        };
        format!("{:016x}{:016x}", part(1), part(2))
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Entry>> {
        self.entries.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The right of one action to ask. Dropped when the action ends: later
/// questions with its token are cancelled.
pub struct Ticket {
    token: String,
    askpass: Askpass,
}

impl Ticket {
    pub fn token(&self) -> &str {
        &self.token
    }

    /// The program git runs and the variables that lead its questions to
    /// this ticket.
    pub fn program(&self) -> AskpassProgram {
        AskpassProgram {
            program: self.askpass.program.clone(),
            vars: vec![
                (TOKEN_VAR.into(), self.token.clone()),
                (SOCKET_VAR.into(), self.askpass.socket.clone()),
            ],
        }
    }
}

impl Drop for Ticket {
    fn drop(&mut self) {
        self.askpass.lock().remove(&self.token);
    }
}

/// A question on the socket.
#[derive(Serialize, Deserialize)]
pub(crate) struct Request {
    pub askpass: RequestBody,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct RequestBody {
    pub token: String,
    pub prompt: String,
}

/// Whether this process was started as an askpass: by git or ssh (with
/// [`TOKEN_VAR`] set), or as `ramal --askpass`. `args` are the arguments
/// after the program.
pub fn is_askpass(args: &[std::ffi::OsString]) -> bool {
    args.first().is_some_and(|a| a == FLAG) || std::env::var_os(TOKEN_VAR).is_some()
}

/// The askpass mode: sends the question to the running Ramal and prints
/// its answer. Returns the exit code: 0 with an answer, 1 when cancelled
/// or when there is no Ramal to ask.
pub fn run(args: &[std::ffi::OsString]) -> i32 {
    let args = match args.first() {
        Some(a) if a == FLAG => &args[1..],
        _ => args,
    };
    let prompt = args
        .iter()
        .map(|a| a.to_string_lossy())
        .collect::<Vec<_>>()
        .join(" ");
    let (Ok(token), Ok(socket)) = (std::env::var(TOKEN_VAR), std::env::var(SOCKET_VAR)) else {
        return 1;
    };
    match request(&socket, &token, &prompt) {
        Ok(Some(answer)) => {
            let mut out = io::stdout().lock();
            if writeln!(out, "{answer}").and_then(|()| out.flush()).is_ok() {
                0
            } else {
                1
            }
        }
        _ => 1,
    }
}

/// Asks the Ramal that listens on `socket`; `None` if the user cancelled.
pub fn request(socket: &str, token: &str, prompt: &str) -> io::Result<Option<String>> {
    let mut conn = BufReader::new(Stream::connect(crate::instance::socket_name(socket)?)?);
    let request = Request {
        askpass: RequestBody {
            token: token.into(),
            prompt: prompt.into(),
        },
    };
    let mut line = serde_json::to_string(&request).map_err(io::Error::other)?;
    line.push('\n');
    conn.get_mut().write_all(line.as_bytes())?;
    let mut answer = String::new();
    conn.read_line(&mut answer)?;
    serde_json::from_str(&answer).map_err(io::Error::other)
}
