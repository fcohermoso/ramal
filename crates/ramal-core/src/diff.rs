//! Patches for the diff view (PRD stories 32-36, ADR 0003) and the
//! external difftool. The core hands over git's text; the UI parses it.

use ramal_git::{
    DifftoolTarget, GitError, ObjectId, PatchBase, Repo, commit_patch_command, difftool_command,
    parse_paths, uncommitted_patch_command, untracked_files_command, untracked_patch,
};

/// The patch of the uncommitted changes and which of its files are
/// untracked (they have no version in git for the difftool).
#[derive(Clone, Debug, Default)]
pub struct UncommittedPatch {
    pub text: String,
    pub untracked: Vec<String>,
}

/// Reads patches of one repo, from any thread.
#[derive(Clone)]
pub struct DiffReader {
    repo: Repo,
}

impl DiffReader {
    pub(crate) fn new(repo: Repo) -> Self {
        Self { repo }
    }

    /// The patch of a commit against its first parent. Blocks on git.
    pub fn commit(&self, id: ObjectId) -> Result<String, GitError> {
        let git = self.repo.git();
        let out = git.run(commit_patch_command(git, self.repo.root(), &id))?;
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// The patch of the uncommitted changes against HEAD (or against
    /// nothing in a repo without commits), followed by one that adds each
    /// untracked file. Blocks on git and reads the untracked files.
    pub fn uncommitted(&self) -> Result<UncommittedPatch, GitError> {
        let git = self.repo.git();
        let root = self.repo.root();
        let (tracked, untracked) = std::thread::scope(|s| {
            let untracked = s.spawn(|| git.run(untracked_files_command(git, root)));
            let tracked = match git.run(uncommitted_patch_command(git, root, PatchBase::Head)) {
                Err(GitError::Failed { .. }) => {
                    git.run(uncommitted_patch_command(git, root, PatchBase::EmptyTree))
                }
                other => other,
            };
            (
                tracked,
                untracked.join().expect("git reader thread panicked"),
            )
        });
        let mut patch = UncommittedPatch {
            text: String::from_utf8_lossy(&tracked?.stdout).into_owned(),
            untracked: Vec::new(),
        };
        for path in parse_paths(&untracked?.stdout) {
            // A file removed since git listed it is simply left out.
            if let Ok(contents) = std::fs::read(root.join(&path)) {
                patch.text.push_str(&untracked_patch(&path, &contents));
                patch.untracked.push(path);
            }
        }
        Ok(patch)
    }

    /// The configured external diff tool, if any (story 36).
    pub fn difftool(&self) -> Result<Option<String>, GitError> {
        self.repo.difftool()
    }

    /// Opens one file in the difftool and returns without waiting for it.
    pub fn open_difftool(&self, target: DifftoolTarget, path: &str) -> Result<(), GitError> {
        let git = self.repo.git();
        git.spawn(difftool_command(git, self.repo.root(), target, path))
    }
}
