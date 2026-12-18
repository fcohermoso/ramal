//! Network actions (PRD 01, "Vía de red"): git runs with its whole process
//! tree in a Job Object (Windows) or in a process group of its own (Unix),
//! so that cancelling stops every child, and its progress is read from
//! stderr while it runs. `process-wrap` keeps the `unsafe` on its side.

use std::io::Read;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use process_wrap::std::{ChildWrapper, CommandWrap, KillOnDrop};

use crate::{
    Action, ActionError, Progress, ProgressEvent, ProgressParser, Prompting, Repo, UserAskpass,
    prompting_env,
};

/// How often the runner looks at the process while stderr is quiet.
const POLL: Duration = Duration::from_millis(50);

/// On Unix, how long git gets after `SIGTERM` to remove its `.lock` files
/// before the group gets `SIGKILL`.
#[cfg(unix)]
const GRACE: Duration = Duration::from_millis(1500);

/// Stops a network action from another thread. Clones share the action.
#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<Mutex<CancelState>>);

#[derive(Debug, Default)]
struct CancelState {
    /// When Cancel was pressed.
    at: Option<Instant>,
    /// The process tree that runs, if any.
    child: Option<Box<dyn ChildWrapper>>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stops the action: at once in Windows (the job is terminated), with
    /// `SIGTERM` and then `SIGKILL` in Unix. What has not started yet does
    /// not start.
    pub fn cancel(&self) {
        let mut s = self.lock();
        if s.at.is_some() {
            return;
        }
        s.at = Some(Instant::now());
        if let Some(child) = &mut s.child {
            stop(child.as_mut());
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.lock().at.is_some()
    }

    fn lock(&self) -> MutexGuard<'_, CancelState> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[cfg(windows)]
fn stop(child: &mut dyn ChildWrapper) {
    let _ = child.start_kill();
}

#[cfg(unix)]
fn stop(child: &mut dyn ChildWrapper) {
    const SIGTERM: i32 = 15;
    let _ = child.signal(SIGTERM);
}

/// The last resort, once the grace period is over.
#[cfg(unix)]
fn escalate(s: &mut CancelState) {
    if let (Some(at), Some(child)) = (s.at, &mut s.child)
        && at.elapsed() >= GRACE
    {
        let _ = child.start_kill();
    }
}

#[cfg(windows)]
fn escalate(_: &mut CancelState) {}

/// Starts `cmd` with its process tree tied to the child returned.
fn spawn_tree(cmd: Command) -> std::io::Result<Box<dyn ChildWrapper>> {
    let mut w = CommandWrap::from(cmd);
    #[cfg(windows)]
    {
        use process_wrap::std::{CreationFlags, JobObject};
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        // Without the wrapper the job would overwrite the flags of the
        // command, and git would open a console.
        w.wrap(CreationFlags(CREATE_NO_WINDOW)).wrap(JobObject);
    }
    #[cfg(unix)]
    w.wrap(process_wrap::std::ProcessGroup::leader());
    w.wrap(KillOnDrop);
    w.spawn()
}

impl Repo {
    /// Runs a network action to completion, calling `on` with each update
    /// of its progress. `cancel` stops it; the error then says so.
    pub fn run_network_action(
        &self,
        action: &Action,
        cancel: &CancelToken,
        on: impl FnMut(&Progress),
    ) -> Result<String, ActionError> {
        self.run_network_action_with(action, cancel, &Prompting::default(), on)
    }

    /// Like [`Self::run_network_action`], with `prompting` saying how git may
    /// ask for credentials (PRD 01, "Credenciales").
    pub fn run_network_action_with(
        &self,
        action: &Action,
        cancel: &CancelToken,
        prompting: &Prompting,
        mut on: impl FnMut(&Progress),
    ) -> Result<String, ActionError> {
        let fail = |output: String, cancelled: bool| ActionError {
            command: action.command_line(),
            output,
            cancelled,
        };
        let mut cmd = self.git().command(Some(self.root()));
        // Automatic maintenance stays in the job, where Cancel reaches it.
        cmd.args([
            "-c",
            "maintenance.autoDetach=false",
            "-c",
            "gc.autoDetach=false",
        ]);
        cmd.args(action.run_args());
        // Wide enough that git never splits a progress line.
        cmd.env("COLUMNS", "1000");
        for (k, v) in self.prompting_env(prompting) {
            cmd.env(k, v);
        }
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

        let (stdout, stderr) = {
            let mut s = cancel.lock();
            if s.at.is_some() {
                return Err(fail(String::new(), true));
            }
            let mut child = spawn_tree(cmd).map_err(|e| fail(e.to_string(), false))?;
            let pipes = (child.stdout().take(), child.stderr().take());
            s.child = Some(child);
            pipes
        };
        let stdout = std::thread::spawn(move || {
            let mut out = Vec::new();
            if let Some(mut p) = stdout {
                let _ = p.read_to_end(&mut out);
            }
            out
        });
        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        if let Some(mut p) = stderr {
            std::thread::spawn(move || {
                let mut buf = [0u8; 4096];
                while let Ok(n) = p.read(&mut buf) {
                    if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
            });
        }

        let mut parser = ProgressParser::new();
        let mut lines = Vec::new();
        let mut handle = |events: Vec<ProgressEvent>, lines: &mut Vec<String>| {
            for e in events {
                match e {
                    ProgressEvent::Progress(p) => on(&p),
                    ProgressEvent::Line(l) => lines.push(l),
                }
            }
        };
        loop {
            match rx.recv_timeout(POLL) {
                Ok(bytes) => handle(parser.feed(&bytes), &mut lines),
                Err(RecvTimeoutError::Timeout) => escalate(&mut cancel.lock()),
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        handle(parser.finish(), &mut lines);
        let status = wait(cancel);
        let cancelled = cancel.is_cancelled();

        let mut text = String::from_utf8_lossy(&stdout.join().unwrap_or_default()).into_owned();
        for l in lines {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&l);
        }
        match status {
            Ok(s) if s.success() => Ok(text),
            _ if cancelled => Err(fail(text.trim_end().to_string(), true)),
            Ok(_) => Err(fail(text.trim_end().to_string(), false)),
            Err(e) => Err(fail(e.to_string(), false)),
        }
    }
}

/// Waits for the whole tree to end, without keeping Cancel waiting.
fn wait(cancel: &CancelToken) -> std::io::Result<ExitStatus> {
    loop {
        {
            let mut s = cancel.lock();
            let Some(child) = &mut s.child else {
                return Err(std::io::Error::other("no process"));
            };
            if let Some(status) = child.try_wait()? {
                s.child = None;
                return Ok(status);
            }
            escalate(&mut s);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

impl Repo {
    /// The variables of [`prompting_env`] for this repo, which reads
    /// `core.askPass` only when Ramal has an askpass to offer.
    fn prompting_env(&self, prompting: &Prompting) -> Vec<(String, std::ffi::OsString)> {
        let user = if prompting.askpass.is_some() && prompting.interactive {
            let mut cmd = self.git().command(Some(self.root()));
            cmd.args(["config", "--get", "core.askPass"]);
            let config = self
                .git()
                .run(cmd)
                .is_ok_and(|out| !out.stdout.trim_ascii().is_empty());
            UserAskpass::from_env(config)
        } else {
            UserAskpass::default()
        };
        prompting_env(prompting, &user)
    }
}
