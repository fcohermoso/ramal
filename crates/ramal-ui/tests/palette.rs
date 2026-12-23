//! The palette of commands (PRD 02, stories 9-14): what it lists for the
//! window as it is, in which groups and order, how it filters, the five
//! recent commands kept in `state.json`, and the refs of "Go to Branch or
//! Tag…". All of it is decided on plain data, without a window.

use ramal_git::{GitRef, ObjectId, OperationKind, RefKind, Refs};
use ramal_ui::commands::{
    Availability, Blocked, Command, Facts, Group, Selected, TABLE, availability,
};
use ramal_ui::palette::{
    self, Heading, RECENT_LIMIT, RefChoice, ReviewChoice, Section, filter, filter_refs,
    filter_reviews, matches, recent, ref_choices, remember, review_choices, sections,
};

/// A tab with a repo open and nothing else going on.
fn repo_facts(selected: Option<Selected>) -> Facts {
    Facts {
        tabs: true,
        repo: true,
        remotes: true,
        pull: true,
        push: true,
        selected,
        ..Facts::default()
    }
}

fn headings(s: &[Section]) -> Vec<Heading> {
    s.iter().map(|s| s.heading).collect()
}

fn commands(s: &[Section]) -> Vec<Command> {
    s.iter()
        .flat_map(|s| s.rows.iter().map(|r| r.command))
        .collect()
}

fn listed(s: &[Section], c: Command) -> Option<Availability> {
    s.iter()
        .flat_map(|s| &s.rows)
        .find(|r| r.command == c)
        .map(|r| r.availability)
}

#[test]
fn without_a_repo_only_the_global_group_shows() {
    let s = sections(&Facts::default(), &[]);
    assert_eq!(headings(&s), [Heading::Group(Group::Global)]);
    // The preferences of View apply without a repo, but belong to it.
    assert_eq!(listed(&s, Command::ToggleGraphStyle), None);
    assert_eq!(
        listed(&s, Command::OpenFolder),
        Some(Availability::Available)
    );
    // Nothing to close, nothing to go to.
    assert_eq!(listed(&s, Command::CloseTab), None);
    assert_eq!(listed(&s, Command::NextTab), None);

    // Recent commands that need a repo do not show either.
    let s = sections(&Facts::default(), &[Command::Fetch, Command::OpenFolder]);
    assert_eq!(
        headings(&s),
        [Heading::Recent, Heading::Group(Group::Global)]
    );
    assert_eq!(s[0].rows.len(), 1);
    assert_eq!(s[0].rows[0].command, Command::OpenFolder);
}

#[test]
fn groups_come_in_order_and_rows_in_the_order_of_the_table() {
    let facts = Facts {
        operation: Some(OperationKind::Merge),
        conflicts: 0,
        ..repo_facts(Some(Selected::Commit))
    };
    let s = sections(&facts, &[]);
    assert_eq!(
        headings(&s),
        [
            Heading::Group(Group::Global),
            Heading::Group(Group::Repository),
            Heading::Group(Group::Commit),
            Heading::Group(Group::Operation),
            Heading::Group(Group::Review),
        ]
    );
    for section in &s {
        let Heading::Group(g) = section.heading else {
            unreachable!()
        };
        let order: Vec<Command> = TABLE
            .iter()
            .filter(|t| t.group == g)
            .map(|t| t.command)
            .filter(|c| section.rows.iter().any(|r| r.command == *c))
            .collect();
        let rows: Vec<Command> = section.rows.iter().map(|r| r.command).collect();
        assert_eq!(rows, order, "{g:?}");
        assert!(section.rows.iter().all(|r| r.command.group() == g));
    }
}

#[test]
fn only_the_groups_of_the_palette_show_and_never_the_palette_itself() {
    let facts = repo_facts(Some(Selected::Branch { current: false }));
    let s = sections(&facts, &[]);
    for c in commands(&s) {
        assert!(c.group().in_palette(), "{c:?}");
    }
    // A branch is selected, but its actions stay in its menu (story 11).
    assert_eq!(listed(&s, Command::CheckoutBranch), None);
    assert_eq!(listed(&s, Command::OpenCommandPalette), None);
    assert_eq!(listed(&s, Command::GoToRef), Some(Availability::Available));
}

#[test]
fn what_does_not_apply_is_left_out_and_what_waits_shows_why() {
    // No commit selected, no operation, no remotes.
    let facts = Facts {
        remotes: false,
        pull: false,
        push: false,
        busy: true,
        ..repo_facts(None)
    };
    let s = sections(&facts, &[]);
    assert!(!headings(&s).contains(&Heading::Group(Group::Commit)));
    assert!(!headings(&s).contains(&Heading::Group(Group::Operation)));
    assert_eq!(listed(&s, Command::Fetch), None);
    assert_eq!(listed(&s, Command::Pull), None);
    assert_eq!(listed(&s, Command::Refresh), Some(Availability::Available));

    let merge = Facts {
        operation: Some(OperationKind::Merge),
        conflicts: 2,
        ..repo_facts(Some(Selected::Commit))
    };
    let s = sections(&merge, &[]);
    assert_eq!(
        listed(&s, Command::CheckoutCommit),
        Some(Availability::Blocked(Blocked::Operation(
            OperationKind::Merge
        )))
    );
    assert_eq!(
        listed(&s, Command::ContinueOperation),
        Some(Availability::Blocked(Blocked::Conflicts(2)))
    );
    assert_eq!(
        listed(&s, Command::AbortOperation),
        Some(Availability::Available)
    );
    // A merge cannot be skipped.
    assert_eq!(listed(&s, Command::SkipOperation), None);

    // Each row says what the table says.
    for row in s.iter().flat_map(|s| &s.rows) {
        assert_eq!(row.availability, availability(row.command, &merge));
    }
}

#[test]
fn switching_tabs_needs_another_tab() {
    let one = repo_facts(None);
    let s = sections(&one, &[]);
    assert_eq!(listed(&s, Command::NextTab), None);
    let two = Facts {
        other_tabs: true,
        busy: true,
        ..one
    };
    let s = sections(&two, &[]);
    // Going to another tab never waits for the action of this one.
    assert_eq!(listed(&s, Command::NextTab), Some(Availability::Available));
    assert_eq!(
        listed(&s, Command::PreviousTab),
        Some(Availability::Available)
    );
}

#[test]
fn recent_commands_come_first_and_only_once() {
    let facts = repo_facts(Some(Selected::Commit));
    let s = sections(&facts, &[Command::CherryPick, Command::Refresh]);
    assert_eq!(s[0].heading, Heading::Recent);
    let first: Vec<Command> = s[0].rows.iter().map(|r| r.command).collect();
    assert_eq!(first, [Command::CherryPick, Command::Refresh]);
    let all = commands(&s);
    assert_eq!(
        all.iter().filter(|c| **c == Command::Refresh).count(),
        1,
        "a recent command is not repeated in its group"
    );
    // A recent command that does not apply now is left out.
    let s = sections(&repo_facts(None), &[Command::CherryPick, Command::Refresh]);
    let first: Vec<Command> = s[0].rows.iter().map(|r| r.command).collect();
    assert_eq!(first, [Command::Refresh]);
}

#[test]
fn the_last_five_are_remembered_by_name_newest_first() {
    let mut names = Vec::new();
    for c in [
        Command::Refresh,
        Command::Fetch,
        Command::Pull,
        Command::Push,
        Command::CherryPick,
        Command::Revert,
    ] {
        remember(&mut names, c);
    }
    assert_eq!(names.len(), RECENT_LIMIT);
    assert_eq!(
        recent(&names),
        [
            Command::Revert,
            Command::CherryPick,
            Command::Push,
            Command::Pull,
            Command::Fetch
        ]
    );
    // Again: moves to the front, once.
    remember(&mut names, Command::Pull);
    assert_eq!(
        recent(&names),
        [
            Command::Pull,
            Command::Revert,
            Command::CherryPick,
            Command::Push,
            Command::Fetch
        ]
    );
    assert_eq!(names[0], "ramal::Pull");
    // A name that is no longer a command is dropped.
    let old = vec!["ramal::Gone".to_string(), "ramal::Fetch".to_string()];
    assert_eq!(recent(&old), [Command::Fetch]);
}

#[test]
fn the_filter_looks_in_both_labels_and_the_keywords() {
    let facts = Facts {
        operation: Some(OperationKind::CherryPick),
        ..repo_facts(Some(Selected::Commit))
    };
    let all = sections(&facts, &[]);
    let found = |q: &str| commands(&filter(&all, q));

    // The git name, in English.
    assert!(found("cherry-pick").contains(&Command::CherryPick));
    // The Spanish label, without minding case or accents.
    assert!(found("PESTANA").contains(&Command::CloseTab));
    assert!(found("preferencias").contains(&Command::OpenPreferences));
    // The English label.
    assert!(found("close tab").contains(&Command::CloseTab));
    // Every word, anywhere.
    assert_eq!(found("copy hash"), [Command::CopyCommitHash]);
    assert!(found("zzz").is_empty());
    // Nothing typed: everything, in its groups.
    assert_eq!(filter(&all, "  "), all);
    // Groups without rows go.
    let s = filter(&all, "abort");
    assert_eq!(headings(&s), [Heading::Group(Group::Operation)]);
}

#[test]
fn matching_ignores_case_and_accents_and_needs_every_word() {
    assert!(matches("árbol", &["Arbol"]));
    assert!(matches("ARBOL", &["el árbol"]));
    assert!(matches("rama nue", &["Crear rama", "nueva"]));
    assert!(!matches("rama vieja", &["Crear rama", "nueva"]));
    assert!(matches("", &["x"]));
}

fn id(n: u8) -> ObjectId {
    ObjectId::from_hex(format!("{n:040x}").as_bytes()).unwrap()
}

fn git_ref(kind: RefKind, name: &str, n: u8) -> GitRef {
    GitRef {
        kind,
        name: name.to_string(),
        target: id(n),
    }
}

#[test]
fn go_to_a_ref_offers_branches_remote_branches_and_tags_as_shown() {
    let refs = Refs {
        head: Some(id(1)),
        head_branch: Some("main".to_string()),
        refs: vec![
            git_ref(RefKind::Branch, "feature", 2),
            git_ref(RefKind::Branch, "main", 1),
            git_ref(RefKind::RemoteHead, "origin/HEAD", 1),
            git_ref(RefKind::Remote, "origin/main", 1),
            git_ref(RefKind::Tag, "v1.0", 3),
        ],
    };
    let all = ref_choices(&refs, true, true);
    let names: Vec<(RefKind, &str)> = all.iter().map(|c| (c.kind, c.name.as_str())).collect();
    assert_eq!(
        names,
        [
            (RefKind::Branch, "main"),
            (RefKind::Branch, "feature"),
            (RefKind::Remote, "origin/main"),
            (RefKind::Tag, "v1.0"),
        ],
        "the current branch first, then git's order; origin/HEAD is not a ref to go to"
    );
    assert_eq!(all[1].target, id(2));

    let hidden = ref_choices(&refs, false, false);
    assert!(
        hidden.iter().all(|c| c.kind == RefKind::Branch),
        "{hidden:?}"
    );

    let found: Vec<String> = filter_refs(&all, "MAIN")
        .into_iter()
        .map(|c: RefChoice| c.name)
        .collect();
    assert_eq!(found, ["main", "origin/main"]);
}

#[test]
fn every_group_of_the_palette_has_its_place() {
    for g in TABLE.iter().map(|s| s.group).filter(|g| g.in_palette()) {
        assert!(palette::ORDER.contains(&g), "{g:?}");
    }
}

mod support;
use support::*;

/// `main` and `topic`, one commit each over `base`.
fn branched() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("f.txt", "base\n");
    t.commit_all("base");
    t.git(&["checkout", "-q", "-b", "topic"]);
    t.write("f.txt", "topic\n");
    t.commit_all("topic work");
    t.git(&["checkout", "-q", "main"]);
    t.write("g.txt", "main\n");
    t.commit_all("main work");
    t
}

fn open_palette(cx: &mut TestAppContext, o: &Open) {
    act(cx, o, |w, cx| w.press("ctrl-shift-p", cx));
    wait_until(cx, o, "the palette", |w, _| w.try_find("palette").is_some());
}

#[gpui_kit::test]
fn the_palette_launches_a_command_and_remembers_it(cx: &mut TestAppContext) {
    let t = branched();
    let o = open(cx, t.path());
    let v = view(&o, cx);
    wait_until(cx, &o, "the rows", |w, _| {
        w.try_find(("row", 0usize)).is_some()
    });

    open_palette(cx, &o);
    act(cx, &o, |w, _| {
        assert!(w.try_find("palette:ramal::Refresh").is_some());
        assert!(
            w.try_find("palette:ramal::OpenCommandPalette").is_none(),
            "never itself"
        );
    });
    act(cx, &o, |w, cx| w.input("first parent", cx));
    act(cx, &o, |w, _| {
        assert!(w.try_find("palette:ramal::Refresh").is_none(), "filtered");
        assert!(w.try_find("palette:ramal::ToggleFirstParent").is_some());
    });
    act(cx, &o, |w, cx| w.press("enter", cx));
    wait_until(cx, &o, "the palette to close", |w, _| {
        w.try_find("palette").is_none()
    });
    v.read_with(cx, |v, _| assert!(v.config().history.first_parent));
    assert_eq!(o.store.load().recent_commands, ["ramal::ToggleFirstParent"]);

    // Next time it comes first.
    open_palette(cx, &o);
    act(cx, &o, |w, _| {
        assert!(w.try_find("palette:ramal::ToggleFirstParent").is_some());
    });
}

#[gpui_kit::test]
fn go_to_a_branch_selects_its_commit(cx: &mut TestAppContext) {
    let t = branched();
    let o = open(cx, t.path());
    let v = view(&o, cx);
    wait_until(cx, &o, "the rows", |w, _| {
        w.try_find(("row", 1usize)).is_some()
    });

    open_palette(cx, &o);
    act(cx, &o, |w, cx| w.input("go to branch", cx));
    act(cx, &o, |w, cx| w.press("enter", cx));
    wait_until(cx, &o, "the refs", |w, _| {
        w.try_find("palette-refs").is_some()
    });
    act(cx, &o, |w, _| {
        assert!(w.try_find("palette-ref:main").is_some());
        assert!(w.try_find("palette-ref:topic").is_some());
    });
    act(cx, &o, |w, cx| w.input("topic", cx));
    act(cx, &o, |w, cx| w.press("enter", cx));
    wait_until(cx, &o, "the palette to close", |w, _| {
        w.try_find("palette-refs").is_none()
    });
    let topic = t.rev_parse("topic");
    v.read_with(cx, |v, _| {
        // Selected and centred, without its detail (PRD 02, corte 3).
        let Some(ramal_ui::DetailTarget::Commit(row)) = v.selected_row() else {
            panic!("no row selected");
        };
        assert_eq!(v.open_detail(), None);
        assert_eq!(v.commit_id(row).map(|id| id.to_string()), Some(topic));
        assert_eq!(v.selected_subject().as_deref(), Some("topic work"));
    });

    // The commit selected has its group in the palette (filtered, as the
    // list only draws the rows in view).
    open_palette(cx, &o);
    act(cx, &o, |w, cx| w.input("cherry", cx));
    act(cx, &o, |w, _| {
        assert!(w.try_find("palette:ramal::CherryPick").is_some());
    });
}

/// The three code review commands of the palette (PRD 03, stories 11-13).
const REVIEWS: [Command; 3] = [
    Command::ResumeReview,
    Command::EndReviewFrom,
    Command::EndAllReviews,
];

#[test]
fn the_review_commands_are_dimmed_without_reviews() {
    let none = repo_facts(None);
    let s = sections(&none, &[]);
    for c in REVIEWS {
        assert_eq!(c.group(), Group::Review);
        assert_eq!(
            listed(&s, c),
            Some(Availability::Blocked(Blocked::NoReviews)),
            "{c:?}"
        );
    }

    // With one, whatever else goes on: they only change state.json.
    let busy = Facts {
        reviews: 1,
        busy: true,
        operation: Some(OperationKind::Rebase),
        ..repo_facts(None)
    };
    let s = sections(&busy, &[]);
    for c in REVIEWS {
        assert_eq!(listed(&s, c), Some(Availability::Available), "{c:?}");
    }
    // Without a repo, not at all.
    for c in REVIEWS {
        assert_eq!(
            availability(c, &Facts::default()),
            Availability::NotApplicable
        );
    }
}

fn oid(c: char) -> ObjectId {
    ObjectId::from_hex(c.to_string().repeat(40).as_bytes()).unwrap()
}

fn reviews() -> std::collections::BTreeMap<String, ramal_core::review::Review> {
    use ramal_core::review::{Review, ReviewId};
    let files = |n: usize| (0..n).map(|i| format!("f{i}")).collect::<Vec<_>>();
    let mut commit = Review::start(
        ReviewId::Commit(oid('a')),
        &files(12),
        vec!["Fix the parser".into()],
        100,
    );
    for f in ["f0", "f1", "f2"] {
        commit.mark(f, 200);
    }
    let compare = Review::start(
        ReviewId::Compare {
            from: oid('b'),
            to: oid('c'),
        },
        &files(2),
        vec!["Old work".into(), "New work".into()],
        300,
    );
    [commit, compare]
        .into_iter()
        .map(|r| (r.key(), r))
        .collect()
}

#[test]
fn the_reviews_list_newest_first_with_hashes_subjects_and_progress() {
    let all = review_choices(&reviews());
    let names: Vec<&str> = all.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["bbbbbbbb ↔ cccccccc", "aaaaaaaa"]);
    let ReviewChoice {
        subjects,
        done,
        total,
        last_active,
        ..
    } = &all[1];
    assert_eq!(subjects, &["Fix the parser"]);
    assert_eq!((*done, *total, *last_active), (3, 12, 200));
    assert_eq!(all[0].subjects, ["Old work", "New work"]);
    assert_eq!(all[0].key, format!("{}..{}", oid('b'), oid('c')));
}

#[test]
fn the_reviews_filter_by_hash_and_subject() {
    let all = review_choices(&reviews());
    let found = |q: &str| -> Vec<String> {
        filter_reviews(&all, q)
            .into_iter()
            .map(|c| c.name)
            .collect()
    };
    assert_eq!(found("parser"), ["aaaaaaaa"]);
    // Either subject of a comparison, and any hash, longer than shown too.
    assert_eq!(found("new"), ["bbbbbbbb ↔ cccccccc"]);
    assert_eq!(found(&"c".repeat(12)), ["bbbbbbbb ↔ cccccccc"]);
    assert_eq!(found("AAAA fix"), ["aaaaaaaa"]);
    assert!(found("zzz").is_empty());
    assert_eq!(found("").len(), 2);
}

/// PRD 05, story 15: the copy of the Store has no such command. Installing
/// belongs to the note of a newer version.
#[test]
fn looking_for_updates_is_only_in_a_copy_that_updates_itself() {
    let list = |updates| {
        let facts = Facts {
            updates,
            busy: true,
            ..repo_facts(None)
        };
        sections(&facts, &[Command::InstallUpdate])
    };
    let s = list(true);
    assert_eq!(
        listed(&s, Command::CheckForUpdates),
        Some(Availability::Available)
    );
    assert_eq!(listed(&s, Command::InstallUpdate), None);
    for query in ["update", "actualizar", "version", "buscar actualizaciones"] {
        assert!(
            commands(&filter(&s, query)).contains(&Command::CheckForUpdates),
            "{query}"
        );
    }
    let s = list(false);
    assert_eq!(listed(&s, Command::CheckForUpdates), None);
    assert_eq!(listed(&s, Command::InstallUpdate), None);
}
