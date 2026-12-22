//! Session of each repository, without gpui (ADR 0004): the history in
//! columns, loaded in streaming on system threads.

mod actions;
pub mod askpass;
pub mod channel;
pub mod compare;
mod detail;
mod diff;
mod discover;
pub mod filter;
mod history;
pub mod identity;
pub mod instance;
pub mod integrations;
pub mod lineage;
mod loader;
pub mod message;
pub mod paths;
pub mod rebase_list;
pub mod rebase_todo;
mod refresh;
pub mod remotes;
pub mod review;
pub mod search;
mod session;
pub mod settings;
pub mod shared_config;
pub mod state;
pub mod update;
pub mod watch;

pub use actions::{ActionEvent, ActionQueue, Busy};
pub use detail::{CommitDetail, DETAIL_CACHE, DetailReader};
pub use diff::{DiffReader, UNTRACKED_LIMIT, UncommittedPatch};
pub use discover::{Discovery, SEARCH_DEPTH, discover};
pub use filter::{BranchFilter, FilterItem};
pub use history::{History, ParentRef, memory_budget};
pub use loader::{HistoryConfig, LoadEvent};
pub use ramal_git::LogOrder;
pub use refresh::{Anchor, Placement};
pub use session::{RepoSession, WorktreeState};
