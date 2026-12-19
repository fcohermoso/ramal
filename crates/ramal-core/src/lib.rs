//! Session of each repository, without gpui (ADR 0004): the history in
//! columns, loaded in streaming on system threads.

mod actions;
pub mod askpass;
mod detail;
mod diff;
mod discover;
mod history;
pub mod instance;
mod loader;
pub mod message;
mod refresh;
mod session;
pub mod settings;
pub mod state;
pub mod watch;

pub use actions::{ActionEvent, ActionQueue, Busy};
pub use detail::{CommitDetail, DETAIL_CACHE, DetailReader};
pub use diff::{DiffReader, UNTRACKED_LIMIT, UncommittedPatch};
pub use discover::{Discovery, SEARCH_DEPTH, discover};
pub use history::{History, ParentRef, memory_budget};
pub use loader::{BranchFilter, HistoryConfig, LoadEvent};
pub use refresh::{Anchor, Placement};
pub use session::{RepoSession, WorktreeState};
