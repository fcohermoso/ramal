//! Remote branches (PRD 01, stories 20-24): Delete Remote Branch, Fetch
//! into local branch, Pull into current branch and the checkout of a remote
//! branch whose name exists in local, against a `file://` remote.

use std::path::{Path, PathBuf};

use ramal_git::{Action, Network, PullFf, Repo, SyncState, split_remote_branch};
use ramal_test_support::TestRepo;

/// A local repo with `main` pushed to a bare `origin`, which it tracks.
struct Setup {
    t: TestRepo,
    dir: tempfile::TempDir,
    bare: PathBuf,
    url: String,
}

fn file_url(p: &Path) -> String {
    let p = p.to_string_lossy().replace('\\', "/");
    if p.starts_with('/') {
        format!("file://{p}")
    } else {
        format!("file:///{p}")
    }
}

fn setup() -> Setup {
    let mut t = TestRepo::new();
    t.commit("first");
    let dir = tempfile::tempdir().unwrap();
    let bare = dir.path().join("origin.git");
    t.git(&["init", "-q", "--bare", bare.to_str().unwrap()]);
    let url = file_url(&bare);
    t.git(&["remote", "add", "origin", &url]);
    t.git(&["push", "-q", "-u", "origin", "main"]);
    Setup { t, dir, bare, url }
}

impl Setup {
    fn repo(&self) -> Repo {
        Repo::open(self.t.git_exe(), self.t.path()).unwrap()
    }

    fn state(&self) -> SyncState {
        self.repo().sync_state().unwrap()
    }

    /// Another clone of `origin` that pushes `n` commits to `branch`.
    fn colleague_pushes(&self, branch: &str, n: usize) -> String {
        static CLONES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let k = CLONES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let other = self.dir.path().join(format!("other-{k}"));
        let o = other.to_str().unwrap();
        self.t.git(&["clone", "-q", &self.url, o]);
        for (k, v) in [
            ("user.name", "Colleague"),
            ("user.email", "colleague@ramal.invalid"),
            ("commit.gpgsign", "false"),
        ] {
            self.t.git(&["-C", o, "config", k, v]);
        }
        self.t.git(&["-C", o, "checkout", "-q", branch]);
        for i in 0..n {
            let msg = format!("colleague {i}");
            self.t
                .git(&["-C", o, "commit", "-q", "--allow-empty", "-m", &msg]);
        }
        self.t.git(&["-C", o, "push", "-q", "origin", branch]);
        self.t
            .git(&["-C", o, "rev-parse", branch])
            .trim()
            .to_string()
    }

    fn remote_refs(&self) -> String {
        self.t
            .git(&["ls-remote", "--heads", self.bare.to_str().unwrap()])
    }

    fn run(&self, actions: &[Action]) -> Result<String, ramal_git::ActionError> {
        let repo = self.repo();
        let mut out = String::new();
        for a in actions {
            out = repo.run_action(a)?;
        }
        Ok(out)
    }

    fn parents(&self, rev: &str) -> usize {
        self.t
            .git(&["rev-list", "--parents", "-n", "1", rev])
            .split_whitespace()
            .count()
            - 1
    }
}

#[test]
fn a_remote_branch_name_splits_by_the_longest_remote() {
    let remotes = ["origin".to_string(), "team/a".to_string(), "team".into()];
    assert_eq!(
        split_remote_branch("origin/feature/x", &remotes),
        Some(("origin", "feature/x"))
    );
    assert_eq!(
        split_remote_branch("team/a/main", &remotes),
        Some(("team/a", "main"))
    );
    assert_eq!(split_remote_branch("team/b", &remotes), Some(("team", "b")));
    assert_eq!(split_remote_branch("backup/main", &remotes), None);
    assert_eq!(split_remote_branch("origin/", &remotes), None);
}

#[test]
fn delete_remote_branch_deletes_it_on_the_remote_and_here() {
    let s = setup();
    s.t.git(&["push", "-q", "origin", "main:refs/heads/feature"]);
    s.t.git(&["fetch", "-q", "origin"]);
    assert!(s.state().remote_heads.contains_key("origin/feature"));

    let delete = Action::DeleteRemoteBranch {
        remote: "origin".into(),
        branch: "feature".into(),
    };
    assert_eq!(delete.network(), Some(Network::Push));
    assert_eq!(delete.remote(), Some("origin"));
    assert_eq!(
        delete.command_line(),
        "git push origin --delete refs/heads/feature"
    );
    assert_eq!(
        delete.run_args()[..2],
        ["push".to_string(), "--progress".to_string()]
    );
    s.run(&[delete]).unwrap();
    assert!(!s.remote_refs().contains("refs/heads/feature"));
    assert!(s.remote_refs().contains("refs/heads/main"));
    assert!(
        !s.state().remote_heads.contains_key("origin/feature"),
        "the remote-tracking ref goes too"
    );
}

#[test]
fn the_sync_state_lists_the_local_branches() {
    let s = setup();
    s.t.branch("topic");
    let state = s.state();
    assert!(state.branches.contains("main"));
    assert!(state.branches.contains("topic"));
    assert!(!state.branches.contains("origin/main"));
}

#[test]
fn fetch_into_local_branch_fast_forwards_it_and_only_force_overwrites() {
    let mut s = setup();
    s.t.branch("topic");
    s.t.git(&["push", "-q", "origin", "topic"]);
    s.t.checkout("topic");
    let mine = s.t.commit("mine on topic");
    s.t.checkout("main");
    s.t.git(&["branch", "-f", "topic", "main"]);

    // The remote is ahead of the local topic: a fast-forward.
    s.t.git(&[
        "push",
        "-q",
        "-f",
        "origin",
        &format!("{mine}:refs/heads/topic"),
    ]);
    let fetch = Action::FetchInto {
        remote: "origin".into(),
        branch: "topic".into(),
        local: "topic".into(),
        force: false,
    };
    assert_eq!(fetch.network(), Some(Network::Fetch));
    assert_eq!(fetch.remote(), Some("origin"));
    assert_eq!(
        fetch.command_line(),
        "git fetch origin refs/heads/topic:refs/heads/topic"
    );
    s.run(std::slice::from_ref(&fetch)).unwrap();
    assert_eq!(s.t.rev_parse("topic"), mine);
    assert_eq!(s.t.rev_parse("main"), s.t.rev_parse("origin/main"));

    // Diverged: refused without Force Fetch, overwritten with it.
    s.t.checkout("topic");
    let local = s.t.commit("local only");
    s.t.checkout("main");
    let theirs = s.colleague_pushes("topic", 1);
    let e = s.run(std::slice::from_ref(&fetch)).unwrap_err();
    assert!(!e.cancelled);
    assert!(e.output.contains("non-fast-forward"), "{}", e.output);
    assert_eq!(s.t.rev_parse("topic"), local, "the local branch is kept");

    let force = Action::FetchInto {
        remote: "origin".into(),
        branch: "topic".into(),
        local: "topic".into(),
        force: true,
    };
    assert_eq!(
        force.command_line(),
        "git fetch origin +refs/heads/topic:refs/heads/topic"
    );
    s.run(&[force]).unwrap();
    assert_eq!(s.t.rev_parse("topic"), theirs);
}

#[test]
fn pull_into_current_branch_fetches_the_remote_branch_and_merges_it() {
    let s = setup();
    s.t.git(&["push", "-q", "origin", "main:refs/heads/feature"]);
    let theirs = s.colleague_pushes("feature", 1);
    s.t.git(&["config", "pull.rebase", "true"]);

    let pull = SyncState::pull_from("origin", "feature", false);
    assert_eq!(pull.len(), 2);
    assert_eq!(pull[0].network(), Some(Network::Fetch));
    assert_eq!(
        pull[0].command_line(),
        "git fetch origin +refs/heads/feature:refs/remotes/origin/feature"
    );
    assert_eq!(pull[1].command_line(), "git merge --no-edit origin/feature");
    s.run(&pull).unwrap();
    assert_eq!(s.t.rev_parse("main"), theirs, "a fast-forward");

    // No fast-forward: a merge commit, although it could fast-forward.
    let more = s.colleague_pushes("feature", 1);
    let pull = SyncState::pull_from("origin", "feature", true);
    assert_eq!(
        pull[1],
        Action::MergeUpstream {
            upstream: "origin/feature".into(),
            ff: PullFf::NoFf,
        }
    );
    s.run(&pull).unwrap();
    assert_eq!(s.parents("main"), 2);
    assert_eq!(s.t.rev_parse("main^2"), more);
}

#[test]
fn checkout_and_pull_fast_forwards_or_leaves_the_checkout_alone() {
    let mut s = setup();
    s.t.branch("topic");
    s.t.git(&["push", "-q", "-u", "origin", "topic"]);
    let theirs = s.colleague_pushes("topic", 1);
    s.t.git(&["fetch", "-q", "origin"]);

    let actions = SyncState::checkout_and_pull("topic", "origin/topic");
    assert_eq!(
        actions.iter().map(Action::command_line).collect::<Vec<_>>(),
        [
            "git checkout topic --",
            "git merge --no-edit --ff-only origin/topic"
        ]
    );
    assert!(actions.iter().all(|a| a.network().is_none()));
    s.run(&actions).unwrap();
    assert_eq!(s.state().branch.as_deref(), Some("topic"));
    assert_eq!(s.t.rev_parse("topic"), theirs);

    // Diverged: the checkout is done and nothing is merged.
    s.t.checkout("main");
    s.t.checkout("topic");
    let mine = s.t.commit("mine");
    s.t.checkout("main");
    s.colleague_pushes("topic", 1);
    s.t.git(&["fetch", "-q", "origin"]);
    let e = s
        .run(&SyncState::checkout_and_pull("topic", "origin/topic"))
        .unwrap_err();
    assert!(e.command.contains("--ff-only"), "{}", e.command);
    assert_eq!(s.state().branch.as_deref(), Some("topic"), "checked out");
    assert_eq!(s.t.rev_parse("topic"), mine, "nothing merged");
}
