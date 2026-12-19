//! `ramal --rebase-todo`: Ramal as the editor git runs (PRD 02, "Rebase y
//! Drop" and "Operación en curso"). Git adds the file to edit as the last
//! argument, and Ramal writes over it what it prepared before, so git
//! never waits for a person. It opens no window.
//!
//! - `ramal --rebase-todo <plan> <file>`: the list of a rebase
//!   (`GIT_SEQUENCE_EDITOR`), copied as it is.
//! - `ramal --rebase-todo --message <message> <file>`: the message of
//!   "Continue with another message…" (`GIT_EDITOR`). It is used once and
//!   removed: if git asks again in the same command (a `reword` or a
//!   squash further on, in a rebase started outside Ramal), the message
//!   git proposes stays, without its help lines.

use std::ffi::OsString;
use std::path::Path;

/// The flag that runs this mode.
pub const FLAG: &str = "--rebase-todo";
/// The flag of the message mode, after [`FLAG`].
pub const MESSAGE: &str = "--message";

/// Whether Ramal was started as git's editor.
pub fn is_rebase_todo(args: &[OsString]) -> bool {
    args.first().is_some_and(|a| a == FLAG)
}

/// Does what `args` (Ramal's arguments, without the program) ask and
/// returns the exit code: 0 when git may go on. Git stops the command on
/// any other code.
pub fn run(args: &[OsString]) -> i32 {
    match edit(args) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("ramal {FLAG}: {e}");
            1
        }
    }
}

fn edit(args: &[OsString]) -> Result<(), String> {
    let rest = args.get(1..).unwrap_or_default();
    match rest {
        [message, source, target] if message == MESSAGE => {
            let (source, target) = (Path::new(source), Path::new(target));
            if source.exists() {
                copy(source, target)?;
                std::fs::remove_file(source).map_err(|e| format!("{}: {e}", source.display()))
            } else {
                strip_help(target)
            }
        }
        [plan, target] => copy(Path::new(plan), Path::new(target)),
        _ => Err(format!(
            "usage: ramal {FLAG} [{MESSAGE}] <source> <file to edit>"
        )),
    }
}

fn copy(source: &Path, target: &Path) -> Result<(), String> {
    std::fs::copy(source, target)
        .map(|_| ())
        .map_err(|e| format!("{} → {}: {e}", source.display(), target.display()))
}

/// Takes git's help lines out of the message it proposes: the lines that
/// start with the comment character of the line that says "Please enter
/// the commit message" (git runs in English: `LC_ALL=C`). With
/// `commit.cleanup=whitespace` git would keep them.
fn strip_help(target: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(target).map_err(|e| format!("{}: {e}", target.display()))?;
    std::fs::write(target, without_help(&text)).map_err(|e| format!("{}: {e}", target.display()))
}

/// `text` without the lines that start with git's comment character, if
/// its help says which one it is; as it is otherwise.
pub fn without_help(text: &str) -> String {
    let comment = text
        .lines()
        .find(|l| l.contains("Please enter the commit message"))
        .and_then(|l| l.chars().next());
    match comment {
        Some(c) => text
            .lines()
            .filter(|l| !l.starts_with(c))
            .map(|l| format!("{l}\n"))
            .collect(),
        None => text.to_string(),
    }
}
