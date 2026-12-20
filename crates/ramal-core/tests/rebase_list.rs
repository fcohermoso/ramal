//! The list of an interactive rebase (PRD 02, stories 61-68; ADR 0006):
//! groups, the combined message, what blocks the launch and the plan, as
//! tables over made-up commits; then real rebases in a `TestRepo`, where
//! git never asks for a message.

use ramal_core::rebase_list::{Group, Problem, RebaseList, Role, TodoAction, TodoLine};
use ramal_git::{Action, OperationKind, RebaseCommit, Repo, editor_command};
use ramal_test_support::{EPOCH, TestRepo};

use TodoAction::{Drop, Edit, Fixup, Pick, Reword, Squash};

/// Made-up commits `a`, `b`, `c`… with the message `<name>\n\n<name> body\n`.
fn list(n: usize) -> RebaseList {
    RebaseList::new(
        (0..n)
            .map(|i| {
                let name = char::from(b'a' + i as u8);
                RebaseCommit {
                    hash: format!("{name}{}", "0".repeat(39)),
                    parents: vec![],
                    author_name: "A".into(),
                    author_email: "a@ramal.invalid".into(),
                    author_time: 0,
                    author_date: "0 +0000".into(),
                    message: format!("{name}\n\n{name} body\n"),
                }
            })
            .collect(),
    )
}

fn with(actions: &[TodoAction]) -> RebaseList {
    let mut l = list(actions.len());
    for (i, a) in actions.iter().enumerate() {
        l.set_action(i, *a);
    }
    l
}

fn group(head: usize, members: &[usize]) -> Group {
    Group {
        head,
        members: members.to_vec(),
    }
}

#[test]
fn actions_come_from_their_first_letter() {
    for (key, action) in [
        ("p", Pick),
        ("R", Reword),
        ("e", Edit),
        ("s", Squash),
        ("f", Fixup),
        ("d", Drop),
    ] {
        assert_eq!(TodoAction::from_key(key), Some(action), "{key}");
    }
    assert_eq!(TodoAction::from_key("x"), None);
}

#[test]
fn squash_and_fixup_join_the_commit_above_them() {
    let cases: &[(&[TodoAction], &[Group], &[usize])] = &[
        (&[Pick, Pick], &[group(0, &[]), group(1, &[])], &[]),
        (&[Pick, Squash, Fixup], &[group(0, &[1, 2])], &[]),
        // A drop between them is not in the way.
        (&[Reword, Drop, Fixup], &[group(0, &[2])], &[]),
        (
            &[Edit, Squash, Pick, Fixup],
            &[group(0, &[1]), group(2, &[3])],
            &[],
        ),
        // Nothing above to join.
        (&[Squash, Pick], &[group(1, &[])], &[0]),
        (&[Drop, Fixup, Pick], &[group(2, &[])], &[1]),
        (&[Drop, Drop], &[], &[]),
    ];
    for (actions, groups, orphans) in cases {
        let (g, o) = with(actions).groups();
        assert_eq!(g, *groups, "{actions:?}");
        assert_eq!(o, *orphans, "{actions:?}");
    }
}

#[test]
fn each_row_has_its_role() {
    let l = with(&[Fixup, Pick, Squash, Drop]);
    assert_eq!(l.role(0), Role::Orphan);
    assert_eq!(l.role(1), Role::Head(group(1, &[2])));
    assert_eq!(l.role(2), Role::Member { head: 1 });
    assert_eq!(l.role(3), Role::Dropped);
    assert_eq!(l.counts(&group(1, &[2])), (1, 0));
}

#[test]
fn the_combined_message_is_the_head_and_each_squash() {
    let cases: &[(&[TodoAction], &str)] = &[
        (&[Pick, Squash], "a\n\na body\n\nb\n\nb body"),
        // Fixups add nothing.
        (&[Pick, Fixup, Squash], "a\n\na body\n\nc\n\nc body"),
        (&[Pick, Fixup], "a\n\na body\n"),
        (
            &[Edit, Squash, Squash],
            "a\n\na body\n\nb\n\nb body\n\nc\n\nc body",
        ),
    ];
    for (actions, message) in cases {
        let l = with(actions);
        let (g, _) = l.groups();
        assert_eq!(l.message(&g[0]), *message, "{actions:?}");
    }
}

#[test]
fn the_reword_of_the_head_starts_the_combined_message() {
    let mut l = with(&[Reword, Squash]);
    let g = l.groups().0.remove(0);
    // The reword is typed while the group has no squash yet.
    l.set_action(1, Pick);
    let alone = l.groups().0.remove(0);
    l.set_message(&alone, "new a\n");
    l.set_action(1, Squash);
    assert_eq!(l.message(&g), "new a\n\nb\n\nb body");
    assert!(!l.edited(&g));

    l.set_message(&g, "together\n");
    assert!(l.edited(&g));
    assert_eq!(l.message(&g), "together\n");
    l.reset_message(&g);
    assert_eq!(l.message(&g), "new a\n\nb\n\nb body");

    // The reword stays when the action goes and comes back.
    l.set_action(1, Pick);
    l.set_action(0, Pick);
    l.set_action(0, Reword);
    assert_eq!(l.message(&alone), "new a\n");
    assert!(l.edited(&alone));
    l.reset_message(&alone);
    assert_eq!(l.message(&alone), "a\n\na body\n");
    assert!(!l.edited(&alone));
}

#[test]
fn the_foot_says_what_blocks_and_what_not() {
    let empty = |l: &mut RebaseList| {
        let g = l.groups().0.remove(0);
        l.set_message(&g, "  \n");
    };
    let cases: Vec<(RebaseList, Vec<Problem>)> = vec![
        (with(&[Pick, Pick]), vec![Problem::Unchanged]),
        (with(&[Pick, Reword]), vec![]),
        (with(&[Squash, Pick]), vec![Problem::Orphan(0)]),
        (
            with(&[Drop, Fixup]),
            vec![Problem::Orphan(1), Problem::AllDropped],
        ),
        (with(&[Drop, Drop]), vec![Problem::AllDropped]),
        (
            {
                let mut l = with(&[Reword, Pick]);
                empty(&mut l);
                l
            },
            vec![Problem::EmptyMessage(0)],
        ),
        (
            {
                let mut l = with(&[Pick, Squash]);
                empty(&mut l);
                l
            },
            vec![Problem::EmptyMessage(0)],
        ),
        // An empty message does not matter where no new one is made.
        (
            {
                let mut l = with(&[Pick, Fixup]);
                empty(&mut l);
                l
            },
            vec![],
        ),
        (
            {
                let mut l = list(2);
                l.move_item(1, 0);
                l
            },
            vec![],
        ),
    ];
    for (l, problems) in cases {
        let actions: Vec<_> = l.items().iter().map(|i| i.action).collect();
        assert_eq!(l.problems(), problems, "{actions:?}");
        assert_eq!(
            l.can_launch(),
            !problems.iter().any(Problem::blocks),
            "{actions:?}"
        );
    }
    assert!(!Problem::AllDropped.blocks() && !Problem::Unchanged.blocks());
}

#[test]
fn moving_a_row_keeps_its_action() {
    let mut l = with(&[Pick, Fixup, Drop]);
    l.move_item(1, 2);
    let shown: Vec<_> = l
        .items()
        .iter()
        .map(|i| (i.commit.subject().to_string(), i.action))
        .collect();
    assert_eq!(
        shown,
        [
            ("a".to_string(), Pick),
            ("c".to_string(), Drop),
            ("b".to_string(), Fixup)
        ]
    );
    // Out of the list, nothing moves.
    l.move_item(0, 3);
    assert_eq!(l.items()[0].commit.subject(), "a");
}

#[test]
fn git_gets_only_pick_fixup_edit_and_drop() {
    let line = |verb, item, recommit| TodoLine {
        verb,
        item,
        recommit,
    };
    /// The actions, the lines git gets and the copies with a new message.
    type Case<'a> = (&'a [TodoAction], &'a [TodoLine], &'a [(usize, &'a str)]);
    let cases: &[Case] = &[
        (
            &[Pick, Drop, Edit],
            &[
                line("pick", 0, None),
                line("drop", 1, None),
                line("edit", 2, None),
            ],
            &[],
        ),
        (
            &[Reword, Pick],
            &[line("pick", 0, Some(0)), line("pick", 1, None)],
            &[(0, "a\n\na body\n")],
        ),
        // A fixup alone needs no new message.
        (
            &[Pick, Fixup],
            &[line("pick", 0, None), line("fixup", 1, None)],
            &[],
        ),
        (
            &[Edit, Squash, Fixup],
            &[
                line("edit", 0, Some(0)),
                line("fixup", 1, None),
                line("fixup", 2, None),
            ],
            &[(0, "a\n\na body\n\nb\n\nb body\n")],
        ),
    ];
    for (actions, todo, recommits) in cases {
        let plan = with(actions).plan();
        assert_eq!(plan.todo, *todo, "{actions:?}");
        let r: Vec<_> = plan
            .recommits
            .iter()
            .map(|(i, m)| (*i, m.as_str()))
            .collect();
        assert_eq!(r, *recommits, "{actions:?}");
    }
    let l = with(&[Reword, Fixup, Drop]);
    let zeros = "0".repeat(39);
    assert_eq!(
        l.plan().render(&l, &["new".into()]),
        format!("pick new\nfixup b{zeros}\ndrop c{zeros}\n")
    );
}

// --- Real rebases -------------------------------------------------------

/// `base`, then `main work` on main; `topic` (checked out) adds `a`, `b`,
/// `c` and `d`, a file each, with the author `Orig`.
fn topic_repo() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("base.txt", "base\n");
    t.commit_all("base");
    t.git(&["checkout", "-q", "-b", "topic"]);
    for name in ["a", "b", "c", "d"] {
        t.write(&format!("{name}.txt"), "new\n");
        t.git(&["add", "-A"]);
        t.git(&[
            "commit",
            "-q",
            "--author",
            "Orig <orig@ramal.invalid>",
            "-m",
            &format!("{name}\n\n{name} body"),
        ]);
    }
    t.checkout("main");
    t.write("m.txt", "main\n");
    t.commit_all("main work");
    t.checkout("topic");
    t
}

/// Launches the rebase of the list onto `onto` as Ramal does: the copies
/// with a new message, the list in `RAMAL_TODO`, and `cp` as the sequence
/// editor (the real `ramal --rebase-todo` is tested in the `ramal` crate).
fn launch(t: &TestRepo, onto: &str, list: &RebaseList) -> Result<(), ramal_git::ActionError> {
    let r = Repo::open(t.git_exe(), t.path()).unwrap();
    let todo = list.prepare(&r).unwrap();
    let file = r.write_todo(&todo).unwrap();
    let editor = editor_command(std::path::Path::new("cp"), &[file.to_str().unwrap()]);
    r.run_action(&Action::RebaseInteractive {
        base: Some(onto.to_string()),
        ignore_date: false,
        editor,
    })
    .map(|_| ())
}

fn rebase_list(t: &TestRepo, onto: &str) -> RebaseList {
    let r = Repo::open(t.git_exe(), t.path()).unwrap();
    RebaseList::new(r.rebase_commits(onto).unwrap())
}

#[test]
fn the_range_comes_oldest_first_with_its_author() {
    let t = topic_repo();
    let l = rebase_list(&t, "main");
    let subjects: Vec<_> = l.items().iter().map(|i| i.commit.subject()).collect();
    assert_eq!(subjects, ["a", "b", "c", "d"]);
    let a = &l.items()[0].commit;
    assert_eq!(a.message, "a\n\na body\n");
    assert_eq!(a.author_name, "Orig");
    assert_eq!(a.author_email, "orig@ramal.invalid");
    assert_eq!(a.parents, [t.rev_parse("topic~4")]);
    assert!(a.author_time > EPOCH);
}

#[test]
fn reword_squash_and_fixup_without_git_asking_for_a_message() {
    let t = topic_repo();
    let mut l = rebase_list(&t, "main");
    // a reworded; b squashed into it; c alone; d a fixup of c.
    l.set_action(0, Reword);
    let g = l.groups().0.remove(0);
    l.set_message(&g, "#1 new a\n\n# not a comment\nbody\n");
    l.set_action(1, Squash);
    l.set_action(3, Fixup);
    launch(&t, "main", &l).unwrap();

    let r = Repo::open(t.git_exe(), t.path()).unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(
        t.git(&["log", "--format=%B--%an", "main..topic"]),
        "c\n\nc body\n--Orig\n\
         #1 new a\n\n# not a comment\nbody\n\nb\n\nb body\n--Orig\n"
    );
    // Every file is there.
    for f in ["a.txt", "b.txt", "c.txt", "d.txt", "m.txt"] {
        assert!(t.path().join(f).exists(), "{f}");
    }
    // The author date stays.
    let date: i64 = t
        .git(&["log", "-1", "--format=%at", "topic~1"])
        .trim()
        .parse()
        .unwrap();
    assert!(date < EPOCH + 86_400, "{date}");
}

#[test]
fn a_reorder_and_drops() {
    let t = topic_repo();
    let mut l = rebase_list(&t, "main");
    l.move_item(3, 0);
    l.set_action(2, Drop);
    launch(&t, "main", &l).unwrap();
    assert_eq!(t.git(&["log", "--format=%s", "main..topic"]), "c\na\nd\n");
    assert!(!t.path().join("b.txt").exists());
}

#[test]
fn dropping_everything_leaves_the_branch_on_the_base() {
    let t = topic_repo();
    let mut l = rebase_list(&t, "main");
    for i in 0..l.len() {
        l.set_action(i, Drop);
    }
    assert_eq!(l.problems(), [Problem::AllDropped]);
    launch(&t, "main", &l).unwrap();
    assert_eq!(t.rev_parse("topic"), t.rev_parse("main"));
}

#[test]
fn an_edit_stops_the_rebase_on_its_commit() {
    let t = topic_repo();
    let mut l = rebase_list(&t, "main");
    l.set_action(1, Edit);
    launch(&t, "main", &l).unwrap();
    let r = Repo::open(t.git_exe(), t.path()).unwrap();
    let op = r.operation().unwrap().expect("stopped");
    assert_eq!(op.kind, OperationKind::Rebase);
    assert_eq!(op.editing.as_deref(), Some("b"));
    assert_eq!(t.git(&["log", "-1", "--format=%s"]), "b\n");
    r.run_action(&Action::Continue {
        kind: OperationKind::Rebase,
    })
    .unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(
        t.git(&["log", "--format=%s", "main..topic"]),
        "d\nc\nb\na\n"
    );
}

/// Continue as the bar of the operation does (PRD 02, "Decidido en el
/// corte 11"): with the exact message of the commit when Ramal knows it,
/// through the editor (here `cp`, as `ramal --rebase-todo --message`
/// copies it), plain `--continue` otherwise.
fn continue_rebase(r: &Repo) -> Result<String, ramal_git::ActionError> {
    let kind = OperationKind::Rebase;
    match r.rebase_stop_message().unwrap() {
        Some(m) => {
            let file = r.write_message(&m).unwrap();
            let editor = editor_command(std::path::Path::new("cp"), &[file.to_str().unwrap()]);
            r.run_action(&Action::ContinueEdited { kind, editor })
        }
        None => r.run_action(&Action::Continue { kind }),
    }
}

/// Resolves `f.txt` with `text` and continues.
fn resolve(t: &TestRepo, r: &Repo, text: &str) -> Result<String, ramal_git::ActionError> {
    t.write("f.txt", text);
    r.run_action(&Action::MarkResolved {
        path: "f.txt".into(),
    })
    .unwrap();
    continue_rebase(r)
}

/// `base`, then on `topic` the commits `subjects`, each writing `f.txt`
/// with its subject, but the first, which adds `g.txt`.
fn conflict_repo(subjects: &[&str]) -> TestRepo {
    let mut t = TestRepo::new();
    t.write("f.txt", "base\n");
    t.commit_all("base");
    t.git(&["checkout", "-q", "-b", "topic"]);
    for (i, s) in subjects.iter().enumerate() {
        if i == 0 {
            t.write("g.txt", "g\n");
        } else {
            t.write("f.txt", format!("{s}\n"));
        }
        t.commit_all(s);
    }
    t
}

/// Newer git (2.56) adds `# Conflicts:` to the message of a pick that
/// stops on a conflict, and `core.commentChar=auto` keeps it when the
/// message has lines that start with `#`: Continue gives git the message
/// itself.
#[test]
fn a_conflict_stops_the_rebase_and_the_new_message_stays() {
    let t = conflict_repo(&["g", "one", "two"]);
    let mut l = rebase_list(&t, "main");
    // two before one: two does not apply on g.
    l.move_item(2, 1);
    l.set_action(1, Reword);
    let g = l.groups().0.remove(1);
    l.set_message(&g, "# two, reworded\n");
    assert!(launch(&t, "main", &l).is_err());
    let r = Repo::open(t.git_exe(), t.path()).unwrap();
    let op = r.operation().unwrap().expect("stopped");
    assert_eq!(op.kind, OperationKind::Rebase);
    assert_eq!(
        t.git(&["diff", "--name-only", "--diff-filter=U"]),
        "f.txt\n"
    );
    // What "Continue with another message…" proposes, too.
    assert_eq!(r.proposed_message(&op).unwrap(), "# two, reworded\n");
    // `one` then conflicts too.
    assert!(resolve(&t, &r, "two\n").is_err());
    resolve(&t, &r, "one\n").unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(
        t.git(&["log", "--format=%B|", "main..topic"]),
        "one\n|\n# two, reworded\n|\ng\n|\n"
    );
}

/// A fixup that stops on a conflict: git's message is the comments of the
/// chain ("# This is a combination of 2 commits"), which `auto` keeps
/// with a `#` line in the message, in every version.
#[test]
fn a_fixup_that_conflicts_keeps_the_message_of_its_group() {
    let t = conflict_repo(&["head", "one", "two"]);
    let mut l = rebase_list(&t, "main");
    // two as a fixup of head: f.txt is base there.
    l.move_item(2, 1);
    l.set_action(0, Reword);
    let g = l.groups().0.remove(0);
    l.set_message(&g, "# head, reworded\n");
    l.set_action(1, Fixup);
    assert!(launch(&t, "main", &l).is_err());
    let r = Repo::open(t.git_exe(), t.path()).unwrap();
    assert_eq!(
        r.rebase_stop_message()
            .unwrap()
            .as_deref()
            .map(str::trim_end),
        Some("# head, reworded")
    );
    assert!(resolve(&t, &r, "two\n").is_err());
    resolve(&t, &r, "one\n").unwrap();
    assert_eq!(r.operation().unwrap(), None);
    assert_eq!(
        t.git(&["log", "--format=%B|", "main..topic"]),
        "one\n|\n# head, reworded\n|\n"
    );
    assert!(t.path().join("g.txt").exists());
}

/// Nothing staged, or not a rebase stopped in a pick, edit or fixup: git's
/// own message.
#[test]
fn without_something_to_commit_git_keeps_its_message() {
    let t = topic_repo();
    let r = Repo::open(t.git_exe(), t.path()).unwrap();
    assert_eq!(r.rebase_stop_message().unwrap(), None);
    let mut l = rebase_list(&t, "main");
    l.set_action(1, Edit);
    launch(&t, "main", &l).unwrap();
    // Stopped by edit, the commit made: nothing staged.
    assert_eq!(r.rebase_stop_message().unwrap(), None);
    continue_rebase(&r).unwrap();
    assert_eq!(r.operation().unwrap(), None);
}
