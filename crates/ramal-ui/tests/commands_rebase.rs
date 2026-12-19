//! Rebase and Drop in the table of commands (PRD 02, stories 58 and 69):
//! where they apply, what blocks Drop and in which order, and their
//! entries in the menus of a commit and of a branch.

use ramal_git::{DropBlocked, OperationKind};
use ramal_ui::commands::{
    Availability, Blocked, Command, Entry, Facts, RemoteFacts, Rewrite, RowMenu, Selected,
    availability, drop_reason,
};

/// A tab on a branch, with `selected` and nothing in the way.
fn facts(selected: Selected) -> Facts {
    Facts {
        tabs: true,
        repo: true,
        selected: Some(selected),
        rewrite: Rewrite {
            on_branch: true,
            ..Rewrite::default()
        },
        ..Facts::default()
    }
}

fn with(f: Facts, rewrite: impl FnOnce(&mut Rewrite)) -> Facts {
    let mut f = f;
    rewrite(&mut f.rewrite);
    f
}

const REMOTE: Selected = Selected::Remote {
    remote: Some(RemoteFacts {
        fetch_into: false,
        detached: false,
    }),
};

#[test]
fn rebase_is_offered_on_a_commit_a_branch_or_a_remote_branch_head_does_not_have() {
    let other = Selected::Branch { current: false };
    for (c, sel) in [
        (Command::RebaseOnCommit, Selected::Commit),
        (Command::RebaseOnBranch, other),
        (Command::RebaseOnBranch, REMOTE),
        (Command::RebaseOnBranch, Selected::Remote { remote: None }),
    ] {
        assert_eq!(
            availability(c, &facts(sel)),
            Availability::Available,
            "{c:?}"
        );
        // Not onto what HEAD has, nor without a current branch.
        let in_head = with(facts(sel), |r| r.in_head = true);
        assert_eq!(availability(c, &in_head), Availability::NotApplicable);
        let detached = with(facts(sel), |r| r.on_branch = false);
        assert_eq!(availability(c, &detached), Availability::NotApplicable);
        // Blocked during an operation in progress, and while an action runs.
        let rebasing = Facts {
            operation: Some(OperationKind::Rebase),
            ..facts(sel)
        };
        assert_eq!(
            availability(c, &rebasing),
            Availability::Blocked(Blocked::Operation(OperationKind::Rebase))
        );
        let busy = Facts {
            busy: true,
            ..facts(sel)
        };
        assert_eq!(availability(c, &busy), Availability::Blocked(Blocked::Busy));
    }
    // Never onto the current branch, a tag or a stash.
    for sel in [
        Selected::Branch { current: true },
        Selected::Tag,
        Selected::Stash,
        Selected::RemoteHead,
    ] {
        assert_eq!(
            availability(Command::RebaseOnBranch, &facts(sel)),
            Availability::NotApplicable,
            "{sel:?}"
        );
    }
    assert_eq!(
        availability(Command::RebaseOnCommit, &facts(Selected::Stash)),
        Availability::NotApplicable
    );
}

#[test]
fn drop_says_why_it_cannot_remove_the_commit_in_the_order_of_the_story() {
    let drop = |f: &Facts| availability(Command::DropCommit, f);
    let why = |b| Availability::Blocked(Blocked::Drop(b));
    let commit = facts(Selected::Commit);
    assert_eq!(drop(&commit), Availability::Available);
    assert_eq!(
        drop(&facts(Selected::Tag)),
        Availability::NotApplicable,
        "only on a commit"
    );

    for b in [
        DropBlocked::NotInHistory,
        DropBlocked::Merge,
        DropBlocked::MergesAfter,
        DropBlocked::OnlyCommit,
    ] {
        assert_eq!(drop(&with(commit, |r| r.drop = Some(b))), why(b));
    }
    let changed = Facts {
        tracked: 2,
        ..commit
    };
    assert_eq!(drop(&changed), why(DropBlocked::Uncommitted));
    // The graph's reasons come first, but "the only commit" after the
    // changes.
    assert_eq!(
        drop(&with(changed, |r| r.drop = Some(DropBlocked::Merge))),
        why(DropBlocked::Merge)
    );
    assert_eq!(
        drop(&with(changed, |r| r.drop = Some(DropBlocked::OnlyCommit))),
        why(DropBlocked::Uncommitted)
    );
    // An untracked file is no change.
    let untracked = Facts {
        untracked: 1,
        ..commit
    };
    assert_eq!(drop(&untracked), Availability::Available);
    assert_eq!(
        drop(&with(commit, |r| r.on_branch = false)),
        why(DropBlocked::Detached)
    );

    // The operation in progress is said first, the action that runs last.
    let merging = Facts {
        operation: Some(OperationKind::Merge),
        ..with(commit, |r| r.drop = Some(DropBlocked::Merge))
    };
    assert_eq!(
        drop(&merging),
        Availability::Blocked(Blocked::Operation(OperationKind::Merge))
    );
    let busy = Facts {
        busy: true,
        ..with(commit, |r| r.drop = Some(DropBlocked::Merge))
    };
    assert_eq!(drop(&busy), why(DropBlocked::Merge));
}

#[test]
fn each_reason_of_drop_has_its_text() {
    for b in [
        DropBlocked::Detached,
        DropBlocked::NotInHistory,
        DropBlocked::Merge,
        DropBlocked::MergesAfter,
        DropBlocked::Uncommitted,
        DropBlocked::OnlyCommit,
    ] {
        let text = drop_reason(b);
        assert!(!text.contains("rebase.drop_blocked"), "{b:?}: {text}");
        assert_eq!(Blocked::Drop(b).reason(), text);
    }
}

#[test]
fn the_menus_of_a_commit_and_of_branches_have_the_entries() {
    let has = |m: RowMenu, c: Command| m.entries().contains(&Entry::Command(c));
    assert!(has(RowMenu::Commit, Command::RebaseOnCommit));
    assert!(has(RowMenu::Commit, Command::DropCommit));
    assert!(has(RowMenu::Branch, Command::RebaseOnBranch));
    assert!(has(
        RowMenu::Remote { known: true },
        Command::RebaseOnBranch
    ));
    assert!(has(
        RowMenu::Remote { known: false },
        Command::RebaseOnBranch
    ));
    assert!(!has(RowMenu::Tag, Command::RebaseOnBranch));
}
