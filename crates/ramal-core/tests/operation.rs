//! The state of the working tree that the view shows (PRD stories 31-33):
//! the uncommitted files, those in conflict and the operation in progress,
//! read together.

use ramal_core::{RepoSession, WorktreeState};
use ramal_git::{Operation, OperationKind, Repo, Reword};
use ramal_test_support::TestRepo;

fn open(repo: &TestRepo) -> RepoSession {
    RepoSession::new(Repo::open(repo.git_exe(), repo.path()).unwrap())
}

/// A merge of `topic` into `main` stopped on `f.txt`; `g.txt` merged.
fn merging() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("f.txt", "base\n");
    t.commit_all("base");
    t.git(&["checkout", "-q", "-b", "topic"]);
    t.write("f.txt", "topic\n");
    t.write("g.txt", "new\n");
    t.commit_all("topic work");
    t.git(&["checkout", "-q", "main"]);
    t.write("f.txt", "main\n");
    t.commit_all("main work");
    let mut merge = t.git_exe().command(Some(t.path()));
    merge.args(["merge", "--no-edit", "topic"]);
    assert!(t.git_exe().run(merge).is_err());
    t
}

#[test]
fn a_clean_repo_has_nothing_in_progress() {
    let mut t = TestRepo::new();
    t.commit("first");
    t.write("new.txt", "x");
    assert_eq!(
        open(&t).worktree_state().unwrap(),
        WorktreeState {
            uncommitted: 1,
            untracked: 1,
            conflicts: Vec::new(),
            operation: None,
        }
    );
}

#[test]
fn a_stopped_merge_has_its_conflicts_and_its_operation() {
    let t = merging();
    assert_eq!(
        open(&t).worktree_state().unwrap(),
        WorktreeState {
            uncommitted: 2,
            untracked: 0,
            conflicts: vec!["f.txt".into()],
            operation: Some(Operation {
                kind: OperationKind::Merge,
                subject: Some("topic".into()),
                target: Some("main".into()),
                step: None,
                editing: None,
                abort_only: false,
                reword: Some(Reword::Editor),
            }),
        }
    );
}

#[test]
fn the_detail_leaves_the_conflicts_to_their_own_group() {
    let t = merging();
    let files = open(&t).details().uncommitted().unwrap();
    let paths: Vec<_> = files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["g.txt"]);
}
