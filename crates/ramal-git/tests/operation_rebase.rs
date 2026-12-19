//! The operation in progress of Phase 2 (PRD 02, stories 49-53): rebases
//! of both backends, `git am`, a squash and a cherry-pick without commit,
//! read from the files git leaves, all made by real git in a `TestRepo`.
//! And "Continue with another message…", which keeps the author.

use std::path::Path;

use ramal_git::{Action, Operation, OperationKind, Repo, Reword, Step, editor_command};
use ramal_test_support::TestRepo;

fn open(t: &TestRepo) -> Repo {
    Repo::open(t.git_exe(), t.path()).unwrap()
}

/// `main` changes `f.txt`; `topic` changes it three times, with commits by
/// another author, and adds a file each time. `origin/main` is `main`.
fn rebase_repo() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("f.txt", "base\n");
    t.commit_all("base");
    t.git(&["checkout", "-q", "-b", "topic"]);
    for i in 1..=3 {
        t.write("f.txt", format!("topic {i}\n"));
        t.write(&format!("g{i}.txt"), "new\n");
        t.git(&["add", "-A"]);
        t.git(&[
            "commit",
            "-q",
            "--author",
            "Orig <orig@ramal.invalid>",
            "-m",
            &format!("topic {i}"),
        ]);
    }
    t.git(&["checkout", "-q", "main"]);
    t.write("f.txt", "main\n");
    t.commit_all("main work");
    t.remote_branch("main", "main");
    t.git(&["checkout", "-q", "topic"]);
    t
}

/// Runs git as the user would in a terminal, and expects it to stop.
fn stops(t: &TestRepo, args: &[&str]) {
    let mut cmd = t.git_exe().command(Some(t.path()));
    cmd.args(args).env("GIT_EDITOR", ":");
    assert!(t.git_exe().run(cmd).is_err(), "git {args:?} stops");
}

fn resolve(t: &TestRepo, r: &Repo) {
    t.write("f.txt", "resolved\n");
    r.run_action(&Action::MarkResolved {
        path: "f.txt".into(),
    })
    .unwrap();
}

fn last(t: &TestRepo, format: &str) -> String {
    t.git(&["log", "-1", &format!("--format={format}")])
        .trim_end()
        .to_string()
}

/// An editor that writes `text` over the file git gives it: what
/// `ramal --rebase-todo --message` does, with `cp`.
fn editor_with(t: &TestRepo, text: &str) -> String {
    let file = t.path().join(".git").join("TEST_EDITMSG");
    std::fs::write(&file, text).unwrap();
    editor_command(Path::new("cp"), &[file.to_str().unwrap()])
}

#[test]
fn a_rebase_stopped_on_a_conflict_says_branch_onto_and_step() {
    let t = rebase_repo();
    stops(&t, &["rebase", "origin/main"]);
    let r = open(&t);
    assert_eq!(
        r.operation().unwrap(),
        Some(Operation {
            kind: OperationKind::Rebase,
            subject: Some("topic".into()),
            target: Some("origin/main".into()),
            step: Some(Step {
                current: 1,
                total: 3
            }),
            editing: None,
            abort_only: false,
            reword: Some(Reword::Editor),
        })
    );
    assert_eq!(r.conflicts().unwrap(), ["f.txt"]);
}

#[test]
fn continue_skip_and_abort_drive_the_rebase_without_an_editor() {
    let t = rebase_repo();
    let before = t.rev_parse("topic");
    stops(&t, &["rebase", "origin/main"]);
    let r = open(&t);
    resolve(&t, &r);
    let kind = OperationKind::Rebase;
    // The second pick conflicts again: git stops at 2 of 3.
    assert!(r.run_action(&Action::Continue { kind }).is_err());
    assert_eq!(r.operation().unwrap().unwrap().step.unwrap().current, 2);
    // Its message, author and date are the original ones.
    assert_eq!(
        t.git(&["log", "-1", "--format=%s|%an", "HEAD"]).trim(),
        "topic 1|Orig"
    );
    assert!(r.run_action(&Action::Skip { kind }).is_err());
    assert_eq!(r.operation().unwrap().unwrap().step.unwrap().current, 3);
    r.run_action(&Action::Abort { kind }).unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(t.rev_parse("HEAD"), before);
    assert_eq!(t.git(&["symbolic-ref", "HEAD"]).trim(), "refs/heads/topic");
}

#[test]
fn a_rebase_stopped_by_edit_names_the_commit_and_rewords_it_by_amending() {
    let t = rebase_repo();
    // A rebase that does not conflict, with the first commit to edit.
    t.git(&["checkout", "-q", "-b", "clean", "topic"]);
    let mut cmd = t.git_exe().command(Some(t.path()));
    cmd.args(["rebase", "-i", "HEAD~2"])
        .env("GIT_SEQUENCE_EDITOR", "sed -i -e '1s/^pick/edit/'")
        .env("GIT_EDITOR", ":");
    t.git_exe().run(cmd).unwrap();
    let r = open(&t);
    let op = r.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::Rebase);
    assert_eq!(op.subject.as_deref(), Some("clean"));
    assert_eq!(op.editing.as_deref(), Some("topic 2"));
    assert_eq!(op.reword, Some(Reword::Amend));
    assert_eq!(r.proposed_message(&op).unwrap(), "topic 2\n");

    let file = r.write_message("#2 reworded\n\nbody\n").unwrap();
    r.run_action(&Action::AmendMessage {
        file: file.to_str().unwrap().into(),
    })
    .unwrap();
    r.run_action(&Action::Continue {
        kind: OperationKind::Rebase,
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(
        t.git(&["log", "-1", "--format=%B|%an", "HEAD~1"])
            .trim_end(),
        "#2 reworded\n\nbody\n|Orig"
    );
    assert_eq!(last(&t, "%s"), "topic 3");
}

#[test]
fn another_message_after_a_conflict_keeps_the_author() {
    let t = rebase_repo();
    stops(&t, &["rebase", "origin/main"]);
    let r = open(&t);
    resolve(&t, &r);
    let op = r.operation().unwrap().unwrap();
    assert_eq!(r.proposed_message(&op).unwrap(), "topic 1\n");
    let editor = editor_with(&t, "#1 is the issue\n\nsaid so\n");
    // The next pick conflicts: git stops again, with the first one done.
    assert!(
        r.run_action(&Action::ContinueEdited {
            kind: OperationKind::Rebase,
            editor,
        })
        .is_err()
    );
    assert_eq!(
        t.git(&["log", "-1", "--format=%B|%an"]).trim_end(),
        "#1 is the issue\n\nsaid so\n|Orig"
    );
}

#[test]
fn the_old_backend_looks_the_same_but_without_another_message() {
    let t = rebase_repo();
    stops(&t, &["-c", "rebase.backend=apply", "rebase", "origin/main"]);
    let r = open(&t);
    let op = r.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::Rebase);
    assert_eq!(op.subject.as_deref(), Some("topic"));
    assert_eq!(op.target.as_deref(), Some("origin/main"));
    assert_eq!(
        op.step,
        Some(Step {
            current: 1,
            total: 3
        })
    );
    assert_eq!(op.reword, None);
    resolve(&t, &r);
    assert!(
        r.run_action(&Action::Continue {
            kind: OperationKind::Rebase
        })
        .is_err()
    );
    assert_eq!(r.operation().unwrap().unwrap().step.unwrap().current, 2);
    r.run_action(&Action::Abort {
        kind: OperationKind::Rebase,
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
}

#[test]
fn a_detached_rebase_onto_a_hash_says_the_short_hash() {
    let t = rebase_repo();
    let onto = t.rev_parse("main");
    t.git(&["checkout", "-q", "--detach", "topic"]);
    stops(&t, &["rebase", &onto]);
    let op = open(&t).operation().unwrap().unwrap();
    assert_eq!(op.subject, None);
    assert_eq!(op.target.as_deref(), Some(&onto[..7]));
}

#[test]
fn git_am_applies_patches_n_of_m() {
    let t = rebase_repo();
    let dir = t.path().join(".git").join("patches");
    t.git(&[
        "format-patch",
        "-q",
        "-o",
        dir.to_str().unwrap(),
        "main..topic",
    ]);
    t.git(&["checkout", "-q", "main"]);
    let patches: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path().to_str().unwrap().to_string())
        .collect();
    let mut args = vec!["am", "-3"];
    args.extend(patches.iter().map(String::as_str));
    stops(&t, &args);
    let r = open(&t);
    let op = r.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::Am);
    assert_eq!(
        op.step,
        Some(Step {
            current: 1,
            total: 3
        })
    );
    assert_eq!(op.reword, None);
    assert!(OperationKind::Am.can_skip());
    // Skip leaves out the first patch; the rest go on top of main.
    assert!(
        r.run_action(&Action::Skip {
            kind: OperationKind::Am
        })
        .is_err()
    );
    assert_eq!(r.operation().unwrap().unwrap().step.unwrap().current, 2);
    r.run_action(&Action::Abort {
        kind: OperationKind::Am,
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(last(&t, "%s"), "main work");
}

/// `rebase_repo` on `main`: `topic` brings three commits that conflict.
fn squash_repo() -> TestRepo {
    let t = rebase_repo();
    t.git(&["checkout", "-q", "main"]);
    t
}

#[test]
fn a_squash_with_conflicts_continues_with_one_parent_and_a_clean_message() {
    let t = squash_repo();
    stops(&t, &["merge", "--squash", "--ff", "topic"]);
    let r = open(&t);
    let op = r.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::Squash);
    // Git's own message names no branch.
    assert_eq!(op.subject, None);
    assert_eq!(op.reword, Some(Reword::Editor));
    assert!(!OperationKind::Squash.can_skip());
    resolve(&t, &r);
    r.run_action(&Action::Continue {
        kind: OperationKind::Squash,
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    let message = last(&t, "%B");
    assert!(message.starts_with("Squashed commit of the following:"));
    assert!(!message.contains("# Conflicts"), "{message}");
    assert_eq!(last(&t, "%P").split_whitespace().count(), 1);
}

#[test]
fn a_squash_names_itself_with_the_first_line_ramal_wrote() {
    let t = squash_repo();
    stops(&t, &["merge", "--squash", "--ff", "topic"]);
    std::fs::write(
        t.path().join(".git/SQUASH_MSG"),
        "Squash de topic en main\n\n* topic 1\n",
    )
    .unwrap();
    let r = open(&t);
    let op = r.operation().unwrap().unwrap();
    assert_eq!(op.subject.as_deref(), Some("Squash de topic en main"));
    // What git would propose: SQUASH_MSG and MERGE_MSG, without comments.
    assert_eq!(
        r.proposed_message(&op).unwrap(),
        "Squash de topic en main\n\n* topic 1\n"
    );
    r.run_action(&Action::Abort {
        kind: OperationKind::Squash,
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(t.git(&["status", "--porcelain"]), "");
}

#[test]
fn a_clean_squash_is_in_progress_until_committed_and_leftovers_are_not() {
    let mut t = TestRepo::new();
    t.write("f.txt", "base\n");
    t.commit_all("base");
    t.git(&["checkout", "-q", "-b", "topic"]);
    t.write("g.txt", "new\n");
    t.commit_all("topic work");
    t.git(&["checkout", "-q", "main"]);
    t.git(&["merge", "--squash", "--ff", "topic"]);
    let r = open(&t);
    assert_eq!(
        r.operation().unwrap().map(|o| o.kind),
        Some(OperationKind::Squash)
    );
    // Unstaged by hand: SQUASH_MSG stays, but nothing waits for it.
    t.git(&["rm", "-q", "--cached", "g.txt"]);
    assert_eq!(r.operation().unwrap(), None);
}

#[test]
fn a_cherry_pick_without_commit_names_its_subject_and_commits_as_the_user() {
    let t = squash_repo();
    stops(&t, &["cherry-pick", "-n", "topic~2"]);
    let r = open(&t);
    let op = r.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::CherryPickNoCommit);
    assert_eq!(op.subject.as_deref(), Some("topic 1"));
    assert_eq!(op.reword, Some(Reword::Editor));
    assert!(!OperationKind::CherryPickNoCommit.can_skip());
    assert_eq!(r.proposed_message(&op).unwrap(), "topic 1\n");
    resolve(&t, &r);
    r.run_action(&Action::Continue {
        kind: OperationKind::CherryPickNoCommit,
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(last(&t, "%B|%an"), "topic 1\n|Ramal Test");
}

#[test]
fn a_leftover_merge_msg_is_nothing_in_progress() {
    let t = squash_repo();
    std::fs::write(t.path().join(".git/MERGE_MSG"), "left over\n").unwrap();
    assert_eq!(open(&t).operation().unwrap(), None);
}

#[test]
fn a_cherry_pick_without_commit_aborts_back_to_head() {
    let t = squash_repo();
    let head = t.rev_parse("HEAD");
    stops(&t, &["cherry-pick", "-n", "topic~2"]);
    let r = open(&t);
    r.run_action(&Action::Abort {
        kind: OperationKind::CherryPickNoCommit,
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(t.rev_parse("HEAD"), head);
    assert_eq!(t.git(&["status", "--porcelain"]), "");
}

#[test]
fn a_sequence_without_commit_from_the_terminal_can_only_be_aborted() {
    let t = squash_repo();
    let head = t.rev_parse("HEAD");
    stops(&t, &["cherry-pick", "-n", "main..topic"]);
    let r = open(&t);
    let op = r.operation().unwrap().unwrap();
    assert_eq!(op.kind, OperationKind::CherryPick);
    assert!(op.abort_only);
    assert_eq!(op.step, None);
    assert_eq!(op.reword, None);
    r.run_action(&Action::Abort {
        kind: OperationKind::CherryPick,
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(t.rev_parse("HEAD"), head);
}

#[test]
fn another_message_for_merge_squash_and_picks() {
    // Merge: two parents, the message as written, `#` lines too.
    let t = squash_repo();
    stops(&t, &["merge", "topic"]);
    let r = open(&t);
    resolve(&t, &r);
    let op = r.operation().unwrap().unwrap();
    assert_eq!(op.reword, Some(Reword::Editor));
    assert_eq!(r.proposed_message(&op).unwrap(), "Merge branch 'topic'\n");
    r.run_action(&Action::ContinueEdited {
        kind: OperationKind::Merge,
        editor: editor_with(&t, "Merged\n\n# kept\n"),
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(last(&t, "%B"), "Merged\n\n# kept");
    assert_eq!(last(&t, "%P").split_whitespace().count(), 2);

    // Squash: one parent.
    let t = squash_repo();
    stops(&t, &["merge", "--squash", "--ff", "topic"]);
    let r = open(&t);
    resolve(&t, &r);
    r.run_action(&Action::ContinueEdited {
        kind: OperationKind::Squash,
        editor: editor_with(&t, "Squashed by hand\n"),
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(last(&t, "%B"), "Squashed by hand");
    assert_eq!(last(&t, "%P").split_whitespace().count(), 1);

    // Cherry-pick: the author of the commit picked.
    let t = squash_repo();
    stops(&t, &["cherry-pick", "topic~2"]);
    let r = open(&t);
    resolve(&t, &r);
    r.run_action(&Action::ContinueEdited {
        kind: OperationKind::CherryPick,
        editor: editor_with(&t, "picked\n"),
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(last(&t, "%B|%an"), "picked\n|Orig");

    // Revert: of topic 2, on topic, where topic 3 changed the same line.
    let t = rebase_repo();
    stops(&t, &["revert", "--no-edit", "topic~1"]);
    let r = open(&t);
    resolve(&t, &r);
    r.run_action(&Action::ContinueEdited {
        kind: OperationKind::Revert,
        editor: editor_with(&t, "reverted\n"),
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(last(&t, "%B"), "reverted");

    // Cherry-pick without commit.
    let t = squash_repo();
    stops(&t, &["cherry-pick", "-n", "topic~2"]);
    let r = open(&t);
    resolve(&t, &r);
    r.run_action(&Action::ContinueEdited {
        kind: OperationKind::CherryPickNoCommit,
        editor: editor_with(&t, "mine\n"),
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(last(&t, "%B"), "mine");
}

#[test]
fn the_commands_of_the_new_kinds() {
    use OperationKind::*;
    let cases: [(Action, &[&str]); 8] = [
        (
            Action::Continue { kind: Rebase },
            &["-c", "core.commentChar=auto", "rebase", "--continue"],
        ),
        (
            Action::Skip { kind: Rebase },
            &["-c", "core.commentChar=auto", "rebase", "--skip"],
        ),
        (
            Action::Abort { kind: Am },
            &["-c", "core.commentChar=auto", "am", "--abort"],
        ),
        (
            Action::Continue { kind: Squash },
            &["commit", "--no-edit", "--cleanup=strip"],
        ),
        (
            Action::Abort {
                kind: CherryPickNoCommit,
            },
            &["reset", "--merge"],
        ),
        (
            Action::ContinueEdited {
                kind: Rebase,
                editor: ":".into(),
            },
            &[
                "-c",
                "core.commentChar=auto",
                "-c",
                "commit.cleanup=whitespace",
                "rebase",
                "--continue",
            ],
        ),
        (
            Action::ContinueEdited {
                kind: Merge,
                editor: ":".into(),
            },
            &["commit", "--cleanup=whitespace"],
        ),
        (
            Action::AmendMessage { file: "m".into() },
            &[
                "commit",
                "--amend",
                "--only",
                "--cleanup=whitespace",
                "-F",
                "m",
            ],
        ),
    ];
    for (a, expected) in cases {
        assert_eq!(a.args(), expected, "{a:?}");
    }
}

#[test]
fn the_editor_command_quotes_for_sh() {
    assert_eq!(
        editor_command(
            Path::new(r"C:\Program Files\Ramal's á\ramal.exe"),
            &["--rebase-todo", "--message", r"C:\r\.git\RAMAL_EDITMSG"]
        ),
        r"'C:\Program Files\Ramal'\''s á\ramal.exe' '--rebase-todo' '--message' 'C:\r\.git\RAMAL_EDITMSG'"
    );
}

/// Replaces `from` with `to` in a file of the git dir.
fn rewrite(t: &TestRepo, file: &str, from: &str, to: &str) {
    let path = t.path().join(".git").join(file);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains(from), "{file} has {from:?}: {text}");
    std::fs::write(&path, text.replace(from, to)).unwrap();
}

#[test]
fn the_commit_to_edit_is_named_by_head_whatever_the_format_of_done() {
    let t = rebase_repo();
    t.git(&["checkout", "-q", "-b", "clean", "topic"]);
    let mut cmd = t.git_exe().command(Some(t.path()));
    cmd.args(["rebase", "-i", "HEAD~2"])
        .env("GIT_SEQUENCE_EDITOR", "sed -i -e '1s/^pick/edit/'")
        .env("GIT_EDITOR", ":");
    t.git_exe().run(cmd).unwrap();
    let done = t.path().join(".git/rebase-merge/done");
    let head = t.rev_parse("HEAD");
    // Older git writes `edit <hash> <subject>`, newer `edit <hash> # <subject>`.
    for line in [
        format!("edit {head} topic 2\n"),
        format!("e {head} # topic 2\n"),
    ] {
        std::fs::write(&done, line).unwrap();
        let op = open(&t).operation().unwrap().unwrap();
        assert_eq!(op.editing.as_deref(), Some("topic 2"));
    }
    std::fs::write(&done, format!("pick {head} # topic 2\n")).unwrap();
    assert_eq!(open(&t).operation().unwrap().unwrap().editing, None);
}

#[test]
fn the_target_comes_from_the_reflog_of_the_old_backend_of_git_2_31() {
    let t = rebase_repo();
    stops(&t, &["-c", "rebase.backend=apply", "rebase", "origin/main"]);
    // git 2.31 writes `rebase: checkout <name>` with this backend.
    if !std::fs::read_to_string(t.path().join(".git/logs/HEAD"))
        .unwrap()
        .contains("rebase: checkout origin/main")
    {
        rewrite(&t, "logs/HEAD", "(start): checkout", ": checkout");
    }
    let op = open(&t).operation().unwrap().unwrap();
    assert_eq!(op.target.as_deref(), Some("origin/main"));
    // Without the line, the short hash.
    rewrite(&t, "logs/HEAD", ": checkout origin/main", ": moved");
    let op = open(&t).operation().unwrap().unwrap();
    assert_eq!(op.target, Some(t.rev_parse("origin/main")[..7].to_string()));
}
