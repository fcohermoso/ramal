//! Patches for the diff view (PRD stories 32-36, ADR 0003) and the
//! external difftool. The core hands over git's text; the UI parses it.

use ramal_git::{
    DifftoolTarget, GitError, ObjectId, PatchBase, Repo, blob_command, blob_size_command,
    commit_patch_command, compare_patch_command, difftool_command, is_binary, name_status_command,
    parse_blob_size, parse_name_status, parse_paths, uncommitted_patch_command,
    untracked_files_command, untracked_patch, working_file_patch_command,
};

use crate::compare::{Ends, FileAt};

/// The patch of the uncommitted changes and which of its files are
/// untracked (they have no version in git for the difftool).
#[derive(Clone, Debug, Default)]
pub struct UncommittedPatch {
    pub text: String,
    pub untracked: Vec<String>,
    /// Untracked files over [`UNTRACKED_LIMIT`], with their size: the patch
    /// only names them; [`DiffReader::untracked_file`] reads one.
    pub large: Vec<(String, u64)>,
}

/// Untracked files larger than this many bytes are not read with the rest
/// of the uncommitted changes.
pub const UNTRACKED_LIMIT: u64 = 1024 * 1024;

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

    /// The patch of a stash against its base, followed by the one that adds
    /// its untracked files (the root commit `untracked`, its third parent),
    /// whose paths are listed apart (PRD 01, story 39). Blocks on git.
    pub fn stash(
        &self,
        id: ObjectId,
        untracked: Option<ObjectId>,
    ) -> Result<UncommittedPatch, GitError> {
        let mut patch = UncommittedPatch {
            text: self.commit(id)?,
            ..UncommittedPatch::default()
        };
        if let Some(u) = untracked {
            let git = self.repo.git();
            let names = git.run(name_status_command(git, self.repo.root(), &u))?;
            patch.untracked = parse_name_status(&names.stdout)?
                .into_iter()
                .map(|f| f.path)
                .collect();
            patch.text.push_str(&self.commit(u)?);
        }
        Ok(patch)
    }

    /// The patch of the uncommitted changes against HEAD (or against
    /// nothing in a repo without commits), followed by one that adds each
    /// untracked file. Blocks on git and reads the untracked files.
    pub fn uncommitted(&self) -> Result<UncommittedPatch, GitError> {
        self.working(PatchBase::Head)
    }

    /// The patch between the ends of a comparison (PRD 02, stories 35-38):
    /// tree against tree, or a commit against the working tree followed by
    /// one that adds each untracked file. Blocks on git.
    pub fn compare(&self, ends: Ends) -> Result<UncommittedPatch, GitError> {
        let Some(to) = ends.to else {
            return self.working(PatchBase::Commit(ends.from));
        };
        let git = self.repo.git();
        let out = git.run(compare_patch_command(
            git,
            self.repo.root(),
            &ends.from,
            &to,
        ))?;
        Ok(UncommittedPatch {
            text: String::from_utf8_lossy(&out.stdout).into_owned(),
            ..UncommittedPatch::default()
        })
    }

    /// The patch of one file from `rev` to the working tree (story 39).
    /// Blocks on git.
    pub fn working_file(&self, rev: ObjectId, path: &str) -> Result<String, GitError> {
        let git = self.repo.git();
        let out = git.run(working_file_patch_command(
            git,
            self.repo.root(),
            &rev,
            path,
        ))?;
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// The file `path` as it is in `rev` (story 42): not read if larger
    /// than `limit` bytes. Fails if `rev` has no such file. Blocks on git.
    pub fn file_at(&self, rev: ObjectId, path: &str, limit: u64) -> Result<FileAt, GitError> {
        let git = self.repo.git();
        let root = self.repo.root();
        let size = git.run(blob_size_command(git, root, &rev, path))?;
        let size = parse_blob_size(&size.stdout)?;
        if size > limit {
            return Ok(FileAt::TooLarge(size));
        }
        let out = git.run(blob_command(git, root, &rev, path))?;
        if is_binary(&out.stdout) {
            return Ok(FileAt::Binary(size));
        }
        Ok(FileAt::Text(
            String::from_utf8_lossy(&out.stdout).into_owned(),
        ))
    }

    /// The tracked files against `base` (or against nothing in a repo
    /// without commits, for HEAD), and one patch per untracked file.
    fn working(&self, base: PatchBase) -> Result<UncommittedPatch, GitError> {
        let git = self.repo.git();
        let root = self.repo.root();
        let (tracked, untracked) = std::thread::scope(|s| {
            let untracked = s.spawn(|| git.run(untracked_files_command(git, root)));
            let tracked = match git.run(uncommitted_patch_command(git, root, base)) {
                Err(GitError::Failed { .. }) if base == PatchBase::Head => {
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
            large: Vec::new(),
        };
        for path in parse_paths(&untracked?.stdout) {
            // A file removed since git listed it is simply left out.
            let Ok(meta) = std::fs::metadata(root.join(&path)) else {
                continue;
            };
            if meta.len() > UNTRACKED_LIMIT {
                patch.text.push_str(&untracked_patch(&path, b""));
                patch.large.push((path.clone(), meta.len()));
            } else if let Ok(contents) = std::fs::read(root.join(&path)) {
                patch.text.push_str(&untracked_patch(&path, &contents));
            } else {
                continue;
            }
            patch.untracked.push(path);
        }
        Ok(patch)
    }

    /// The patch that adds one untracked file, however large.
    pub fn untracked_file(&self, path: &str) -> std::io::Result<String> {
        let contents = std::fs::read(self.repo.root().join(path))?;
        Ok(untracked_patch(path, &contents))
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
