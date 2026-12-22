//! What Ramal remembers between sessions (#14): `state.json` in the user's
//! configuration folder (`%APPDATA%\Ramal`, `~/Library/Application
//! Support/Ramal`), or the package's in the copy of the Store
//! ([`crate::paths`]). It holds the tabs and window of the last session, the
//! recent repos and the state of each repo, keyed by the canonical path of
//! its root. Ramal never writes inside `.git` for this.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use ramal_git::LogOrder;

use crate::filter::BranchFilter;
use crate::integrations::{IssueLinking, PullRequestConfig};
use crate::review::Review;
use crate::settings::VisibleColumns;

/// Unpinned recent repos kept on the welcome screen.
pub const RECENT_LIMIT: usize = 10;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppState {
    /// Repo roots of the open tabs, in order.
    pub tabs: Vec<PathBuf>,
    pub active_tab: usize,
    pub window: Option<WindowState>,
    pub recents: Recents,
    /// By [`repo_key`].
    pub repos: BTreeMap<String, RepoState>,
    /// How the last diff was shown; the next one opens the same way.
    pub diff: DiffLayout,
    /// Height of the commit detail, if it was resized.
    pub detail_height: Option<f32>,
    /// The last choice of each dialog, for all repos (story 37).
    pub dialogs: DialogChoices,
    /// The commands last launched from the palette, by the name of their
    /// action, newest first (PRD 02, story 10).
    pub recent_commands: Vec<String>,
    /// Aa, .* and "Open Detail" of the finder, for all repos (PRD 02,
    /// stories 3 and 6).
    pub find: FindChoices,
}

impl AppState {
    /// The state of a repo, created empty the first time.
    pub fn repo_mut(&mut self, root: &Path) -> &mut RepoState {
        self.repos.entry(repo_key(root)).or_default()
    }

    pub fn repo(&self, root: &Path) -> Option<&RepoState> {
        self.repos.get(&repo_key(root))
    }

    /// The name shown for the repo at `root` (PRD 04, story 3): its
    /// display name, or else the name of its folder.
    pub fn display_name(&self, root: &Path) -> String {
        self.repo(root)
            .and_then(|r| r.display_name.clone())
            .unwrap_or_else(|| folder_name(root))
    }

    /// Removes the reviews of every repo without activity for 90 days
    /// (PRD 03, story 16). How many went.
    pub fn purge_reviews(&mut self, now: u64) -> usize {
        self.repos
            .values_mut()
            .map(|r| crate::review::purge(&mut r.reviews, now))
            .sum()
    }
}

/// Position and size of the window, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RepoState {
    /// Widths of the fixed columns, once resized (story 14).
    pub columns: Option<ColumnWidths>,
    /// "Acelera este repo" was dismissed for good (story 25).
    pub commit_graph_advice_dismissed: bool,
    /// "Show Remote Branches" was unticked (story 22).
    pub hide_remotes: bool,
    /// The remotes whose eye is crossed out in the repository settings
    /// (PRD 04, story 14): their branches do not show.
    pub hidden_remotes: BTreeSet<String>,
    /// The columns chosen for this repo (story 15); `None` follows the
    /// preferences.
    pub visible_columns: Option<VisibleColumns>,
    /// The options of Fetch and the periodic fetch (PRD 01, stories 11
    /// and 12).
    pub fetch: FetchChoices,
    /// The branch filter (PRD 02, story 25). `None` until one is picked:
    /// till then the repo opens as `only_current_branch` says.
    pub filter: Option<BranchFilter>,
    /// The branch patterns saved in this repo, ticked or not (story 17).
    pub patterns: Vec<String>,
    /// View → Tags, Stashes and `origin/HEAD` unticked (stories 18 and 19).
    pub hide_tags: bool,
    pub hide_stashes: bool,
    pub hide_remote_head: bool,
    /// View → Order (story 21).
    #[serde(with = "order_name")]
    pub order: LogOrder,
    /// View → First Parent (story 23).
    pub first_parent: bool,
    /// Ignore Date in the rebase dialog (story 60): per repo, unticked
    /// until ticked once.
    pub rebase_ignore_date: bool,
    /// The code reviews under way (PRD 03), by [`Review::key`].
    pub reviews: BTreeMap<String, Review>,
    /// The name shown for the repo in its tab, the recents and the title
    /// of the window (PRD 04, story 3); `None` shows the name of its
    /// folder. Never empty.
    pub display_name: Option<String>,
    /// The issue linking of this repo (PRD 04, story 15), over the shared
    /// and the global ones; `None` inherits them. Always valid when saved.
    pub issue_linking: Option<IssueLinking>,
    /// The creation of pull requests of this repo (PRD 04, story 22), over
    /// the shared one; `None` inherits it.
    pub pull_requests: Option<PullRequestConfig>,
}

impl RepoState {
    /// A new display name: without the spaces around it, and empty goes
    /// back to the name of the folder.
    pub fn set_display_name(&mut self, name: &str) {
        let name = name.trim();
        self.display_name = (!name.is_empty()).then(|| name.to_string());
    }
}

/// [`LogOrder`] by name in `state.json`; a name it does not know is the
/// default order.
mod order_name {
    use ramal_git::LogOrder;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(o: &LogOrder, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(match o {
            LogOrder::Date => "date",
            LogOrder::AuthorDate => "author_date",
            LogOrder::Topo => "topo",
        })
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<LogOrder, D::Error> {
        Ok(match String::deserialize(d)?.as_str() {
            "author_date" => LogOrder::AuthorDate,
            "topo" => LogOrder::Topo,
            _ => LogOrder::Date,
        })
    }
}

/// How a repo fetches (PRD 01, stories 11 and 12): Prune and Prune Tags
/// start unticked, and the periodic fetch on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FetchChoices {
    pub prune: bool,
    pub prune_tags: bool,
    pub periodic: bool,
}

impl Default for FetchChoices {
    fn default() -> Self {
        Self {
            prune: false,
            prune_tags: false,
            periodic: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColumnWidths {
    pub graph: f32,
    pub date: f32,
    pub author: f32,
    pub commit: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiffLayout {
    pub side_by_side: bool,
    pub inline: InlineMarks,
}

impl Default for DiffLayout {
    /// The first diff is side by side with words marked (story 33).
    fn default() -> Self {
        Self {
            side_by_side: true,
            inline: InlineMarks::Words,
        }
    }
}

/// The options of the dialogs as they were last left (story 37). The
/// destructive ones always start safe and are not here (PRD 01, story 47):
/// Force Delete, which the MVP remembered, and the mode of Push Branch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DialogChoices {
    /// "Create a new commit even if fast-forward is possible" in Merge.
    pub merge_no_ff: bool,
    /// "Reinstate Index" in Apply and Pop of a stash (PRD 01, story 40).
    pub reinstate_index: bool,
    /// "Include Untracked" in Stash of the uncommitted changes (PRD 01,
    /// story 43).
    pub stash_untracked: bool,
    /// "No fast-forward" in Pull into current branch (PRD 01, story 23).
    pub pull_no_ff: bool,
    /// "Launch Interactive Rebase" in the rebase dialog (PRD 02, story 60).
    pub rebase_interactive: bool,
    /// Squash in Merge (PRD 02, story 54).
    pub merge_squash: bool,
    /// No Commit in Merge (story 55).
    pub merge_no_commit: bool,
    /// No Commit in Cherry-pick (story 55).
    pub cherry_pick_no_commit: bool,
    /// Record Origin in Cherry-pick (story 56).
    pub cherry_pick_record_origin: bool,
    /// Squash in Pull into current branch (story 54).
    pub pull_squash: bool,
}

impl Default for DialogChoices {
    fn default() -> Self {
        Self {
            merge_no_ff: true,
            reinstate_index: false,
            stash_untracked: true,
            pull_no_ff: false,
            rebase_interactive: false,
            // Squash, No Commit and Record Origin start unticked (story 57).
            merge_squash: false,
            merge_no_commit: false,
            cherry_pick_no_commit: false,
            cherry_pick_record_origin: false,
            pull_squash: false,
        }
    }
}

/// The options of the finder as they were last left (PRD 02, stories 3
/// and 6): all start unticked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FindChoices {
    /// Aa.
    pub match_case: bool,
    /// .*.
    pub regex: bool,
    /// Each jump opens the detail of the match.
    pub open_detail: bool,
}

/// What a diff marks inside changed lines (story 34).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InlineMarks {
    #[default]
    Words,
    Characters,
    /// Whole lines only.
    Lines,
}

/// Recently opened repos (story 9): pinned ones first and never dropped,
/// then the last [`RECENT_LIMIT`] unpinned ones, newest first.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Recents {
    entries: Vec<Recent>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recent {
    pub path: PathBuf,
    #[serde(default)]
    pub pinned: bool,
}

impl Recents {
    /// A repo was opened: it moves to the front.
    pub fn opened(&mut self, path: &Path) {
        let pinned = self.take(path).is_some_and(|r| r.pinned);
        self.entries.insert(
            0,
            Recent {
                path: path.to_path_buf(),
                pinned,
            },
        );
        let mut unpinned = 0;
        self.entries.retain(|r| {
            unpinned += usize::from(!r.pinned);
            r.pinned || unpinned <= RECENT_LIMIT
        });
    }

    pub fn pin(&mut self, path: &Path, pinned: bool) {
        if let Some(r) = self.entries.iter_mut().find(|r| r.path == path) {
            r.pinned = pinned;
        }
    }

    pub fn remove(&mut self, path: &Path) {
        self.take(path);
    }

    /// Pinned first, each group newest first.
    pub fn list(&self) -> impl Iterator<Item = &Recent> {
        let pinned = self.entries.iter().filter(|r| r.pinned);
        pinned.chain(self.entries.iter().filter(|r| !r.pinned))
    }

    fn take(&mut self, path: &Path) -> Option<Recent> {
        let i = self.entries.iter().position(|r| r.path == path)?;
        Some(self.entries.remove(i))
    }
}

/// The name of the folder of `root`, or the whole path if it has none (a
/// drive).
pub fn folder_name(root: &Path) -> String {
    root.file_name().map_or_else(
        || root.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The key of a repo in [`AppState::repos`]: the canonical path of its root,
/// without Windows' verbatim prefix. A path that cannot be resolved is used
/// as given.
pub fn repo_key(root: &Path) -> String {
    dunce::canonicalize(root)
        .unwrap_or_else(|_| root.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

/// Where the state lives and how it is read and written.
#[derive(Clone, Debug)]
pub struct StateFile {
    path: PathBuf,
}

impl StateFile {
    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    /// `state.json` in the folder of this copy of Ramal.
    pub fn default_location() -> Option<Self> {
        Some(Self::at(
            crate::paths::config_dir()?.join(crate::paths::STATE_FILE),
        ))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The saved state, or an empty one without a file. A file that cannot
    /// be read as state is moved to `state.json.bad` rather than lost.
    pub fn load(&self) -> AppState {
        let Ok(text) = std::fs::read_to_string(&self.path) else {
            return AppState::default();
        };
        serde_json::from_str(&text).unwrap_or_else(|_| {
            let _ = std::fs::rename(&self.path, self.path.with_extension("json.bad"));
            AppState::default()
        })
    }

    /// Writes to a temporary file next to it and renames it over the old
    /// one, so a crash never leaves half a file.
    pub fn save(&self, state: &AppState) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        let text = serde_json::to_string_pretty(state).map_err(io::Error::other)?;
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &self.path)
    }
}
