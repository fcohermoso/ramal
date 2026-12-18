//! The action queue of a repo (PRD stories 39 and 40, #13; PRD 01, "Vía de
//! red"): writes run one at a time on a background thread. While one
//! runs, another is refused and the watcher is muted; whoever started it
//! refreshes once at the end, also after a failure or Cancel.
//!
//! The *fetch periódico* (PRD 01, stories 12 and 13) runs on the same queue
//! but yields: a write started while it runs cancels it and starts as soon
//! as it has stopped, and it is refused while anything else runs.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use ramal_git::{Action, ActionError, CancelToken, Progress, Prompting, Repo};

use crate::askpass::{Askpass, OnQuestion, Question, Ticket};
use crate::watch::Muter;

/// Another action is still running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Busy;

impl std::fmt::Display for Busy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("another action is running in this repo")
    }
}

impl std::error::Error for Busy {}

/// What a running write reports before it ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionEvent {
    /// The action at this index of the sequence starts.
    Started(usize),
    /// An update of the progress of a network action.
    Progress(Progress),
}

/// Who holds the queue.
#[derive(Debug, Default)]
struct Slot {
    /// A write of the user runs, or waits for a periodic fetch to stop.
    foreground: bool,
    /// The periodic fetch that runs, until its thread ends.
    background: Option<CancelToken>,
}

#[derive(Debug, Default)]
struct Shared {
    slot: Mutex<Slot>,
    /// Told when the periodic fetch ends.
    freed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub struct ActionQueue {
    repo: Repo,
    shared: Arc<Shared>,
    muter: Option<Muter>,
    credentials: Option<Credentials>,
}

/// Where the questions of git go (PRD 01, "Credenciales").
struct Credentials {
    askpass: Option<Askpass>,
    on_question: OnQuestion,
    parent_window: Option<String>,
}

impl ActionQueue {
    pub fn new(repo: Repo) -> Self {
        Self {
            repo,
            shared: Arc::default(),
            muter: None,
            credentials: None,
        }
    }

    /// Mutes this watcher while an action runs.
    pub fn mute(&mut self, muter: Muter) {
        self.muter = Some(muter);
    }

    /// Sends the questions git asks during the network actions of this
    /// queue to `on_question`, through `askpass` when there is one; GCM puts
    /// its dialog over `parent_window` (an HWND, Windows).
    pub fn ask_with(
        &mut self,
        askpass: Option<Askpass>,
        parent_window: Option<String>,
        on_question: impl Fn(Question) + Send + Sync + 'static,
    ) {
        self.credentials = Some(Credentials {
            askpass,
            on_question: Arc::new(on_question),
            parent_window,
        });
    }

    /// How the actions about to start may ask, and the ticket that lets
    /// them while it lives. The periodic fetch never asks (story 14).
    fn prompting(&self, interactive: bool) -> (Prompting, Option<Ticket>) {
        let Some(c) = &self.credentials else {
            let prompting = Prompting {
                interactive,
                ..Prompting::default()
            };
            return (prompting, None);
        };
        let ticket = c.askpass.as_ref().map(|a| {
            if interactive {
                a.ask(c.on_question.clone())
            } else {
                a.refuse()
            }
        });
        let prompting = Prompting {
            askpass: ticket.as_ref().map(Ticket::program),
            parent_window: c.parent_window.clone(),
            interactive,
        };
        (prompting, ticket)
    }

    /// Whether a write or a periodic fetch runs.
    pub fn is_busy(&self) -> bool {
        let s = self.shared.lock();
        s.foreground || s.background.is_some()
    }

    /// Runs `action` on a background thread and calls `done` with what git
    /// said. Refused while another action runs.
    pub fn start(
        &self,
        action: Action,
        done: impl FnOnce(Result<String, ActionError>) + Send + 'static,
    ) -> Result<(), Busy> {
        self.start_all(vec![action], done)
    }

    /// Runs `actions` one after another as a single write, stopping at the
    /// first that fails; `done` gets that failure, or the last output.
    pub fn start_all(
        &self,
        actions: Vec<Action>,
        done: impl FnOnce(Result<String, ActionError>) + Send + 'static,
    ) -> Result<(), Busy> {
        self.start_tracked(actions, |_| {}, done).map(|_| ())
    }

    /// Like [`Self::start_all`], with `events` told when each action starts
    /// and how network actions progress. The token returned cancels the
    /// network action that runs and the ones that have not started; local
    /// actions are not cancelled half-way. `done` is always called.
    ///
    /// A periodic fetch that runs is cancelled, and these actions start as
    /// soon as it has stopped (PRD 01, story 13).
    pub fn start_tracked(
        &self,
        actions: Vec<Action>,
        mut events: impl FnMut(ActionEvent) + Send + 'static,
        done: impl FnOnce(Result<String, ActionError>) + Send + 'static,
    ) -> Result<CancelToken, Busy> {
        {
            let mut s = self.shared.lock();
            if s.foreground {
                return Err(Busy);
            }
            s.foreground = true;
            if let Some(periodic) = &s.background {
                periodic.cancel();
            }
        }
        let repo = self.repo.clone();
        let shared = self.shared.clone();
        let muter = self.muter.clone();
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let (prompting, ticket) = self.prompting(true);
        std::thread::Builder::new()
            .name("ramal-action".into())
            .spawn(move || {
                {
                    let mut s = shared.lock();
                    while s.background.is_some() {
                        s = shared.freed.wait(s).unwrap_or_else(|e| e.into_inner());
                    }
                }
                let result = run_muted(
                    &repo,
                    muter.as_ref(),
                    &actions,
                    &cancel,
                    &prompting,
                    &mut events,
                );
                drop(ticket);
                shared.lock().foreground = false;
                done(result);
            })
            .map_err(|_| {
                self.shared.lock().foreground = false;
                Busy
            })?;
        Ok(token)
    }

    /// Runs a periodic fetch: `actions` without events, refused while
    /// anything else runs (the cycle is skipped), and cancelled by any
    /// write started meanwhile. `done` is always called.
    pub fn start_background(
        &self,
        actions: Vec<Action>,
        done: impl FnOnce(Result<String, ActionError>) + Send + 'static,
    ) -> Result<CancelToken, Busy> {
        let cancel = CancelToken::new();
        {
            let mut s = self.shared.lock();
            if s.foreground || s.background.is_some() {
                return Err(Busy);
            }
            s.background = Some(cancel.clone());
        }
        let repo = self.repo.clone();
        let shared = self.shared.clone();
        let muter = self.muter.clone();
        let token = cancel.clone();
        let (prompting, ticket) = self.prompting(false);
        std::thread::Builder::new()
            .name("ramal-periodic-fetch".into())
            .spawn(move || {
                let result = run_muted(
                    &repo,
                    muter.as_ref(),
                    &actions,
                    &cancel,
                    &prompting,
                    &mut |_| {},
                );
                drop(ticket);
                shared.lock().background = None;
                shared.freed.notify_all();
                done(result);
            })
            .map_err(|_| {
                self.shared.lock().background = None;
                Busy
            })?;
        Ok(token)
    }
}

/// Runs `actions` in order with the watcher muted, stopping at the first
/// that fails or at Cancel.
fn run_muted(
    repo: &Repo,
    muter: Option<&Muter>,
    actions: &[Action],
    cancel: &CancelToken,
    prompting: &Prompting,
    events: &mut dyn FnMut(ActionEvent),
) -> Result<String, ActionError> {
    if let Some(m) = muter {
        m.mute();
    }
    let mut result = Ok(String::new());
    for (i, action) in actions.iter().enumerate() {
        if cancel.is_cancelled() {
            result = Err(ActionError {
                command: action.command_line(),
                output: String::new(),
                cancelled: true,
            });
            break;
        }
        events(ActionEvent::Started(i));
        result = if action.network().is_some() {
            repo.run_network_action_with(action, cancel, prompting, |p| {
                events(ActionEvent::Progress(p.clone()))
            })
        } else {
            repo.run_action(action)
        };
        if result.is_err() {
            break;
        }
    }
    if let Some(m) = muter {
        m.unmute();
    }
    result
}
