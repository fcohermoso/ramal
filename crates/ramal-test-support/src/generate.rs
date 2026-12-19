//! Large synthetic histories through `git fast-import`: a trunk with feature
//! branches that come and go, merges (a few octopus), tags and a pool of
//! authors. Empty trees keep it fast; only the history shape matters.

use std::fmt::Write as _;
use std::io::Write as _;
use std::process::Stdio;

use crate::{EPOCH, TestRepo};

/// What [`generate_history`] wrote.
#[derive(Clone, Debug, Default)]
pub struct GeneratedHistory {
    pub commits: usize,
    pub merges: usize,
    pub branches: usize,
    pub tags: usize,
    /// Commits whose author date is older than their commit date, as after
    /// a rebase or a cherry-pick (PRD 02, "Decisiones de tests").
    pub author_dated: usize,
}

/// Small deterministic generator (xorshift64*), so the same seed always
/// gives the same repository.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

const WORDS: &[&str] = &[
    "fix", "add", "remove", "parser", "graph", "layout", "cache", "refs", "window", "tests",
    "docs", "speed up", "handle", "empty", "merge", "branch", "commit", "detail", "diff", "lanes",
    "colour", "settings", "crash", "when", "unicode", "names", "in", "the", "loader", "for",
];

struct Branch {
    name: String,
    tip: usize,
}

/// Writes `commits` commits into the (empty) `repo`.
pub fn generate_history(repo: &TestRepo, commits: usize, seed: u64) -> GeneratedHistory {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    // Author dates come from their own stream, so a seed keeps the shape of
    // the history it had before they were added.
    let mut author_rng = Rng(seed.wrapping_mul(0xD1B5_4A32_D192_ED03) | 1);
    let mut out = String::with_capacity(commits * 160);
    let mut stats = GeneratedHistory::default();
    let mut main_tip: Option<usize> = None;
    let mut open: Vec<Branch> = Vec::new();
    let mut next_branch = 0usize;
    let mut mark = 0usize;

    while mark < commits {
        mark += 1;
        let roll = rng.below(100);
        let author = rng.below(400);
        let time = EPOCH + mark as i64 * 60;
        let author_time = if author_rng.below(4) == 0 {
            stats.author_dated += 1;
            time - (1 + author_rng.below(3_000)) as i64 * 60
        } else {
            time
        };
        let mut subject = String::new();
        for i in 0..2 + rng.below(6) {
            if i > 0 {
                subject.push(' ');
            }
            subject.push_str(WORDS[rng.below(WORDS.len())]);
        }

        let (refname, parents): (String, Vec<usize>) = match (main_tip, roll) {
            (None, _) => ("refs/heads/main".into(), vec![]),
            (Some(m), 0..=6) if open.len() < 12 => {
                next_branch += 1;
                let name = format!("feature/{next_branch}");
                open.push(Branch {
                    name: name.clone(),
                    tip: mark,
                });
                (format!("refs/heads/{name}"), vec![m])
            }
            (Some(_), 7..=35) if !open.is_empty() => {
                let b = rng.below(open.len());
                let p = open[b].tip;
                open[b].tip = mark;
                (format!("refs/heads/{}", open[b].name), vec![p])
            }
            (Some(m), 36..=44) if !open.is_empty() => {
                let take = if open.len() > 2 && rng.below(40) == 0 {
                    2
                } else {
                    1
                };
                let mut parents = vec![m];
                for _ in 0..take {
                    let b = open.swap_remove(rng.below(open.len()));
                    parents.push(b.tip);
                    // Now and then the merged branch is kept, like after a PR.
                    if rng.below(50) == 0 {
                        stats.branches += 1;
                        let _ = writeln!(out, "reset refs/heads/{}\nfrom :{}\n", b.name, b.tip);
                    }
                }
                ("refs/heads/main".into(), parents)
            }
            (Some(m), _) => ("refs/heads/main".into(), vec![m]),
        };
        if parents.len() > 1 {
            stats.merges += 1;
            subject = format!("Merge {subject}");
        }
        if refname == "refs/heads/main" {
            main_tip = Some(mark);
        }

        let _ = writeln!(out, "commit {refname}\nmark :{mark}");
        let _ = writeln!(
            out,
            "author Dev {author} <dev{author}@example.com> {author_time} +0000"
        );
        let _ = writeln!(
            out,
            "committer Dev {author} <dev{author}@example.com> {time} +0000"
        );
        let _ = writeln!(out, "data {}\n{subject}", subject.len());
        for (i, p) in parents.iter().enumerate() {
            let _ = writeln!(out, "{} :{p}", if i == 0 { "from" } else { "merge" });
        }
        out.push('\n');
        if refname == "refs/heads/main" && mark.is_multiple_of(500) {
            stats.tags += 1;
            let _ = writeln!(out, "reset refs/tags/v{}\nfrom :{mark}\n", mark / 500);
        }
    }
    stats.branches += 1 + open.len();
    stats.commits = mark;

    let mut cmd = repo.git_exe().command(Some(repo.path()));
    cmd.args(["fast-import", "--quiet"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null());
    let mut child = cmd.spawn().expect("git fast-import");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(out.as_bytes())
        .unwrap();
    let status = child.wait().unwrap();
    assert!(status.success(), "git fast-import failed");
    // fast-import leaves loose refs; real repos keep them packed.
    repo.git(&["pack-refs", "--all"]);
    stats
}
