//! Ramal's askpass (PRD 01, "Credenciales"): what each question is, and
//! how it travels over the single-instance socket to the action that
//! holds its token.

use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use ramal_core::askpass::{Askpass, Prompt, Question, request};
use ramal_core::instance::{Instance, acquire};

fn unique_name(test: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .subsec_nanos();
    format!("ramal-test-askpass-{test}-{}-{nanos}", std::process::id())
}

/// A Ramal listening on a socket of its own, with its askpass.
fn listening(test: &str) -> (String, Askpass) {
    let name = unique_name(test);
    let Instance::Primary(primary) = acquire(&name, &[]).unwrap() else {
        panic!("the first one listens");
    };
    let askpass = Askpass::new(PathBuf::from("ramal"), name.clone());
    let (tx, _rx) = mpsc::channel();
    primary.serve_with(move |p| drop(tx.send(p)), Some(askpass.clone()));
    (name, askpass)
}

#[test]
fn the_questions_of_git_and_ssh_are_told_apart() {
    assert_eq!(
        Prompt::parse("Username for 'https://github.com': "),
        Prompt::Username {
            url: "https://github.com".into()
        }
    );
    let password = Prompt::parse("Password for 'https://me@github.com': ");
    assert_eq!(
        password,
        Prompt::Password {
            url: "https://me@github.com".into()
        }
    );
    assert!(password.is_secret());
    let passphrase = Prompt::parse("Enter passphrase for key '/c/Users/me/.ssh/id_ecdsa': ");
    assert_eq!(
        passphrase,
        Prompt::Passphrase {
            key: "/c/Users/me/.ssh/id_ecdsa".into()
        }
    );
    assert!(passphrase.is_secret());

    let host = "The authenticity of host 'github.com (140.82.121.4)' can't be established.\n\
                ED25519 key fingerprint is SHA256:+DiY3wvvV6TuJJhbpZisF/zLDA0zPMSvHdkr4UvCOqU.\n\
                This key is not known by any other names.\n\
                Are you sure you want to continue connecting (yes/no/[fingerprint])? ";
    match Prompt::parse(host) {
        Prompt::HostKey {
            host, fingerprint, ..
        } => {
            assert_eq!(host.as_deref(), Some("github.com (140.82.121.4)"));
            assert_eq!(
                fingerprint.as_deref(),
                Some("ED25519 SHA256:+DiY3wvvV6TuJJhbpZisF/zLDA0zPMSvHdkr4UvCOqU")
            );
        }
        other => panic!("{other:?}"),
    }
    assert!(!Prompt::parse(host).is_secret());

    // Anything else as is, hidden if it asks for a secret.
    assert_eq!(
        Prompt::parse("me@host's password: "),
        Prompt::Other {
            text: "me@host's password:".into(),
            secret: true
        }
    );
    assert_eq!(
        Prompt::parse("Which branch? "),
        Prompt::Other {
            text: "Which branch?".into(),
            secret: false
        }
    );
    assert!(!Prompt::parse("Spinning up").is_secret());
}

#[test]
fn a_question_reaches_the_action_of_its_token_and_its_answer_comes_back() {
    let (name, askpass) = listening("answer");
    let ticket = askpass.ask(Arc::new(|q: Question| match q.kind() {
        Prompt::Password { .. } => q.answer("s3cret".into()),
        _ => q.cancel(),
    }));
    assert_eq!(
        request(&name, ticket.token(), "Password for 'https://h': ").unwrap(),
        Some("s3cret".into())
    );
    // Cancelled.
    assert_eq!(
        request(&name, ticket.token(), "Username for 'https://h': ").unwrap(),
        None
    );
    // A token nobody gave, or one whose action ended, is refused.
    assert_eq!(
        request(&name, "forged", "Password for 'x': ").unwrap(),
        None
    );
    let token = ticket.token().to_string();
    drop(ticket);
    assert_eq!(request(&name, &token, "Password for 'x': ").unwrap(), None);
}

#[test]
fn the_periodic_fetch_is_refused_every_question() {
    let (name, askpass) = listening("refuse");
    let ticket = askpass.refuse();
    assert_eq!(
        request(&name, ticket.token(), "Password for 'https://h': ").unwrap(),
        None
    );
}

#[test]
fn each_action_has_a_token_of_its_own() {
    let askpass = Askpass::new(PathBuf::from("ramal"), "x".into());
    let (a, b) = (askpass.refuse(), askpass.refuse());
    assert_ne!(a.token(), b.token());
    assert_eq!(a.token().len(), 32);
    let program = a.program();
    assert_eq!(program.program, PathBuf::from("ramal"));
    assert!(
        program
            .vars
            .contains(&("RAMAL_ASKPASS_TOKEN".into(), a.token().into()))
    );
    assert!(
        program
            .vars
            .contains(&("RAMAL_ASKPASS_SOCKET".into(), "x".into()))
    );
}

#[test]
fn a_question_waiting_for_the_user_keeps_nobody_else_waiting() {
    let (name, askpass) = listening("wait");
    let (tx, rx) = mpsc::channel::<Question>();
    let tx = std::sync::Mutex::new(tx);
    let ticket = askpass.ask(Arc::new(move |q| drop(tx.lock().unwrap().send(q))));
    let token = ticket.token().to_string();
    let socket = name.clone();
    let asking = std::thread::spawn(move || request(&socket, &token, "Password for 'x': "));
    let waiting = rx.recv_timeout(Duration::from_secs(10)).unwrap();

    // Meanwhile another Ramal hands its paths over.
    assert!(matches!(
        acquire(&name, &[PathBuf::from("/repo")]).unwrap(),
        Instance::Secondary
    ));
    waiting.answer("late".into());
    assert_eq!(asking.join().unwrap().unwrap(), Some("late".into()));
}

mod queue {
    //! The action queue gives each action a token of its own, and the
    //! periodic fetch one that refuses every question.

    use std::path::PathBuf;
    use std::sync::mpsc;
    use std::time::Duration;

    use ramal_core::ActionQueue;
    use ramal_core::askpass::Askpass;
    use ramal_git::{Action, Repo};
    use ramal_test_support::TestRepo;

    /// A repo whose `origin` writes the environment it gets to `env.txt`.
    fn spied() -> (TestRepo, TestRepo) {
        let mut up = TestRepo::new();
        up.commit("up");
        let mut t = TestRepo::new();
        t.commit("first");
        t.git(&["remote", "add", "origin", up.path().to_str().unwrap()]);
        let out = t
            .path()
            .join("env.txt")
            .to_string_lossy()
            .replace('\\', "/");
        t.git(&[
            "config",
            "remote.origin.uploadpack",
            &format!("env > '{out}'; git-upload-pack"),
        ]);
        (t, up)
    }

    fn var(t: &TestRepo, key: &str) -> Option<String> {
        std::fs::read_to_string(t.path().join("env.txt"))
            .unwrap()
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{key}=")).map(str::to_string))
    }

    fn fetch() -> Vec<Action> {
        vec![Action::Fetch {
            remote: "origin".into(),
            prune: false,
            prune_tags: false,
        }]
    }

    #[test]
    fn each_write_asks_with_its_own_token_and_the_periodic_fetch_never_asks() {
        let (t, _up) = spied();
        let askpass = Askpass::new(PathBuf::from("ramal-askpass-test"), "sock".into());
        let mut q = ActionQueue::new(Repo::open(t.git_exe(), t.path()).unwrap());
        q.ask_with(Some(askpass.clone()), Some("77".into()), |q| q.cancel());
        let (tx, rx) = mpsc::channel();

        let done = tx.clone();
        q.start_tracked(fetch(), |_| {}, move |r| done.send(r).unwrap())
            .unwrap();
        rx.recv_timeout(Duration::from_secs(30)).unwrap().unwrap();
        let first = var(&t, "RAMAL_ASKPASS_TOKEN").unwrap();
        assert_eq!(var(&t, "RAMAL_ASKPASS_SOCKET").as_deref(), Some("sock"));
        assert_eq!(var(&t, "GCM_MODAL_PARENTHWND").as_deref(), Some("77"));
        // Unless the environment of the tests has its own (CI runners do).
        if std::env::var_os("GCM_INTERACTIVE").is_none() {
            assert_eq!(var(&t, "GCM_INTERACTIVE"), None);
        }
        // The action is over: its token no longer asks.
        assert_eq!(askpass.answer(&first, "Password for 'x': ".into()), None);

        let done = tx.clone();
        q.start_background(fetch(), move |r| done.send(r).unwrap())
            .unwrap();
        rx.recv_timeout(Duration::from_secs(30)).unwrap().unwrap();
        let second = var(&t, "RAMAL_ASKPASS_TOKEN").unwrap();
        assert_ne!(first, second);
        assert_eq!(var(&t, "GCM_INTERACTIVE").as_deref(), Some("never"));
        assert_eq!(var(&t, "SSH_ASKPASS_REQUIRE").as_deref(), Some("force"));
        assert_eq!(
            var(&t, "GIT_ASKPASS").as_deref(),
            Some("ramal-askpass-test")
        );
    }
}
