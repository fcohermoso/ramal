//! The periodic fetch on the action queue (PRD 01, stories 12 and 13): it
//! yields to any write of the user, which starts as soon as the fetch has
//! stopped, and it skips its turn while something else runs.

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use ramal_core::ActionQueue;
use ramal_git::{Action, ActionError, Repo};
use ramal_test_support::TestRepo;

const WAIT: Duration = Duration::from_secs(30);

fn queue(t: &TestRepo) -> ActionQueue {
    ActionQueue::new(Repo::open(t.git_exe(), t.path()).unwrap())
}

fn fetch() -> Action {
    Action::Fetch {
        remote: "origin".into(),
        prune: false,
        prune_tags: false,
    }
}

fn file_url(p: &Path) -> String {
    let p = p.to_string_lossy().replace('\\', "/");
    if p.starts_with('/') {
        format!("file://{p}")
    } else {
        format!("file:///{p}")
    }
}

/// A repo with `main` and `topic` whose `origin` is a `file://` remote.
/// With `slow`, the remote never answers and writes a heartbeat to
/// `beat.txt` in the repo while it waits.
fn repo_with_origin(slow: bool) -> (TestRepo, TestRepo) {
    let mut up = TestRepo::new();
    up.commit("upstream");
    let mut t = TestRepo::new();
    t.commit("first");
    t.branch("topic");
    t.git(&["remote", "add", "origin", &file_url(up.path())]);
    if slow {
        let beat = t
            .path()
            .join("beat.txt")
            .to_string_lossy()
            .replace('\\', "/");
        t.git(&[
            "config",
            "remote.origin.uploadpack",
            &format!("while true; do echo x >> '{beat}'; sleep 0.1; done; git-upload-pack"),
        ]);
    }
    (t, up)
}

fn beat_len(t: &TestRepo) -> u64 {
    std::fs::metadata(t.path().join("beat.txt")).map_or(0, |m| m.len())
}

fn wait_for_beat(t: &TestRepo) {
    let deadline = std::time::Instant::now() + WAIT;
    while beat_len(t) < 4 {
        assert!(std::time::Instant::now() < deadline, "the remote never ran");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn assert_stopped(t: &TestRepo) {
    let before = beat_len(t);
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(beat_len(t), before, "the fetch is still running");
}

type Done = mpsc::Receiver<Result<String, ActionError>>;

fn background(q: &ActionQueue, actions: Vec<Action>) -> Done {
    let (tx, rx) = mpsc::channel();
    q.start_background(actions, move |r| {
        let _ = tx.send(r);
    })
    .expect("the queue was busy");
    rx
}

#[test]
fn a_periodic_fetch_brings_the_remote_and_frees_the_queue() {
    let (t, up) = repo_with_origin(false);
    let q = queue(&t);
    let done = background(&q, vec![fetch()]);
    done.recv_timeout(WAIT).unwrap().unwrap();
    assert!(!q.is_busy());
    assert_eq!(t.rev_parse("origin/main"), up.rev_parse("main"));
}

#[test]
fn a_write_of_the_user_cancels_the_periodic_fetch_and_runs_at_once() {
    let (t, _up) = repo_with_origin(true);
    let q = queue(&t);
    let periodic = background(&q, vec![fetch()]);
    wait_for_beat(&t);
    assert!(q.is_busy());

    let (tx, rx) = mpsc::channel();
    q.start(
        Action::CheckoutBranch {
            name: "topic".into(),
        },
        move |r| {
            let _ = tx.send(r);
        },
    )
    .expect("the periodic fetch must yield");
    let e = periodic.recv_timeout(WAIT).unwrap().unwrap_err();
    assert!(e.cancelled, "{e:?}");
    rx.recv_timeout(WAIT).unwrap().unwrap();
    assert_eq!(t.git(&["symbolic-ref", "--short", "HEAD"]).trim(), "topic");
    assert!(!q.is_busy());
    assert_stopped(&t);
}

#[test]
fn a_periodic_fetch_skips_its_turn_while_something_else_runs() {
    let (t, _up) = repo_with_origin(true);
    let q = queue(&t);
    let (tx, rx) = mpsc::channel();
    let cancel = q
        .start_tracked(
            vec![fetch()],
            |_| {},
            move |r| {
                let _ = tx.send(r);
            },
        )
        .unwrap();
    wait_for_beat(&t);
    assert!(q.start_background(vec![fetch()], |_| {}).is_err());
    // Nor two periodic fetches at once.
    cancel.cancel();
    assert!(rx.recv_timeout(WAIT).unwrap().unwrap_err().cancelled);
    let first = background(&q, vec![fetch()]);
    assert!(q.start_background(vec![fetch()], |_| {}).is_err());
    q.start_all(Vec::new(), |_| {}).unwrap();
    assert!(first.recv_timeout(WAIT).unwrap().unwrap_err().cancelled);
    assert_stopped(&t);
}
