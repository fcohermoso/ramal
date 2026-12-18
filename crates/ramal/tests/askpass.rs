//! `ramal` as git's askpass (PRD 01, "Credenciales"; "Decisiones de
//! tests"): a fake git runs it as git and ssh do, with the question as its
//! only argument, and a test instance answers over the socket. Real git
//! does the same with `git credential fill`. Cancelling exits with a code
//! other than 0.

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};

use ramal_core::askpass::{Askpass, Prompt, Question, Ticket};
use ramal_core::instance::{Instance, acquire};

fn ramal() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_ramal"))
}

/// A test instance on a socket of its own, which answers each question as
/// `answer` says and notes it.
fn instance(
    test: &str,
    answer: fn(&Prompt) -> Option<String>,
) -> (Askpass, Ticket, Arc<Mutex<Vec<String>>>) {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .subsec_nanos();
    let name = format!("ramal-test-bin-{test}-{}-{nanos}", std::process::id());
    let Instance::Primary(primary) = acquire(&name, &[]).unwrap() else {
        panic!("the test instance listens");
    };
    let askpass = Askpass::new(ramal().to_path_buf(), name);
    primary.serve_with(|_| {}, Some(askpass.clone()));
    let asked = Arc::new(Mutex::new(Vec::new()));
    let noted = asked.clone();
    let ticket = askpass.ask(Arc::new(move |q: Question| {
        noted.lock().unwrap().push(q.prompt.clone());
        match answer(&q.kind()) {
            Some(a) => q.answer(a),
            None => q.cancel(),
        }
    }));
    (askpass, ticket, asked)
}

/// What git and ssh do: run the askpass with the question as its only
/// argument, no stdin, and read the answer from its stdout.
fn fake_git(program: &Path, args: &[&str], ticket: &Ticket) -> Output {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in ticket.program().vars {
        cmd.env(k, v);
    }
    cmd.output().unwrap()
}

fn passwords(p: &Prompt) -> Option<String> {
    match p {
        Prompt::Username { .. } => Some("alice".into()),
        Prompt::Password { .. } | Prompt::Passphrase { .. } => Some("s3cret".into()),
        _ => None,
    }
}

#[test]
fn the_askpass_prints_the_answer_of_the_running_ramal() {
    let (_askpass, ticket, asked) = instance("answer", passwords);
    let prompt = "Enter passphrase for key '/home/me/.ssh/id_ecdsa': ";
    let out = fake_git(ramal(), &[prompt], &ticket);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "s3cret\n");
    assert_eq!(*asked.lock().unwrap(), [prompt]);

    // Also as `ramal --askpass <question>`.
    let out = fake_git(
        ramal(),
        &["--askpass", "Username for 'https://h': "],
        &ticket,
    );
    assert!(out.status.success(), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "alice\n");
}

#[test]
fn cancelling_exits_with_an_error_and_prints_nothing() {
    let (_askpass, ticket, _) = instance("cancel", |_| None);
    let out = fake_git(ramal(), &["Password for 'https://h': "], &ticket);
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());

    // A token whose action has ended.
    let (_askpass, ticket, _) = instance("ended", passwords);
    let mut vars = ticket.program().vars;
    drop(ticket);
    let mut cmd = Command::new(ramal());
    cmd.arg("Password for 'https://h': ").stdin(Stdio::null());
    for (k, v) in vars.drain(..) {
        cmd.env(k, v);
    }
    let out = cmd.output().unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
}

#[test]
fn without_a_ramal_to_ask_it_cancels() {
    let out = Command::new(ramal())
        .args(["--askpass", "Password for 'https://h': "])
        .env("RAMAL_ASKPASS_TOKEN", "t")
        .env("RAMAL_ASKPASS_SOCKET", "ramal-test-nobody-listens")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
}

/// Real git asking for HTTPS credentials, with no helper.
fn credential_fill(ticket: &Ticket) -> Output {
    let mut cmd = Command::new("git");
    cmd.args(["-c", "credential.helper=", "credential", "fill"])
        .env("GIT_ASKPASS", ramal())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in ticket.program().vars {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"protocol=https\nhost=example.com\n\n")
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn real_git_gets_its_credentials_through_the_socket() {
    let (_askpass, ticket, asked) = instance("git", passwords);
    let out = credential_fill(&ticket);
    assert!(out.status.success(), "{out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("username=alice\n"), "{stdout}");
    assert!(stdout.contains("password=s3cret\n"), "{stdout}");
    assert_eq!(
        *asked.lock().unwrap(),
        [
            "Username for 'https://example.com': ",
            "Password for 'https://alice@example.com': "
        ]
    );

    // Cancelled, git gives up without a terminal.
    let (_askpass, ticket, _) = instance("git-cancel", |_| None);
    let out = credential_fill(&ticket);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("terminal prompts disabled"), "{stderr}");
}
