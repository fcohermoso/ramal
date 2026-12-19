//! The commands of the operation in progress with the kinds of Phase 2
//! (PRD 02, stories 49-53), on plain facts: Continue with Another
//! Message… where git asks for one, Skip where git can skip, and only
//! Abort for a sequence of `cherry-pick -n` started outside Ramal.

use ramal_git::OperationKind;
use ramal_ui::commands::{Availability, Blocked, Command, Facts, Group, availability};

fn facts(kind: OperationKind) -> Facts {
    Facts {
        tabs: true,
        repo: true,
        operation: Some(kind),
        ..Facts::default()
    }
}

#[test]
fn continue_with_another_message_is_a_command_of_the_operation() {
    assert_eq!(Command::ContinueWithMessage.group(), Group::Operation);
    let none = Facts {
        tabs: true,
        repo: true,
        ..Facts::default()
    };
    assert_eq!(
        availability(Command::ContinueWithMessage, &none),
        Availability::NotApplicable
    );
    // Only where git asks for a message: not in `git am`.
    let am = facts(OperationKind::Am);
    assert_eq!(
        availability(Command::ContinueWithMessage, &am),
        Availability::NotApplicable
    );
    let rebase = Facts {
        reword: true,
        ..facts(OperationKind::Rebase)
    };
    assert_eq!(
        availability(Command::ContinueWithMessage, &rebase),
        Availability::Available
    );
    let conflicts = Facts {
        conflicts: 1,
        ..rebase
    };
    assert_eq!(
        availability(Command::ContinueWithMessage, &conflicts),
        Availability::Blocked(Blocked::Conflicts(1))
    );
}

#[test]
fn skip_is_for_the_kinds_git_can_skip() {
    for (kind, skip) in [
        (OperationKind::Rebase, true),
        (OperationKind::Am, true),
        (OperationKind::Squash, false),
        (OperationKind::CherryPickNoCommit, false),
    ] {
        let expected = if skip {
            Availability::Available
        } else {
            Availability::NotApplicable
        };
        assert_eq!(
            availability(Command::SkipOperation, &facts(kind)),
            expected,
            "{kind:?}"
        );
        assert_eq!(
            availability(Command::ContinueOperation, &facts(kind)),
            Availability::Available,
            "{kind:?}"
        );
    }
}

#[test]
fn a_sequence_without_commit_only_aborts() {
    let seq = Facts {
        abort_only: true,
        ..facts(OperationKind::CherryPick)
    };
    for c in [
        Command::ContinueOperation,
        Command::ContinueWithMessage,
        Command::SkipOperation,
    ] {
        assert_eq!(availability(c, &seq), Availability::NotApplicable, "{c:?}");
    }
    assert_eq!(
        availability(Command::AbortOperation, &seq),
        Availability::Available
    );
}

#[test]
fn writes_wait_for_a_rebase_with_its_reason() {
    let rebase = Facts {
        selected: Some(ramal_ui::commands::Selected::Commit),
        ..facts(OperationKind::Rebase)
    };
    let b = Availability::Blocked(Blocked::Operation(OperationKind::Rebase));
    assert_eq!(availability(Command::CherryPick, &rebase), b);
    assert_eq!(
        Blocked::Operation(OperationKind::Rebase).reason(),
        "A rebase is in progress"
    );
    assert_eq!(
        Blocked::Operation(OperationKind::Squash).reason(),
        "A squash is in progress"
    );
}
