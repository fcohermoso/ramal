//! Test repositories built on real git (PRD, "Decisiones de tests"): fixed
//! author and dates so hashes are deterministic, and a `git fast-import`
//! generator for large histories.

mod generate;
pub mod http;

pub use generate::{GeneratedHistory, generate_history};

use std::path::Path;
use std::process::Command;

use ramal_git::Git;
use tempfile::TempDir;

/// Seconds since the epoch of the first commit of every test repo.
pub const EPOCH: i64 = 1_700_000_000;

/// A throwaway repository in a temporary folder, removed on drop.
pub struct TestRepo {
    dir: TempDir,
    git: Git,
    clock: i64,
    /// A fixed author date, apart from the commit date (PRD 02, story 21).
    author_clock: Option<i64>,
}

impl Default for TestRepo {
    fn default() -> Self {
        Self::new()
    }
}

impl TestRepo {
    /// An empty SHA-1 repository whose default branch is `main`.
    pub fn new() -> Self {
        Self::init(&[])
    }

    /// An empty repository with SHA-256 objects (not supported by Ramal).
    pub fn new_sha256() -> Self {
        Self::init(&["--object-format=sha256"])
    }

    fn init(extra: &[&str]) -> Self {
        let dir = tempfile::Builder::new()
            .prefix("ramal-test-")
            .tempdir()
            .unwrap();
        let git = Git::locate(None).expect("git is required to run the tests");
        let repo = Self {
            dir,
            git,
            clock: EPOCH,
            author_clock: None,
        };
        let mut args = vec!["init", "-q"];
        args.extend_from_slice(extra);
        repo.git(&args);
        repo.git(&["symbolic-ref", "HEAD", "refs/heads/main"]);
        for (k, v) in [
            ("user.name", "Ramal Test"),
            ("user.email", "test@ramal.invalid"),
            ("commit.gpgsign", "false"),
            ("tag.gpgsign", "false"),
            ("core.autocrlf", "false"),
        ] {
            repo.git(&["config", k, v]);
        }
        repo
    }

    /// Keeps the folder on disk after the repo is dropped and returns it.
    pub fn keep(self) -> std::path::PathBuf {
        self.dir.keep()
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    pub fn git_exe(&self) -> &Git {
        &self.git
    }

    /// Runs git in the repo with the fixed clock and returns its stdout.
    /// Panics with git's stderr if it fails.
    pub fn git(&self, args: &[&str]) -> String {
        let mut cmd = self.cmd();
        cmd.args(args);
        let out = self
            .git
            .run(cmd)
            .unwrap_or_else(|e| panic!("git {args:?}: {e}"));
        String::from_utf8(out.stdout).unwrap()
    }

    fn cmd(&self) -> Command {
        let mut cmd = self.git.command(Some(self.path()));
        let date = format!("{} +0000", self.clock);
        let author = self
            .author_clock
            .map_or_else(|| date.clone(), |a| format!("{a} +0000"));
        cmd.env("GIT_AUTHOR_DATE", &author)
            .env("GIT_COMMITTER_DATE", &date);
        cmd.env_remove("GIT_DIR").env_remove("GIT_WORK_TREE");
        cmd
    }

    fn tick(&mut self) {
        self.clock += 60;
    }

    /// An empty commit on the current branch. Returns its hash.
    pub fn commit(&mut self, subject: &str) -> String {
        self.tick();
        self.git(&["commit", "-q", "--allow-empty", "-m", subject]);
        self.rev_parse("HEAD")
    }

    /// An empty commit with an empty message.
    pub fn commit_without_subject(&mut self) -> String {
        self.tick();
        self.git(&[
            "commit",
            "-q",
            "--allow-empty",
            "--allow-empty-message",
            "-m",
            "",
        ]);
        self.rev_parse("HEAD")
    }

    /// An empty commit with another author.
    pub fn commit_as(&mut self, name: &str, email: &str, subject: &str) -> String {
        self.tick();
        let author = format!("{name} <{email}>");
        self.git(&[
            "commit",
            "-q",
            "--allow-empty",
            "--author",
            &author,
            "-m",
            subject,
        ]);
        self.rev_parse("HEAD")
    }

    /// A merge commit of `branches` into the current branch, in that order,
    /// keeping the current tree (never conflicts).
    pub fn merge(&mut self, branches: &[&str], subject: &str) -> String {
        self.tick();
        let mut args = vec!["merge", "-q", "--no-ff", "-s", "ours", "-m", subject];
        args.extend_from_slice(branches);
        self.git(&args);
        self.rev_parse("HEAD")
    }

    pub fn branch(&self, name: &str) {
        self.git(&["branch", name]);
    }

    pub fn branch_at(&self, name: &str, rev: &str) {
        self.git(&["branch", name, rev]);
    }

    pub fn checkout(&self, name: &str) {
        self.git(&["checkout", "-q", name]);
    }

    /// Starts a branch with no history (its next commit is a root).
    pub fn orphan(&self, name: &str) {
        self.git(&["checkout", "-q", "--orphan", name]);
    }

    pub fn tag(&self, name: &str) {
        self.git(&["tag", name]);
    }

    pub fn annotated_tag(&mut self, name: &str, message: &str) {
        self.tick();
        self.git(&["tag", "-a", name, "-m", message]);
    }

    /// Pretends `rev` was fetched from a remote called `origin`.
    pub fn remote_branch(&self, name: &str, rev: &str) {
        let r = format!("refs/remotes/origin/{name}");
        self.git(&["update-ref", &r, rev]);
    }

    /// Writes a file of the work tree, creating its folders.
    pub fn write(&self, path: &str, contents: impl AsRef<[u8]>) {
        let p = self.path().join(path);
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(p, contents).unwrap();
    }

    /// Stages everything (`git add -A`) and commits it. Returns its hash.
    pub fn commit_all(&mut self, message: &str) -> String {
        self.tick();
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", message]);
        self.rev_parse("HEAD")
    }

    /// Moves the clock: the next commit or stash is one minute after `secs`.
    pub fn set_clock(&mut self, secs: i64) {
        self.clock = secs;
    }

    /// Gives the next commits this author date (`None`: the commit date), so
    /// `--author-date-order` and `--date-order` differ.
    pub fn set_author_clock(&mut self, secs: Option<i64>) {
        self.author_clock = secs;
    }

    /// Stashes the changes with a message (`git stash push -m`), the
    /// untracked files too if `untracked`. Returns the hash of the stash.
    pub fn stash(&mut self, message: &str, untracked: bool) -> String {
        self.tick();
        let mut args = vec!["stash", "push", "-q", "-m", message];
        if untracked {
            args.push("--include-untracked");
        }
        self.git(&args);
        self.rev_parse("stash@{0}")
    }

    pub fn rev_parse(&self, rev: &str) -> String {
        self.git(&["rev-parse", rev]).trim().to_string()
    }
}

/// A home of its own for git: a temporary folder whose `.gitconfig` is the
/// global configuration, so a test never reads or writes the user's.
pub struct GlobalConfig {
    home: TempDir,
}

impl GlobalConfig {
    /// With `text` as its `.gitconfig`.
    pub fn new(text: &str) -> Self {
        let home = tempfile::Builder::new()
            .prefix("ramal-home-")
            .tempdir()
            .unwrap();
        std::fs::write(home.path().join(".gitconfig"), text).unwrap();
        Self { home }
    }

    pub fn home(&self) -> &Path {
        self.home.path()
    }

    /// The global file: `.gitconfig` in the home.
    pub fn file(&self) -> std::path::PathBuf {
        self.home().join(".gitconfig")
    }

    /// `git` reading this global file and no system one. `GIT_CONFIG_GLOBAL`
    /// arrived in git 2.32, so the home is moved too for 2.31: `HOME` (also
    /// read by Git for Windows), `USERPROFILE` and an empty
    /// `XDG_CONFIG_HOME`. `GIT_CONFIG_NOSYSTEM` exists since 1.x.
    pub fn git(&self, git: &Git) -> Git {
        git.clone()
            .with_env("HOME", self.home())
            .with_env("USERPROFILE", self.home())
            .with_env("XDG_CONFIG_HOME", self.home().join("xdg"))
            .with_env("GIT_CONFIG_GLOBAL", self.file())
            .with_env("GIT_CONFIG_NOSYSTEM", "1")
    }
}
