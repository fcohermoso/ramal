//! Ramal binary: `ramal [path…]` opens the repos at those paths, with the
//! tabs of the last session (PRD stories 3, 4 and 9). When Ramal is already
//! running, the paths go to its window and this process ends.
//!
//! Started by git or ssh as their askpass, or as `ramal --askpass
//! <question>`, it opens no window: it asks the running Ramal and prints
//! the answer (PRD 01, "Credenciales"). As `ramal --rebase-todo …`, git's
//! editor, it copies a list or a message over the file git gives (PRD 02,
//! "Operación en curso").

// Without a console window. Debug builds keep it, for the panics.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::ffi::OsString;
use std::path::PathBuf;

use ramal_core::askpass::{self, Askpass};
use ramal_core::instance::{self, Instance};
use ramal_core::rebase_todo;

#[cfg(windows)]
mod diag;

fn main() {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    #[cfg(windows)]
    if let [flag, report] = args.as_slice() {
        if flag == diag::FLAG {
            std::process::exit(diag::run(std::path::Path::new(report)));
        }
        if flag == diag::CHILD {
            std::process::exit(diag::run_child(std::path::Path::new(report)));
        }
    }
    if askpass::is_askpass(&args) {
        std::process::exit(askpass::run(&args));
    }
    if rebase_todo::is_rebase_todo(&args) {
        std::process::exit(rebase_todo::run(&args));
    }
    let paths: Vec<PathBuf> = args
        .into_iter()
        .map(PathBuf::from)
        .map(|p| std::path::absolute(&p).unwrap_or(p))
        .collect();
    let (tx, rx) = async_channel::unbounded();
    let name = instance::default_name();
    let mut asker = None;
    match instance::acquire(&name, &paths) {
        Ok(Instance::Secondary) => return,
        Ok(Instance::Primary(primary)) => {
            // Without its own path, git could not run the askpass.
            asker = std::env::current_exe()
                .ok()
                .map(|exe| Askpass::new(exe, name.clone()));
            primary.serve_with(
                move |paths| {
                    let _ = tx.send_blocking(paths);
                },
                asker.clone(),
            );
        }
        // Without the socket Ramal still works, one window per launch, and
        // git asks with GCM's window or not at all.
        Err(_) => {}
    }
    ramal_ui::run(paths, rx, asker);
}
