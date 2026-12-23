//! The table of commands (ADR 0005, PRD 02 story 15): every command is a
//! gpui action with a label in both languages, every entry of the menus of
//! a row is a command of the table, and what can run is decided on plain
//! facts, so a command that waits gives one reason everywhere.

mod support;
use support::*;

use std::collections::HashSet;

use ramal_git::OperationKind;
use ramal_ui::commands::{
    Availability, Blocked, Command, Entry, Facts, Group, PullRequestFacts, RemoteFacts, RowMenu,
    Selected, TABLE, availability,
};
use ramal_ui::i18n::messages;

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

fn blocked(b: Blocked) -> Availability {
    Availability::Blocked(b)
}

#[test]
fn each_command_is_in_the_table_once_with_its_own_action() {
    let commands: HashSet<Command> = TABLE.iter().map(|s| s.command).collect();
    assert_eq!(commands.len(), TABLE.len(), "a command twice");
    let names: HashSet<&str> = TABLE.iter().map(|s| s.command.action().name()).collect();
    assert_eq!(names.len(), TABLE.len(), "two commands share an action");
    for s in TABLE {
        let action = s.command.action();
        assert_eq!(Command::of_action(action.as_ref()), Some(s.command));
        assert!(action.name().starts_with("ramal::"), "{}", action.name());
        assert_eq!(s.command.spec().label, s.label);
    }
}

#[test]
fn each_command_has_a_label_in_both_languages_and_keywords() {
    for locale in ["en", "es"] {
        let texts: HashSet<String> = messages(locale).into_iter().map(|(k, _)| k).collect();
        for s in TABLE {
            assert!(
                texts.contains(s.label),
                "{:?}: no {} in {locale}",
                s.command,
                s.label
            );
        }
    }
    for s in TABLE {
        assert!(!s.keywords.is_empty(), "{:?} has no keywords", s.command);
    }
}

#[test]
fn each_entry_of_a_row_menu_is_a_command_of_the_table() {
    for menu in RowMenu::ALL {
        let entries = menu.entries();
        assert!(!entries.is_empty(), "{menu:?}");
        for e in entries {
            if let Entry::Command(c) | Entry::IfApplicable(c) = e {
                assert!(TABLE.iter().any(|s| s.command == *c), "{menu:?}: {c:?}");
                assert!(
                    !c.group().in_palette() || c.group() == Group::Commit,
                    "{c:?}"
                );
            }
        }
    }
}

#[test]
fn the_palette_lists_the_global_repository_commit_operation_and_review_groups() {
    let listed: HashSet<Group> = TABLE
        .iter()
        .map(|s| s.group)
        .filter(|g| g.in_palette())
        .collect();
    assert_eq!(
        listed,
        HashSet::from([
            Group::Global,
            Group::Repository,
            Group::Commit,
            Group::Operation,
            Group::Review
        ])
    );
}

#[test]
fn without_a_repo_only_the_global_commands_apply() {
    let none = Facts::default();
    for s in TABLE {
        let a = availability(s.command, &none);
        let expected = match s.command {
            Command::CloseTab
            | Command::NextTab
            | Command::PreviousTab
            | Command::GoToRef
            | Command::ResumeReview
            | Command::EndReviewFrom
            // Only in a copy that updates itself (PRD 05).
            | Command::CheckForUpdates
            | Command::InstallUpdate => Availability::NotApplicable,
            // The preferences of the app that View changes.
            _ if s.command.app_wide() => Availability::Available,
            Command::ToggleShortcodes | Command::ToggleMarkdown => Availability::Available,
            _ if s.group == Group::Global => Availability::Available,
            _ => Availability::NotApplicable,
        };
        assert_eq!(a, expected, "{:?}", s.command);
    }
    let tabs = Facts {
        tabs: true,
        ..Facts::default()
    };
    assert_eq!(
        availability(Command::CloseTab, &tabs),
        Availability::Available
    );
}

#[test]
fn the_commands_of_a_row_need_their_row_selected() {
    let facts = repo_facts(None);
    for c in [
        Command::CheckoutCommit,
        Command::CopyCommitHash,
        Command::RenameBranch,
        Command::DeleteTag,
        Command::PopStash,
        Command::StashChanges,
    ] {
        assert_eq!(
            availability(c, &facts),
            Availability::NotApplicable,
            "{c:?}"
        );
    }
    let tag = repo_facts(Some(Selected::Tag));
    assert_eq!(
        availability(Command::CheckoutCommit, &tag),
        Availability::NotApplicable
    );
    assert_eq!(
        availability(Command::DeleteTag, &tag),
        Availability::Available
    );
}

#[test]
fn writes_wait_for_the_operation_in_progress_and_then_for_the_action_that_runs() {
    let merge = Facts {
        operation: Some(OperationKind::Merge),
        ..repo_facts(Some(Selected::Commit))
    };
    let waits = blocked(Blocked::Operation(OperationKind::Merge));
    for c in [
        Command::CheckoutCommit,
        Command::CherryPick,
        Command::Revert,
        Command::MergeCommit,
        Command::ResetToCommit,
        Command::Pull,
    ] {
        assert_eq!(availability(c, &merge), waits, "{c:?}");
    }
    for c in [
        Command::AddTag,
        Command::CreateBranch,
        Command::CopyCommitHash,
        Command::Push,
    ] {
        assert_eq!(availability(c, &merge), Availability::Available, "{c:?}");
    }

    // The operation is said first; copying never waits.
    let busy = Facts {
        busy: true,
        ..merge
    };
    assert_eq!(availability(Command::CheckoutCommit, &busy), waits);
    assert_eq!(availability(Command::AddTag, &busy), blocked(Blocked::Busy));
    assert_eq!(
        availability(Command::CopyCommitSubject, &busy),
        Availability::Available
    );
    assert_eq!(
        availability(Command::Refresh, &busy),
        Availability::Available
    );
}

#[test]
fn branches_tags_and_remote_branches_offer_what_applies() {
    let current = repo_facts(Some(Selected::Branch { current: true }));
    let other = repo_facts(Some(Selected::Branch { current: false }));
    for c in [Command::CheckoutBranch, Command::MergeBranch] {
        assert_eq!(
            availability(c, &current),
            Availability::NotApplicable,
            "{c:?}"
        );
        assert_eq!(availability(c, &other), Availability::Available, "{c:?}");
    }
    assert_eq!(
        availability(Command::RenameBranch, &current),
        Availability::Available
    );

    let no_remotes = Facts {
        remotes: false,
        ..other
    };
    assert_eq!(
        availability(Command::PushBranch, &no_remotes),
        Availability::NotApplicable
    );
    let tag = Facts {
        remotes: false,
        ..repo_facts(Some(Selected::Tag))
    };
    assert_eq!(
        availability(Command::PushTag, &tag),
        Availability::NotApplicable
    );

    let remote = |r: Option<RemoteFacts>| repo_facts(Some(Selected::Remote { remote: r }));
    let unknown = remote(None);
    assert_eq!(
        availability(Command::CheckoutRemoteBranch, &unknown),
        Availability::Available
    );
    assert_eq!(
        availability(Command::CopyBranchName, &unknown),
        Availability::Available
    );
    for c in [
        Command::DeleteRemoteBranch,
        Command::FetchIntoBranch,
        Command::PullIntoCurrent,
    ] {
        assert_eq!(
            availability(c, &unknown),
            Availability::NotApplicable,
            "{c:?}"
        );
    }
    let known = remote(Some(RemoteFacts::default()));
    assert_eq!(
        availability(Command::DeleteRemoteBranch, &known),
        Availability::Available
    );
    assert_eq!(
        availability(Command::FetchIntoBranch, &known),
        Availability::NotApplicable
    );
    let detached = remote(Some(RemoteFacts {
        fetch_into: true,
        detached: true,
    }));
    assert_eq!(
        availability(Command::FetchIntoBranch, &detached),
        Availability::Available
    );
    assert_eq!(
        availability(Command::PullIntoCurrent, &detached),
        Availability::NotApplicable
    );
}

#[test]
fn the_uncommitted_changes_offer_what_there_is_to_do() {
    let changes = |tracked, untracked| Facts {
        tracked,
        untracked,
        ..repo_facts(Some(Selected::Uncommitted))
    };
    let only_untracked = changes(0, 2);
    assert_eq!(
        availability(Command::StashChanges, &only_untracked),
        Availability::Available
    );
    assert_eq!(
        availability(Command::ResetChanges, &only_untracked),
        Availability::NotApplicable
    );
    assert_eq!(
        availability(Command::CleanUntracked, &only_untracked),
        Availability::Available
    );
    assert_eq!(
        availability(Command::CleanUntracked, &changes(1, 0)),
        Availability::NotApplicable
    );

    // Clean does not wait for the operation: nothing of it is untracked.
    let merge = Facts {
        operation: Some(OperationKind::Merge),
        ..changes(1, 1)
    };
    let waits = blocked(Blocked::Operation(OperationKind::Merge));
    assert_eq!(availability(Command::StashChanges, &merge), waits);
    assert_eq!(availability(Command::ResetChanges, &merge), waits);
    assert_eq!(
        availability(Command::CleanUntracked, &merge),
        Availability::Available
    );
}

#[test]
fn the_operation_in_progress_continues_once_its_conflicts_are_resolved() {
    let none = repo_facts(None);
    for c in [
        Command::ContinueOperation,
        Command::SkipOperation,
        Command::AbortOperation,
    ] {
        assert_eq!(availability(c, &none), Availability::NotApplicable, "{c:?}");
    }
    let merge = Facts {
        operation: Some(OperationKind::Merge),
        conflicts: 2,
        ..none
    };
    assert_eq!(
        availability(Command::ContinueOperation, &merge),
        blocked(Blocked::Conflicts(2))
    );
    assert_eq!(
        availability(Command::SkipOperation, &merge),
        Availability::NotApplicable
    );
    assert_eq!(
        availability(Command::AbortOperation, &merge),
        Availability::Available
    );
    let pick = Facts {
        operation: Some(OperationKind::CherryPick),
        conflicts: 0,
        ..merge
    };
    assert_eq!(
        availability(Command::ContinueOperation, &pick),
        Availability::Available
    );
    assert_eq!(
        availability(Command::SkipOperation, &pick),
        Availability::Available
    );
}

/// The options of View (PRD 02, stories 18-23): in the table, in the
/// palette's Repository group, and they change what the tab loads, not the
/// repo, so they never wait.
const VIEW_OPTIONS: [Command; 7] = [
    Command::ToggleTags,
    Command::ToggleStashes,
    Command::ToggleRemoteHead,
    Command::OrderByCommitDate,
    Command::OrderByAuthorDate,
    Command::OrderTopologically,
    Command::ToggleFirstParent,
];

#[test]
fn the_options_of_view_need_a_repo_and_never_wait() {
    for c in VIEW_OPTIONS {
        assert!(TABLE.iter().any(|s| s.command == c), "{c:?}");
        assert_eq!(c.group(), Group::Repository, "{c:?}");
        assert_eq!(
            availability(c, &Facts::default()),
            Availability::NotApplicable,
            "{c:?}"
        );
        let stuck = Facts {
            busy: true,
            operation: Some(OperationKind::Merge),
            conflicts: 1,
            ..repo_facts(None)
        };
        assert_eq!(availability(c, &stuck), Availability::Available, "{c:?}");
    }
}

#[test]
fn how_messages_show_is_a_preference_of_the_app() {
    for c in [Command::ToggleShortcodes, Command::ToggleMarkdown] {
        assert!(TABLE.iter().any(|s| s.command == c), "{c:?}");
        assert_eq!(c.group(), Group::Repository, "{c:?}");
        assert!(c.app_wide(), "{c:?}");
        assert_eq!(
            availability(c, &Facts::default()),
            Availability::Available,
            "{c:?}"
        );
        let stuck = Facts {
            busy: true,
            operation: Some(OperationKind::Merge),
            ..repo_facts(None)
        };
        assert_eq!(availability(c, &stuck), Availability::Available, "{c:?}");
    }
    for c in VIEW_OPTIONS {
        assert!(!c.app_wide(), "{c:?}");
    }
}

#[test]
fn origin_head_only_offers_its_name() {
    assert_eq!(
        RowMenu::RemoteHead.entries(),
        &[Entry::Command(Command::CopyBranchName)]
    );
    let head = repo_facts(Some(Selected::RemoteHead));
    assert_eq!(
        availability(Command::CopyBranchName, &head),
        Availability::Available
    );
    assert_eq!(
        availability(Command::CheckoutRemoteBranch, &head),
        Availability::NotApplicable
    );
}

/// `main` and `topic` change `f.txt` each their own way.
fn diverged() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("f.txt", "base\n");
    t.commit_all("base");
    t.git(&["checkout", "-q", "-b", "topic"]);
    t.write("f.txt", "topic\n");
    t.commit_all("topic work");
    t.git(&["checkout", "-q", "main"]);
    t.write("f.txt", "main\n");
    t.commit_all("main work");
    t
}

#[gpui_kit::test]
fn a_command_that_waits_says_why_in_its_menu_and_when_its_action_arrives(cx: &mut TestAppContext) {
    let t = diverged();
    let mut cmd = t.git_exe().command(Some(t.path()));
    cmd.args(["merge", "topic"]);
    assert!(t.git_exe().run(cmd).is_err(), "the merge stops");
    let o = open(cx, t.path());
    let v = view(&o, cx);
    wait_until(cx, &o, "the bar", |w, _| {
        w.try_find("operation-bar").is_some()
    });

    // The menu selects the row, and its entry says why in its tooltip.
    settle(cx, &o);
    act(cx, &o, |w, cx| w.right_click(("row", 0usize), cx));
    wait_for_menu(cx, &o);
    act(cx, &o, |w, cx| {
        let entry = w.within("popup-menu").find_by_label("Checkout…");
        assert_eq!(entry.disabled(), Some(true));
        assert!(
            w.try_find("blocked:Checkout…").is_some(),
            "with its tooltip"
        );
        assert!(w.try_find("command-blocked").is_none());
        w.within("popup-menu").press("escape", cx);
    });
    wait_until(cx, &o, "the menu to close", |w, _| {
        w.try_find("popup-menu").is_none()
    });
    v.read_with(cx, |v, _| {
        assert_eq!(
            v.command_facts().selected,
            Some(Selected::Commit),
            "the right click selects the row"
        );
        // What the tooltip and the note say.
        assert_eq!(
            availability(Command::CheckoutCommit, &v.command_facts()),
            blocked(Blocked::Operation(OperationKind::Merge))
        );
    });

    // Its action, as a shortcut sends it: no dialog, and the same reason.
    act(cx, &o, |w, cx| {
        w.dispatch_action(Command::CheckoutCommit.action(), cx)
    });
    wait_until(cx, &o, "the reason", |w, _| {
        w.try_find("command-blocked").is_some()
    });
    act(cx, &o, |w, _| assert!(w.try_find("dialog").is_none()));

    // An action that does not wait runs on the selection.
    act(cx, &o, |w, cx| {
        w.dispatch_action(Command::AddTag.action(), cx)
    });
    act(cx, &o, |w, _| assert!(w.try_find("dialog").is_some()));
}

#[test]
fn moving_from_the_detail_needs_a_detail_open_and_never_waits() {
    let moves = [
        Command::SelectPreviousRow,
        Command::SelectNextRow,
        Command::GoToChild,
        Command::GoToParent,
        Command::GoToOtherChild,
        Command::GoToSecondParent,
    ];
    let closed = repo_facts(None);
    let open = Facts {
        detail: true,
        busy: true,
        operation: Some(OperationKind::Merge),
        ..repo_facts(None)
    };
    for c in moves {
        assert_eq!(
            availability(c, &closed),
            Availability::NotApplicable,
            "{c:?}"
        );
        assert_eq!(availability(c, &open), Availability::Available, "{c:?}");
    }
}

#[test]
fn the_presentation_options_are_preferences_of_the_app() {
    for c in [
        Command::ToggleDimMerges,
        Command::ToggleDimNotHead,
        Command::ToggleCombineLabels,
        Command::DetailInline,
        Command::DetailBottom,
        Command::FilesAsTree,
        Command::FilesAsList,
    ] {
        assert!(c.app_wide(), "{c:?}");
        assert_eq!(
            availability(c, &Facts::default()),
            Availability::Available,
            "{c:?}"
        );
    }
}

#[test]
fn find_and_go_to_head_need_a_repo_never_wait_and_run_in_the_tab() {
    // PRD 02, stories 1 and 8.
    for c in [Command::Find, Command::GoToHead] {
        assert_eq!(c.group(), Group::Repository, "{c:?}");
        assert!(c.group().in_palette(), "{c:?}");
        assert!(!c.app_wide(), "{c:?}");
        assert_eq!(
            availability(c, &Facts::default()),
            Availability::NotApplicable,
            "{c:?}"
        );
        let stuck = Facts {
            busy: true,
            operation: Some(OperationKind::Rebase),
            conflicts: 2,
            ..repo_facts(None)
        };
        assert_eq!(availability(c, &stuck), Availability::Available, "{c:?}");
    }
}

#[test]
fn comparing_needs_a_commit_or_stash_and_a_second_end() {
    use Availability::{Available, NotApplicable};
    for sel in [Selected::Commit, Selected::Stash] {
        let alone = repo_facts(Some(sel));
        assert_eq!(
            availability(Command::CompareWithSelected, &alone),
            NotApplicable
        );
        assert_eq!(
            availability(Command::CompareWithUncommitted, &alone),
            NotApplicable
        );
        let both = Facts {
            other_selected: true,
            uncommitted_row: true,
            busy: true,
            operation: Some(OperationKind::Merge),
            ..alone
        };
        // Comparing only reads: it never waits.
        assert_eq!(availability(Command::CompareWithSelected, &both), Available);
        assert_eq!(
            availability(Command::CompareWithUncommitted, &both),
            Available
        );
    }
    let branch = Facts {
        other_selected: true,
        uncommitted_row: true,
        ..repo_facts(Some(Selected::Branch { current: false }))
    };
    assert_eq!(
        availability(Command::CompareWithSelected, &branch),
        NotApplicable
    );
}

#[test]
fn the_menu_of_a_file_says_what_it_lacks() {
    use Availability::{Available, NotApplicable};
    use ramal_ui::commands::FileFacts;
    let file = |revision, in_revision, in_worktree| Facts {
        file: Some(FileFacts {
            revision,
            in_revision,
            in_worktree,
        }),
        ..repo_facts(None)
    };
    let all = [
        Command::ViewFileAtRevision,
        Command::DiffFileWithWorking,
        Command::OpenFile,
        Command::ShowFileInFolder,
        Command::ResetFile,
        Command::CopyFileRelativePath,
        Command::CopyFileAbsolutePath,
    ];
    for c in all {
        assert_eq!(availability(c, &file(true, true, true)), Available, "{c:?}");
        assert_eq!(availability(c, &repo_facts(None)), NotApplicable, "{c:?}");
    }
    // In the uncommitted changes there is no revision.
    let working = file(false, true, true);
    for c in [
        Command::ViewFileAtRevision,
        Command::DiffFileWithWorking,
        Command::ResetFile,
    ] {
        assert_eq!(availability(c, &working), NotApplicable, "{c:?}");
    }
    assert_eq!(availability(Command::OpenFile, &working), Available);

    let deleted = file(true, false, false);
    let not_there = blocked(Blocked::NotInRevision);
    assert_eq!(
        availability(Command::ViewFileAtRevision, &deleted),
        not_there
    );
    assert_eq!(availability(Command::ResetFile, &deleted), not_there);
    assert_eq!(
        availability(Command::OpenFile, &deleted),
        blocked(Blocked::NotInWorkingTree)
    );
    assert_eq!(
        availability(Command::DiffFileWithWorking, &deleted),
        Available
    );
    assert_eq!(
        availability(Command::CopyFileAbsolutePath, &deleted),
        Available
    );

    // Reset writes: it waits for the operation in progress.
    let merge = Facts {
        operation: Some(OperationKind::Merge),
        ..file(true, true, true)
    };
    assert_eq!(
        availability(Command::ResetFile, &merge),
        blocked(Blocked::Operation(OperationKind::Merge))
    );
    assert_eq!(availability(Command::ViewFileAtRevision, &merge), Available);
}

#[test]
fn the_menu_of_a_file_has_its_commands_and_the_commit_menu_compares() {
    let entries = |menu: RowMenu| -> Vec<Command> {
        menu.entries()
            .iter()
            .filter_map(|e| match e {
                Entry::Command(c) | Entry::IfApplicable(c) => Some(*c),
                Entry::Separator => None,
            })
            .collect()
    };
    assert_eq!(
        entries(RowMenu::File),
        [
            Command::MarkFileReviewed,
            Command::MarkFileNotReviewed,
            Command::ViewFileAtRevision,
            Command::DiffFileWithWorking,
            Command::OpenFile,
            Command::ShowFileInFolder,
            Command::ResetFile,
            Command::CopyFileRelativePath,
            Command::CopyFileAbsolutePath,
        ]
    );
    for menu in [RowMenu::Commit, RowMenu::Stash] {
        let e = entries(menu);
        assert!(e.contains(&Command::CompareWithSelected), "{menu:?}");
        assert!(e.contains(&Command::CompareWithUncommitted), "{menu:?}");
    }
}

#[test]
fn marking_a_file_shows_only_during_a_review_as_the_file_is() {
    use Availability::{Available, NotApplicable};
    use ramal_ui::commands::{FileFacts, ReviewFacts};
    // PRD 03, story 8: by the state of the file of the menu.
    let file = |review: ReviewFacts| Facts {
        file: Some(FileFacts {
            revision: true,
            in_revision: true,
            in_worktree: true,
        }),
        review,
        ..repo_facts(None)
    };
    let cases = [
        // (review, Mark as Reviewed, Mark as Not Reviewed)
        (ReviewFacts::default(), NotApplicable, NotApplicable),
        (
            ReviewFacts {
                active: true,
                file_reviewed: Some(false),
                ..ReviewFacts::default()
            },
            Available,
            NotApplicable,
        ),
        (
            ReviewFacts {
                active: true,
                file_reviewed: Some(true),
                ..ReviewFacts::default()
            },
            NotApplicable,
            Available,
        ),
        // A file outside the review.
        (
            ReviewFacts {
                active: true,
                file_reviewed: None,
                ..ReviewFacts::default()
            },
            NotApplicable,
            NotApplicable,
        ),
    ];
    for (review, mark, unmark) in cases {
        let f = file(review);
        assert_eq!(
            availability(Command::MarkFileReviewed, &f),
            mark,
            "{review:?}"
        );
        assert_eq!(
            availability(Command::MarkFileNotReviewed, &f),
            unmark,
            "{review:?}"
        );
    }
    // Marking does not wait for an operation: it only writes state.json.
    let merge = Facts {
        operation: Some(OperationKind::Merge),
        busy: true,
        ..file(ReviewFacts {
            active: true,
            file_reviewed: Some(false),
            ..ReviewFacts::default()
        })
    };
    assert_eq!(availability(Command::MarkFileReviewed, &merge), Available);
}

#[test]
fn the_review_commands_follow_what_is_shown() {
    use Availability::{Available, NotApplicable};
    use Command::{EndReview, NextPendingFile, PreviousPendingFile, StartReview};
    use ramal_ui::commands::ReviewFacts;
    // PRD 03, stories 1, 3 and 10.
    let review = |review: ReviewFacts| Facts {
        review,
        ..repo_facts(Some(Selected::Commit))
    };
    let none = ReviewFacts::default();
    let reviewable = ReviewFacts {
        reviewable: true,
        ..none
    };
    let active = ReviewFacts {
        reviewable: true,
        active: true,
        ..none
    };
    let in_diff = ReviewFacts {
        in_diff: true,
        ..active
    };
    let keys = [
        Command::ToggleReviewedAndNext,
        NextPendingFile,
        PreviousPendingFile,
    ];
    let cases = [
        // (review, Start, End, the keys of the diff view)
        (none, NotApplicable, NotApplicable, NotApplicable),
        (reviewable, Available, NotApplicable, NotApplicable),
        (active, NotApplicable, Available, NotApplicable),
        (in_diff, NotApplicable, Available, Available),
    ];
    for (r, start, end, key) in cases {
        let f = review(r);
        assert_eq!(availability(StartReview, &f), start, "{r:?}");
        assert_eq!(availability(EndReview, &f), end, "{r:?}");
        for c in keys {
            assert_eq!(availability(c, &f), key, "{c:?} {r:?}");
        }
    }
    // They never wait: they only write state.json.
    let busy = Facts {
        operation: Some(OperationKind::Rebase),
        busy: true,
        ..review(in_diff)
    };
    for c in [EndReview, NextPendingFile] {
        assert_eq!(availability(c, &busy), Available, "{c:?}");
    }
    for c in [StartReview, EndReview] {
        assert_eq!(c.group(), Group::Review);
        assert!(c.group().in_palette());
    }
}

#[gpui_kit::test]
fn no_two_commands_share_a_shortcut_in_one_context(cx: &mut TestAppContext) {
    // PRD 03: Alt+↑ and Alt+↓ move through the review in the diff view and
    // move lines in the editor of the rebase list, each in its context.
    cx.update(|cx| {
        gpui_kit::init(cx);
        ramal_ui::init(cx);
        let keymap = cx.key_bindings();
        let keymap = keymap.borrow();
        let mut seen = HashSet::new();
        let mut review = Vec::new();
        for b in keymap.bindings() {
            // Ramal's commands and the editor of the rebase list.
            let name = b.action().name();
            if !name.starts_with("ramal::") && !name.starts_with("rebase_list::") {
                continue;
            }
            let keys = format!("{:?}", b.keystrokes());
            let context = b.predicate().map(|p| format!("{p:?}"));
            assert!(
                seen.insert((keys.clone(), context.clone())),
                "{name}: {keys} twice in {context:?}"
            );
            if let Some(c) = Command::of_action(b.action())
                && c.group() == Group::Review
            {
                review.push(c);
            }
        }
        assert_eq!(review.len(), 3, "Alt+R, Alt+↓ and Alt+↑: {review:?}");
    });
}

#[test]
fn create_pull_request_applies_to_branches_and_waits_for_its_configuration() {
    use Availability::{Available, Blocked as B, NotApplicable};
    let remote = Selected::Remote {
        remote: Some(RemoteFacts::default()),
    };
    let facts = |selected, configured, remote_applies, busy| Facts {
        repo: true,
        busy,
        operation: busy.then_some(OperationKind::Merge),
        selected: Some(selected),
        pull_request: PullRequestFacts {
            configured,
            remote_applies,
        },
        ..Facts::default()
    };
    let branch = Selected::Branch { current: true };
    let table = [
        // It only reads: neither the operation nor the action wait.
        (facts(branch, true, false, true), Available),
        (facts(remote, true, true, false), Available),
        // A remote branch of another remote.
        (facts(remote, true, false, false), NotApplicable),
        (
            facts(Selected::Remote { remote: None }, true, true, false),
            NotApplicable,
        ),
        (facts(Selected::Tag, true, true, false), NotApplicable),
        (
            facts(branch, false, false, true),
            B(Blocked::NoPullRequests),
        ),
        (
            facts(remote, false, true, false),
            B(Blocked::NoPullRequests),
        ),
    ];
    for (f, want) in table {
        assert_eq!(availability(Command::CreatePullRequest, &f), want, "{f:?}");
    }
}

#[test]
fn export_repo_config_needs_a_repo_and_something_to_export_and_never_waits() {
    use Availability::{Available, Blocked as B, NotApplicable};
    let facts = |repo, exportable, busy| Facts {
        repo,
        busy,
        operation: busy.then_some(OperationKind::Rebase),
        exportable,
        ..Facts::default()
    };
    let table = [
        // It only writes .ramal.toml: neither the operation nor the
        // action wait (PRD 04, story 31).
        (facts(true, true, true), Available),
        (facts(true, false, true), B(Blocked::NothingToExport)),
        (facts(false, true, false), NotApplicable),
    ];
    for (f, want) in table {
        assert_eq!(availability(Command::ExportRepoConfig, &f), want, "{f:?}");
    }
}
