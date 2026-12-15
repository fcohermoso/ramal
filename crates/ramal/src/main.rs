//! Ramal binary: `ramal [path…]` opens the repos at those paths, with the
//! tabs of the last session (PRD stories 3, 4 and 9). When Ramal is already
//! running, the paths go to its window and this process ends.

// Without a console window. Debug builds keep it, for the panics.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use ramal_core::instance::{self, Instance};

fn main() {
    let paths: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .map(|p| std::path::absolute(&p).unwrap_or(p))
        .collect();
    let (tx, rx) = async_channel::unbounded();
    match instance::acquire(&instance::default_name(), &paths) {
        Ok(Instance::Secondary) => return,
        Ok(Instance::Primary(primary)) => {
            primary.serve(move |paths| {
                let _ = tx.send_blocking(paths);
            });
        }
        // Without the socket Ramal still works, one window per launch.
        Err(_) => {}
    }
    ramal_ui::run(paths, rx);
}
