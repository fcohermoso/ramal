//! The classifier of network failures (PRD 01, "Errores de red"): one test
//! per row of the table, with stderr as git, curl and ssh print it under
//! `LC_ALL=C` (from docs/research/credenciales-sin-terminal.md and from
//! real runs).

use ramal_git::NetworkFailure::{self, *};

fn classify(stderr: &str) -> Option<NetworkFailure> {
    NetworkFailure::classify(stderr)
}

fn host(h: &str) -> Option<String> {
    Some(h.to_string())
}

#[test]
fn https_authentication_failed_or_missing_repository() {
    // No helper and no askpass, or an askpass that was cancelled.
    assert_eq!(
        classify(
            "fatal: could not read Username for 'http://127.0.0.1:8765': terminal prompts disabled\n"
        ),
        Some(Auth {
            host: host("127.0.0.1")
        })
    );
    // Credentials refused.
    assert_eq!(
        classify(
            "remote: Invalid username or password.\n\
             fatal: Authentication failed for 'https://github.com/a/b.git/'\n"
        ),
        Some(Auth {
            host: host("github.com")
        })
    );
    // GCM told not to ask (the periodic fetch).
    assert_eq!(
        classify(
            "fatal: Cannot prompt because user interactivity has been disabled.\n\
             fatal: could not read Username for 'https://github.com': terminal prompts disabled\n"
        ),
        Some(Auth {
            host: host("github.com")
        })
    );
    // A repository that does not exist, with valid credentials.
    assert_eq!(
        classify(
            "remote: Repository not found.\n\
             fatal: repository 'https://github.com/a/nope.git/' not found\n"
        ),
        Some(Auth {
            host: host("github.com")
        })
    );
    // The same over ssh.
    assert_eq!(
        classify(
            "ERROR: Repository not found.\n\
             fatal: Could not read from remote repository.\n\n\
             Please make sure you have the correct access rights\n\
             and the repository exists.\n"
        ),
        Some(Auth { host: None })
    );
}

#[test]
fn ssh_rejects_the_key() {
    assert_eq!(
        classify(
            "git@github.com: Permission denied (publickey).\n\
             fatal: Could not read from remote repository.\n\n\
             Please make sure you have the correct access rights\n\
             and the repository exists.\n"
        ),
        Some(SshKey {
            host: host("github.com")
        })
    );
    assert_eq!(
        classify(
            "Permission denied (publickey,password).\nfatal: Could not read from remote repository.\n"
        ),
        Some(SshKey { host: None })
    );
}

#[test]
fn a_changed_host_is_never_taken_for_another_failure() {
    let stderr = "\
@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@
@    WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!     @
@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@
IT IS POSSIBLE THAT SOMEONE IS DOING SOMETHING NASTY!
Someone could be eavesdropping on you right now (man-in-the-middle attack)!
It is also possible that a host key has just been changed.
The fingerprint for the ED25519 key sent by the remote host is
SHA256:+DiY3wvvV6TuJJhbpZisF/zLDA0zPMSvHdkr4UvCOqU.
Please contact your system administrator.
Add correct host key in /c/Users/u/.ssh/known_hosts to get rid of this message.
Offending ED25519 key in /c/Users/u/.ssh/known_hosts:3
Host key for github.com has changed and you have requested strict checking.
Host key verification failed.
fatal: Could not read from remote repository.
";
    assert_eq!(
        classify(stderr),
        Some(HostChanged {
            host: host("github.com")
        })
    );
    assert!(!NetworkFailure::needs_credentials(stderr));
}

#[test]
fn no_dns_or_no_connection() {
    for (stderr, h) in [
        (
            "fatal: unable to access 'https://nope.invalid/a.git/': Could not resolve host: nope.invalid\n",
            "nope.invalid",
        ),
        (
            "ssh: Could not resolve hostname nope.invalid: Name or service not known\n\
             fatal: Could not read from remote repository.\n",
            "nope.invalid",
        ),
        (
            "fatal: unable to access 'http://127.0.0.1:9/a.git/': Failed to connect to 127.0.0.1 port 9 after 2 ms: Couldn't connect to server\n",
            "127.0.0.1",
        ),
        (
            "ssh: connect to host example.org port 22: Connection refused\n\
             fatal: Could not read from remote repository.\n",
            "example.org",
        ),
    ] {
        assert_eq!(
            classify(stderr),
            Some(Offline { host: host(h) }),
            "{stderr}"
        );
    }
}

#[test]
fn an_invalid_certificate() {
    assert_eq!(
        classify(
            "fatal: unable to access 'https://self-signed.badssl.com/a.git/': SSL certificate problem: self-signed certificate\n"
        ),
        Some(Tls {
            host: host("self-signed.badssl.com")
        })
    );
    // Git for Windows with schannel.
    assert_eq!(
        classify(
            "fatal: unable to access 'https://host.local/a.git/': schannel: SEC_E_UNTRUSTED_ROOT (0x80090325) - The certificate chain was issued by an authority that is not trusted.\n"
        ),
        Some(Tls {
            host: host("host.local")
        })
    );
}

#[test]
fn a_push_that_is_not_a_fast_forward() {
    let stderr = "\
To /tmp/origin.git
 ! [rejected]        main -> main (fetch first)
error: failed to push some refs to '/tmp/origin.git'
hint: Updates were rejected because the remote contains work that you do not
hint: have locally.
";
    assert_eq!(classify(stderr), Some(NonFastForward));
    assert_eq!(
        classify(
            " ! [rejected]        main -> main (non-fast-forward)\nerror: failed to push some refs to 'x'\n"
        ),
        Some(NonFastForward)
    );
}

#[test]
fn a_stale_lease() {
    assert_eq!(
        classify(
            "To /tmp/origin.git\n ! [rejected]        main -> main (stale info)\nerror: failed to push some refs to '/tmp/origin.git'\n"
        ),
        Some(StaleLease)
    );
}

#[test]
fn a_hook_or_a_protected_branch_says_it_as_is() {
    let stderr = "\
remote: error: GH006: Protected branch update failed for refs/heads/main.
remote: error: Changes must be made through a pull request.
To https://github.com/a/b.git
 ! [remote rejected] main -> main (protected branch hook declined)
error: failed to push some refs to 'https://github.com/a/b.git'
";
    assert_eq!(
        classify(stderr),
        Some(RemoteRejected {
            lines: vec![
                "error: GH006: Protected branch update failed for refs/heads/main.".into(),
                "error: Changes must be made through a pull request.".into(),
            ]
        })
    );
    // Without anything said by the remote, the line of git.
    assert_eq!(
        classify(" ! [remote rejected] main -> main (pre-receive hook declined)\n"),
        Some(RemoteRejected {
            lines: vec!["! [remote rejected] main -> main (pre-receive hook declined)".into()]
        })
    );
}

#[test]
fn the_upstream_is_gone() {
    assert_eq!(
        classify("fatal: couldn't find remote ref refs/heads/topic\n"),
        Some(UpstreamGone)
    );
}

#[test]
fn local_changes_clash_with_the_pull() {
    let stderr = "\
Updating 1a2b3c4..5d6e7f8
error: Your local changes to the following files would be overwritten by merge:
\ta.txt
Please commit your changes or stash them before you merge.
Aborting
";
    assert_eq!(classify(stderr), Some(LocalChanges));
    assert_eq!(
        classify(
            "error: The following untracked working tree files would be overwritten by merge:\n\tb.txt\n"
        ),
        Some(LocalChanges)
    );
}

#[test]
fn anything_else_is_shown_as_git_says_it() {
    assert_eq!(
        classify(
            "fatal: '/tmp/nope' does not appear to be a git repository\n\
             fatal: Could not read from remote repository.\n"
        ),
        None
    );
    assert_eq!(classify(""), None);
    // Only the line every ssh failure prints.
    assert_eq!(
        classify("fatal: Could not read from remote repository.\n"),
        None
    );
}

#[test]
fn what_the_periodic_fetch_takes_for_missing_credentials() {
    assert!(NetworkFailure::needs_credentials(
        "fatal: could not read Username for 'https://github.com': terminal prompts disabled\n"
    ));
    assert!(NetworkFailure::needs_credentials(
        "git@github.com: Permission denied (publickey).\n"
    ));
    // An unknown host that its askpass did not accept.
    assert!(NetworkFailure::needs_credentials(
        "Host key verification failed.\nfatal: Could not read from remote repository.\n"
    ));
    assert!(!NetworkFailure::needs_credentials(
        "ssh: connect to host example.org port 22: Connection refused\n"
    ));
}
