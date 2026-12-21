//! Running git and parsing its output (ADR 0004). Parsers are pure functions
//! over bytes; every process is started through [`Git::command`].

mod action;
mod config;
mod credentials;
mod detail;
mod diff;
mod error;
mod failure;
mod git;
mod locate;
mod log;
mod network;
mod object_id;
mod operation;
mod parse;
mod progress;
mod refs;
mod repo;
mod rewrite;
mod signature;
mod stash;
mod status;
mod sync;
mod version;

pub use action::{Action, ActionError, Network, ResetMode};
pub use config::{CONFIG_KEYS, ConfigEntry, ConfigLevel, ConfigScope, RepoConfig, parse_config};
pub use credentials::{AskpassProgram, Prompting, UserAskpass, prompting_env};
pub use detail::{
    ChangeKind, ChangedFile, CommitSummary, FileChange, Lines, NumStat, commit_summary_command,
    compare_name_status_command, compare_numstat_command, merge_changes, name_status_command,
    numstat_command, parse_commit_summary, parse_name_status, parse_numstat, parse_status_entries,
    uncommitted_numstat_command,
};
pub use diff::{
    DifftoolTarget, EMPTY_TREE, PatchBase, blob_command, blob_size_command, commit_patch_command,
    compare_patch_command, difftool_command, is_binary, parse_blob_size, parse_paths,
    uncommitted_patch_command, untracked_files_command, untracked_patch,
    working_file_patch_command,
};
pub use error::GitError;
pub use failure::NetworkFailure;
pub use git::Git;
pub use locate::{Candidate, LocateEnv, Platform};
pub use log::{
    LOG_FORMAT, LogOptions, LogOrder, LogReader, LogRecord, LogScope, log_command,
    log_command_line, parse_log_record, spawn_log,
};
pub use network::CancelToken;
pub use object_id::ObjectId;
pub use operation::{
    Operation, OperationKind, Reword, Step, editor_command, has_conflict_markers,
    mergetool_command, parse_conflicts, parse_merge_msg, strip_comments,
};
pub use parse::ParseError;
pub use progress::{Progress, ProgressEvent, ProgressParser};
pub use refs::{GitRef, RefKind, Refs, parse_show_ref, show_ref_command};
pub use repo::{CommitGraph, Fingerprint, Repo};
pub use rewrite::{DropBlocked, DropPlan, MergeInRange, RebaseCheck, RebaseCommit};
pub use signature::{
    Signature, SignatureStatus, Unverified, commit_object_command, is_signed, parse_signature,
    signature_command, signature_command_without_trust, trust_bug,
};
pub use stash::{Stash, parse_stash_list, stash_list_command};
pub use status::{count_status_entries, count_untracked, status_command};
pub use sync::{PullFf, PushMode, SyncState, Upstream, split_remote_branch};
pub use version::{GitVersion, MIN_GIT_VERSION};
