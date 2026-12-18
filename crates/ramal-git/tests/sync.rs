//! Pull and Push (PRD 01, stories 15-19): the upstream of each branch and
//! the counters, what Pull and Push run, and Force With Lease against a
//! `file://` remote that changes behind Ramal's back.

use std::path::{Path, PathBuf};

use ramal_git::{Action, Network, ObjectId, PullFf, PushMode, Repo, SyncState};
use ramal_test_support::TestRepo;

/// A local repo with `main` pushed to a bare `origin`, which it tracks.
struct Setup {
    t: TestRepo,
    _dir: tempfile::TempDir,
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
    Setup {
        t,
        _dir: dir,
        bare,
        url,
    }
}

impl Setup {
    fn repo(&self) -> Repo {
        Repo::open(self.t.git_exe(), self.t.path()).unwrap()
    }

    fn state(&self) -> SyncState {
        self.repo().sync_state().unwrap()
    }

    /// Another clone of `origin` that pushes `n` commits to `branch`, as a
    /// colleague would.
    fn colleague_pushes(&self, branch: &str, n: usize) -> String {
        let other = self._dir.path().join(format!("other-{}", rand_suffix()));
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

    fn remote_head(&self, branch: &str) -> String {
        self.t
            .git(&[
                "--git-dir",
                self.bare.to_str().unwrap(),
                "rev-parse",
                &format!("refs/heads/{branch}"),
            ])
            .trim()
            .to_string()
    }

    fn run(&self, actions: &[Action]) -> Result<String, ramal_git::ActionError> {
        let repo = self.repo();
        let mut out = String::new();
        for a in actions {
            out = repo.run_action(a)?;
        }
        Ok(out)
    }
}

fn rand_suffix() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos()
}

/// `main` to `origin`, not setting the upstream.
fn push_main(mode: PushMode) -> Action {
    Action::Push {
        remote: "origin".into(),
        branch: "main".into(),
        dst: "main".into(),
        set_upstream: false,
        mode,
    }
}

fn oid(hex: &str) -> ObjectId {
    ObjectId::from_hex(hex.trim().as_bytes()).unwrap()
}

#[test]
fn the_counters_compare_the_branch_with_its_upstream_in_local() {
    let mut s = setup();
    let state = s.state();
    assert_eq!(state.branch.as_deref(), Some("main"));
    let up = state.upstream().expect("main tracks origin/main");
    assert_eq!(up.remote, "origin");
    assert_eq!(up.branch, "main");
    assert_eq!(up.name(), "origin/main");
    assert_eq!(state.ahead_behind, Some((0, 0)));

    s.t.commit("mine 1");
    s.t.commit("mine 2");
    s.colleague_pushes("main", 1);
    // Nothing fetched yet: the counters are local.
    assert_eq!(s.state().ahead_behind, Some((2, 0)));
    s.t.git(&["fetch", "-q", "origin"]);
    assert_eq!(s.state().ahead_behind, Some((2, 1)));
}

#[test]
fn a_branch_without_upstream_and_a_detached_head_have_no_counters() {
    let mut s = setup();
    s.t.branch("topic");
    s.t.checkout("topic");
    let state = s.state();
    assert_eq!(state.branch.as_deref(), Some("topic"));
    assert!(state.upstream().is_none());
    assert_eq!(state.ahead_behind, None);
    assert!(state.pull().is_none());
    assert!(state.push().is_none());
    // `main` keeps its upstream.
    assert_eq!(state.upstreams["main"].name(), "origin/main");

    let head = s.t.commit("on topic");
    s.t.git(&["checkout", "-q", "--detach", &head]);
    let state = s.state();
    assert_eq!(state.branch, None);
    assert!(state.pull().is_none());
    assert!(state.push().is_none());
}

#[test]
fn the_remote_heads_are_the_hashes_ramal_sees() {
    let s = setup();
    let main = s.t.rev_parse("main");
    assert_eq!(s.state().remote_heads["origin/main"], oid(&main));
    // A fetch moves them; the colleague's push alone does not.
    let theirs = s.colleague_pushes("main", 1);
    assert_eq!(s.state().remote_heads["origin/main"], oid(&main));
    s.t.git(&["fetch", "-q", "origin"]);
    assert_eq!(s.state().remote_heads["origin/main"], oid(&theirs));
}

#[test]
fn pull_ff_is_read_from_the_config() {
    let s = setup();
    assert_eq!(s.state().pull_ff, PullFf::Default);
    for (value, ff) in [
        ("only", PullFf::Only),
        ("false", PullFf::NoFf),
        ("true", PullFf::FastForward),
        ("no", PullFf::NoFf),
    ] {
        s.t.git(&["config", "pull.ff", value]);
        assert_eq!(s.state().pull_ff, ff, "pull.ff={value}");
    }
}

#[test]
fn pull_fetches_the_upstream_and_merges_it() {
    let s = setup();
    s.t.git(&["config", "pull.rebase", "true"]);
    let pull = s.state().pull().unwrap();
    assert_eq!(pull.len(), 2);
    assert_eq!(pull[0].network(), Some(Network::Fetch));
    assert_eq!(pull[0].remote(), Some("origin"));
    assert_eq!(pull[1].network(), None);
    assert_eq!(
        pull[0].command_line(),
        "git fetch origin +refs/heads/main:refs/remotes/origin/main"
    );
    assert_eq!(pull[1].command_line(), "git merge --no-edit origin/main");

    let theirs = s.colleague_pushes("main", 2);
    s.run(&pull).unwrap();
    // A fast-forward, also with pull.rebase set: it is ignored.
    assert_eq!(s.t.rev_parse("main"), theirs);
    assert_eq!(s.state().ahead_behind, Some((0, 0)));
}

#[test]
fn pull_with_diverged_branches_makes_a_merge_commit_unless_pull_ff_is_only() {
    let mut s = setup();
    s.colleague_pushes("main", 1);
    s.t.commit("mine");
    s.t.git(&["config", "pull.ff", "only"]);
    let pull = s.state().pull().unwrap();
    assert_eq!(
        pull[1].command_line(),
        "git merge --no-edit --ff-only origin/main"
    );
    let before = s.t.rev_parse("main");
    let e = s.run(&pull).unwrap_err();
    assert!(!e.cancelled);
    assert_eq!(s.t.rev_parse("main"), before, "nothing merged");
    // The fetch did happen.
    assert_eq!(s.state().ahead_behind, Some((1, 1)));

    s.t.git(&["config", "--unset", "pull.ff"]);
    s.run(&s.state().pull().unwrap()).unwrap();
    let parents = s.t.git(&["rev-list", "--parents", "-n", "1", "main"]);
    assert_eq!(parents.split_whitespace().count(), 3, "a merge commit");
}

#[test]
fn pull_ff_false_always_makes_a_merge_commit() {
    let s = setup();
    s.colleague_pushes("main", 1);
    s.t.git(&["config", "pull.ff", "false"]);
    let pull = s.state().pull().unwrap();
    assert_eq!(
        pull[1].command_line(),
        "git merge --no-edit --no-ff origin/main"
    );
    s.run(&pull).unwrap();
    let parents = s.t.git(&["rev-list", "--parents", "-n", "1", "main"]);
    assert_eq!(parents.split_whitespace().count(), 3, "a merge commit");
}

#[test]
fn push_sends_the_branch_to_its_upstream_without_tags() {
    let mut s = setup();
    s.t.git(&["config", "push.followTags", "true"]);
    s.t.annotated_tag("v1", "a tag");
    let mine = s.t.commit("mine");
    let push = s.state().push().unwrap();
    assert_eq!(push.network(), Some(Network::Push));
    assert_eq!(
        push.command_line(),
        "git push --no-follow-tags origin refs/heads/main:refs/heads/main"
    );
    s.run(&[push]).unwrap();
    assert_eq!(s.remote_head("main"), mine);
    let tags = s.t.git(&["ls-remote", "--tags", s.bare.to_str().unwrap()]);
    assert!(tags.is_empty(), "no tags pushed: {tags}");
}

#[test]
fn push_branch_can_set_the_upstream() {
    let mut s = setup();
    s.t.branch("topic");
    s.t.checkout("topic");
    let mine = s.t.commit("topic work");
    let push = Action::Push {
        remote: "origin".into(),
        branch: "topic".into(),
        dst: "topic".into(),
        set_upstream: true,
        mode: PushMode::Normal,
    };
    assert_eq!(
        push.command_line(),
        "git push --no-follow-tags --set-upstream origin refs/heads/topic:refs/heads/topic"
    );
    s.run(&[push]).unwrap();
    assert_eq!(s.remote_head("topic"), mine);
    let state = s.state();
    assert_eq!(state.upstream().unwrap().name(), "origin/topic");
    assert_eq!(state.ahead_behind, Some((0, 0)));
}

#[test]
fn force_with_lease_fails_when_the_remote_changed_behind_ramals_back() {
    let s = setup();
    // What Ramal sees in the graph before anything else happens.
    let seen = s.state().remote_heads["origin/main"];
    s.t.git(&[
        "commit",
        "-q",
        "--amend",
        "--allow-empty",
        "-m",
        "rewritten",
    ]);
    let mine = s.t.rev_parse("main");
    let lease = push_main(PushMode::ForceWithLease {
        expected: Some(seen),
    });
    assert_eq!(
        lease.command_line(),
        format!(
            "git push --no-follow-tags --force-with-lease=refs/heads/main:{seen} \
             origin refs/heads/main:refs/heads/main"
        )
    );

    // A colleague pushes, and a fetch (the periodic one) moves origin/main:
    // a bare --force-with-lease would now overwrite their work.
    let theirs = s.colleague_pushes("main", 1);
    s.t.git(&["fetch", "-q", "origin"]);
    let e = s.run(std::slice::from_ref(&lease)).unwrap_err();
    assert!(e.output.contains("stale info"), "{}", e.output);
    assert_eq!(s.remote_head("main"), theirs, "their work is kept");

    // With what Ramal sees now, it goes through.
    let now = s.state().remote_heads["origin/main"];
    let lease = push_main(PushMode::ForceWithLease {
        expected: Some(now),
    });
    s.run(&[lease]).unwrap();
    assert_eq!(s.remote_head("main"), mine);
}

#[test]
fn force_with_lease_of_a_branch_ramal_has_never_seen_requires_it_to_be_missing() {
    let mut s = setup();
    s.t.branch("topic");
    s.t.checkout("topic");
    s.t.commit("mine");
    let lease = Action::Push {
        remote: "origin".into(),
        branch: "topic".into(),
        dst: "topic".into(),
        set_upstream: false,
        mode: PushMode::ForceWithLease { expected: None },
    };
    assert!(
        lease
            .command_line()
            .contains("--force-with-lease=refs/heads/topic: ")
    );
    // Someone else created it meanwhile.
    let other = s._dir.path().join("other-topic");
    let o = other.to_str().unwrap();
    s.t.git(&["clone", "-q", &s.url, o]);
    s.t.git(&[
        "-C",
        o,
        "push",
        "-q",
        "origin",
        "origin/main:refs/heads/topic",
    ]);
    assert!(s.run(std::slice::from_ref(&lease)).is_err());
}

#[test]
fn force_overwrites_the_remote() {
    let s = setup();
    s.colleague_pushes("main", 1);
    s.t.git(&[
        "commit",
        "-q",
        "--amend",
        "--allow-empty",
        "-m",
        "rewritten",
    ]);
    let mine = s.t.rev_parse("main");
    let normal = push_main(PushMode::Normal);
    assert!(s.run(std::slice::from_ref(&normal)).is_err());
    let force = push_main(PushMode::Force);
    assert_eq!(
        force.command_line(),
        "git push --no-follow-tags --force origin refs/heads/main:refs/heads/main"
    );
    s.run(&[force]).unwrap();
    assert_eq!(s.remote_head("main"), mine);
}
