//! Ramal binary: `ramal [path]` opens the repo that contains `path` (the
//! current folder by default; PRD story 3).

use std::path::PathBuf;

fn main() {
    let path = std::env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from("."), PathBuf::from);
    ramal_ui::run(&path);
}
