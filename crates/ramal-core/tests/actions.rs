//! The action queue of a repo (PRD stories 39-44): actions run one at a
//! time against real git, a second write waits its turn by being refused,
//! and the watcher stays quiet while Ramal itself changes the repo.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use ramal_core::watch::{Change, RepoWatcher};
use ramal_core::{ActionEvent, ActionQueue};
use ramal_git::{Action, ActionError, Repo};
use ramal_test_support::TestRepo;

const WAIT: Duration = Duration::from_secs(30);

fn queue(t: &TestRepo) -> ActionQueue {
    ActionQueue::new(Repo::open(t.git_exe(), t.path()).unwrap())
}

/// Runs `action` and waits for its result.
fn run(q: &ActionQueue, action: Action) -> Result<String, ActionError> {
    let (tx, rx) = mpsc::channel();
    q.start(action, move |r| {
        let _ = tx.send(r);
    })
    .expect("the queue was busy");
    rx.recv_timeout(WAIT).expect("no result")
}

fn repo() -> TestRepo {
    let mut t = TestRepo::new();
    t.commit("first");
    t.branch("topic");
    t.checkout("topic");
    t.commit("topic work");
    t.checkout("main");
    t
}

fn head_branch(t: &TestRepo) -> String {
    t.git(&["symbolic-ref", "--short", "HEAD"])
        .trim()
        .to_string()
}

fn branches(t: &TestRepo) -> Vec<String> {
    t.git(&["branch", "--format=%(refname:short)"])
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn checkout_rename_and_delete_a_local_branch() {
    let t = repo();
    let q = queue(&t);
    run(
        &q,
        Action::CheckoutBranch {
            name: "topic".into(),
        },
    )
    .unwrap();
    assert_eq!(head_branch(&t), "topic");
    run(
        &q,
        Action::RenameBranch {
            from: "topic".into(),
            to: "renamed".into(),
        },
    )
    .unwrap();
    assert_eq!(head_branch(&t), "renamed");
    run(
        &q,
        Action::CheckoutBranch {
            name: "main".into(),
        },
    )
    .unwrap();

    // Not merged: only a forced delete removes it.
    let e = run(
        &q,
        Action::DeleteBranch {
            name: "renamed".into(),
            force: false,
        },
    )
    .unwrap_err();
    assert_eq!(e.command, "git branch -d renamed");
    assert!(e.output.contains("not fully merged"), "{}", e.output);
    run(
        &q,
        Action::DeleteBranch {
            name: "renamed".into(),
            force: true,
        },
    )
    .unwrap();
    assert_eq!(branches(&t), ["main"]);
}

#[test]
fn merge_makes_a_merge_commit_unless_it_may_fast_forward() {
    let t = repo();
    let q = queue(&t);
    run(
        &q,
        Action::Merge {
            rev: "topic".into(),
            no_ff: true,
            no_commit: false,
        },
    )
    .unwrap();
    let parents = t.git(&["rev-list", "--parents", "-n1", "HEAD"]);
    assert_eq!(parents.split_whitespace().count(), 3, "a merge commit");

    let t = repo();
    let q = queue(&t);
    run(
        &q,
        Action::Merge {
            rev: "topic".into(),
            no_ff: false,
            no_commit: false,
        },
    )
    .unwrap();
    assert_eq!(t.rev_parse("main"), t.rev_parse("topic"), "fast-forward");
}

#[test]
fn a_merge_conflict_shows_what_git_said() {
    let mut t = TestRepo::new();
    t.write("f.txt", "base\n");
    t.commit_all("base");
    t.branch("topic");
    t.write("f.txt", "main\n");
    t.commit_all("on main");
    t.checkout("topic");
    t.write("f.txt", "topic\n");
    t.commit_all("on topic");
    t.checkout("main");
    let e = run(
        &queue(&t),
        Action::Merge {
            rev: "topic".into(),
            no_ff: true,
            no_commit: false,
        },
    )
    .unwrap_err();
    // Git reports conflicts on stdout.
    assert!(e.output.contains("CONFLICT"), "{}", e.output);
}

/// A bare repo as `origin` of `t`, with `t`'s branches pushed and fetched.
fn with_origin(t: &TestRepo) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let bare = dir.path().join("origin.git");
    t.git(&["init", "-q", "--bare", bare.to_str().unwrap()]);
    t.git(&["remote", "add", "origin", bare.to_str().unwrap()]);
    t.git(&["push", "-q", "origin", "--all"]);
    t.git(&["fetch", "-q", "origin"]);
    dir
}

#[test]
fn a_remote_branch_is_checked_out_as_a_tracking_branch() {
    let t = repo();
    let _origin = with_origin(&t);
    t.git(&["branch", "-q", "-D", "topic"]);
    run(
        &queue(&t),
        Action::CheckoutRemote {
            remote_branch: "origin/topic".into(),
            name: "mine".into(),
        },
    )
    .unwrap();
    assert_eq!(head_branch(&t), "mine");
    assert_eq!(
        t.git(&["rev-parse", "--abbrev-ref", "mine@{upstream}"])
            .trim(),
        "origin/topic"
    );
}

#[test]
fn tags_are_deleted_and_pushed() {
    let t = repo();
    let origin = with_origin(&t);
    t.tag("v1");
    t.tag("v2");
    let q = queue(&t);
    run(
        &q,
        Action::PushTag {
            name: "v1".into(),
            remote: "origin".into(),
        },
    )
    .unwrap();
    let remote_tags = t.git(&[
        "ls-remote",
        "--tags",
        origin.path().join("origin.git").to_str().unwrap(),
    ]);
    assert!(remote_tags.contains("refs/tags/v1"), "{remote_tags}");
    assert!(!remote_tags.contains("refs/tags/v2"), "{remote_tags}");

    run(&q, Action::DeleteTag { name: "v2".into() }).unwrap();
    assert_eq!(t.git(&["tag"]).trim(), "v1");
}

fn tags_of(dir: &tempfile::TempDir, name: &str, t: &TestRepo) -> String {
    t.git(&[
        "ls-remote",
        "--tags",
        dir.path().join(name).to_str().unwrap(),
    ])
}

fn push(tag: &str, remote: &str) -> Action {
    Action::PushTag {
        name: tag.into(),
        remote: remote.into(),
    }
}

/// Runs `actions` in order and waits for the result.
fn run_all(q: &ActionQueue, actions: Vec<Action>) -> Result<String, ActionError> {
    let (tx, rx) = mpsc::channel();
    q.start_all(actions, move |r| {
        let _ = tx.send(r);
    })
    .expect("the queue was busy");
    rx.recv_timeout(WAIT).expect("no result")
}

#[test]
fn a_tag_is_pushed_to_several_remotes_in_order() {
    let t = repo();
    let origin = with_origin(&t);
    let backup = tempfile::tempdir().unwrap();
    let bare = backup.path().join("backup.git");
    t.git(&["init", "-q", "--bare", bare.to_str().unwrap()]);
    t.git(&["remote", "add", "backup", bare.to_str().unwrap()]);
    t.tag("v1");
    let q = queue(&t);
    run_all(&q, vec![push("v1", "origin"), push("v1", "backup")]).unwrap();
    assert!(tags_of(&origin, "origin.git", &t).contains("refs/tags/v1"));
    assert!(tags_of(&backup, "backup.git", &t).contains("refs/tags/v1"));

    // It stops at the first one that fails, and says which.
    t.tag("v2");
    let e = run_all(&q, vec![push("v2", "missing"), push("v2", "origin")]).unwrap_err();
    assert_eq!(e.command, "git push missing refs/tags/v2");
    assert!(!tags_of(&origin, "origin.git", &t).contains("refs/tags/v2"));
    assert!(!q.is_busy());
}

/// Makes every ref update of `t` take `secs` seconds.
fn slow_refs(t: &TestRepo, secs: u32) {
    let hook = t.path().join(".git/hooks/reference-transaction");
    std::fs::write(&hook, format!("#!/bin/sh\nsleep {secs}\n")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[test]
fn a_second_write_is_refused_while_one_runs() {
    let t = repo();
    slow_refs(&t, 1);
    let q = queue(&t);
    let (tx, rx) = mpsc::channel();
    q.start(
        Action::CheckoutBranch {
            name: "topic".into(),
        },
        move |r| {
            let _ = tx.send(r);
        },
    )
    .unwrap();
    assert!(q.is_busy());
    assert!(
        q.start(Action::DeleteTag { name: "x".into() }, |_| {})
            .is_err()
    );
    rx.recv_timeout(WAIT).unwrap().unwrap();
    assert!(!q.is_busy());
    run(
        &q,
        Action::CheckoutBranch {
            name: "main".into(),
        },
    )
    .unwrap();
}

#[test]
fn the_watcher_stays_quiet_during_an_action() {
    let t = repo();
    let repo = Repo::open(t.git_exe(), t.path()).unwrap();
    let (tx, rx) = mpsc::channel();
    let w = RepoWatcher::start(&repo, move |c| {
        let _ = tx.send(c);
    })
    .unwrap();
    std::thread::sleep(Duration::from_millis(800));
    while rx.try_recv().is_ok() {}

    let mut q = ActionQueue::new(repo);
    q.mute(w.muter());
    run(
        &q,
        Action::CheckoutBranch {
            name: "topic".into(),
        },
    )
    .unwrap();
    // The caller refreshes once when the action ends; the watcher adds
    // nothing.
    let end = Instant::now() + Duration::from_secs(2);
    let mut got = Vec::new();
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        if let Ok(c) = rx.recv_timeout(left) {
            got.push(c);
        }
    }
    assert!(!got.contains(&Change::Refs), "{got:?}");

    // Afterwards changes from outside are seen again.
    t.git(&["checkout", "-q", "main"]);
    let end = Instant::now() + Duration::from_secs(5);
    let mut seen = false;
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        if rx.recv_timeout(left) == Ok(Change::Refs) {
            seen = true;
            break;
        }
    }
    assert!(seen, "an outside checkout after the action");
}

/// A hook that never ends and writes a heartbeat to `beat`.
fn endless_hook(path: &std::path::Path, beat: &std::path::Path) {
    let beat = beat.to_string_lossy().replace('\\', "/");
    std::fs::write(
        path,
        format!("#!/bin/sh\ncat > /dev/null\nwhile true; do echo x >> '{beat}'; sleep 0.1; done\n"),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[test]
fn a_network_action_reports_when_it_starts_and_how_it_goes() {
    let mut t = repo();
    let _origin = with_origin(&t);
    // Annotated, so that there is an object to send.
    t.annotated_tag("v1", "first");
    let q = queue(&t);
    let (tx, rx) = mpsc::channel();
    let (etx, erx) = mpsc::channel();
    q.start_tracked(
        vec![push("v1", "origin")],
        move |e| {
            let _ = etx.send(e);
        },
        move |r| {
            let _ = tx.send(r);
        },
    )
    .unwrap();
    rx.recv_timeout(WAIT).unwrap().unwrap();
    let events: Vec<ActionEvent> = erx.try_iter().collect();
    assert_eq!(events.first(), Some(&ActionEvent::Started(0)));
    assert!(
        events.iter().any(|e| matches!(e, ActionEvent::Progress(_))),
        "{events:?}"
    );
}

#[test]
fn cancel_leaves_no_process_and_frees_the_queue() {
    let t = repo();
    let origin = with_origin(&t);
    let bare = origin.path().join("origin.git");
    let beat = t.path().join("beat.txt");
    endless_hook(&bare.join("hooks/pre-receive"), &beat);
    t.tag("v1");
    let q = queue(&t);
    let (tx, rx) = mpsc::channel();
    // The second push never starts.
    let cancel = q
        .start_tracked(
            vec![push("v1", "origin"), push("v1", "origin")],
            |_| {},
            move |r| {
                let _ = tx.send(r);
            },
        )
        .unwrap();
    let len = || std::fs::metadata(&beat).map_or(0, |m| m.len());
    let deadline = Instant::now() + WAIT;
    while len() < 4 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(q.is_busy());
    cancel.cancel();
    let e = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("Cancel did not end the action")
        .unwrap_err();
    assert!(e.cancelled, "{e:?}");
    assert!(!q.is_busy());
    let before = len();
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(len(), before, "a process of the action is still running");

    // The queue takes the next write.
    run(&q, Action::DeleteTag { name: "v1".into() }).unwrap();
}
