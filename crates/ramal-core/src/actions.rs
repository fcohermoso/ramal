//! The action queue of a repo (PRD stories 39 and 40, #13): writes run one
//! at a time on a background thread. While one runs, another is refused
//! and the watcher is muted; whoever started it refreshes once at the end.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ramal_git::{Action, ActionError, Repo};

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

pub struct ActionQueue {
    repo: Repo,
    busy: Arc<AtomicBool>,
    muter: Option<Muter>,
}

impl ActionQueue {
    pub fn new(repo: Repo) -> Self {
        Self {
            repo,
            busy: Arc::default(),
            muter: None,
        }
    }

    /// Mutes this watcher while an action runs.
    pub fn mute(&mut self, muter: Muter) {
        self.muter = Some(muter);
    }

    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::Acquire)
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
        if self
            .busy
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(Busy);
        }
        let repo = self.repo.clone();
        let busy = self.busy.clone();
        let muter = self.muter.clone();
        if let Some(m) = &muter {
            m.mute();
        }
        std::thread::Builder::new()
            .name("ramal-action".into())
            .spawn(move || {
                let mut result = Ok(String::new());
                for action in &actions {
                    result = repo.run_action(action);
                    if result.is_err() {
                        break;
                    }
                }
                if let Some(m) = &muter {
                    m.unmute();
                }
                busy.store(false, Ordering::Release);
                done(result);
            })
            .map_err(|_| {
                self.busy.store(false, Ordering::Release);
                Busy
            })?;
        Ok(())
    }
}
