//! The changed files of a detail (PRD story 30): a collapsible tree whose
//! chains of only-child folders show as one row (`crates/ramal-ui/src`), or
//! a list by full path (PRD 02, story 32).

use std::collections::{BTreeMap, HashSet};

use ramal_git::{ChangedFile, Lines};

/// A visible row of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeRow {
    Folder {
        /// Full path, the key to collapse it.
        path: String,
        name: String,
        depth: usize,
        expanded: bool,
        /// Lines of the counted files inside (binaries and untracked
        /// files add nothing).
        added: u32,
        deleted: u32,
    },
    File {
        /// Index into the files the tree was built from.
        file: usize,
        name: String,
        depth: usize,
    },
}

#[derive(Default, Debug)]
struct Folder {
    /// By lowercased name, then name, so order ignores case.
    folders: BTreeMap<(String, String), Folder>,
    files: Vec<(String, usize)>,
    added: u32,
    deleted: u32,
}

#[derive(Debug)]
pub struct FileTree {
    root: Folder,
}

impl FileTree {
    pub fn new(files: &[ChangedFile]) -> Self {
        let mut root = Folder::default();
        for (i, f) in files.iter().enumerate() {
            let (added, deleted) = match f.lines {
                Lines::Counted { added, deleted } => (added, deleted),
                Lines::Binary | Lines::Unknown => (0, 0),
            };
            let mut parts: Vec<&str> = f.path.split('/').collect();
            let name = parts.pop().unwrap_or_default();
            let mut folder = &mut root;
            for p in parts {
                folder = folder
                    .folders
                    .entry((p.to_lowercase(), p.to_string()))
                    .or_default();
                folder.added += added;
                folder.deleted += deleted;
            }
            folder.files.push((name.to_string(), i));
        }
        sort_files(&mut root);
        Self { root }
    }

    /// Visible rows: folders first, then files, each sorted ignoring case.
    /// The contents of the folders in `collapsed` (full paths) are hidden.
    pub fn rows(&self, collapsed: &HashSet<String>) -> Vec<TreeRow> {
        let mut out = Vec::new();
        push_rows(&self.root, "", 0, collapsed, &mut out);
        out
    }
}

fn sort_files(f: &mut Folder) {
    f.files.sort_by_key(|(n, _)| (n.to_lowercase(), n.clone()));
    f.folders.values_mut().for_each(sort_files);
}

fn push_rows(
    f: &Folder,
    prefix: &str,
    depth: usize,
    collapsed: &HashSet<String>,
    out: &mut Vec<TreeRow>,
) {
    for ((_, first), folder) in &f.folders {
        // A folder with only a folder inside shows as one row with it.
        let mut name = first.clone();
        let mut sub = folder;
        while sub.files.is_empty()
            && sub.folders.len() == 1
            && let Some(((_, next), inner)) = sub.folders.iter().next()
        {
            name = format!("{name}/{next}");
            sub = inner;
        }
        let path = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        let expanded = !collapsed.contains(&path);
        out.push(TreeRow::Folder {
            path: path.clone(),
            name: name.clone(),
            depth,
            expanded,
            added: sub.added,
            deleted: sub.deleted,
        });
        if expanded {
            push_rows(sub, &path, depth + 1, collapsed, out);
        }
    }
    for (name, i) in &f.files {
        out.push(TreeRow::File {
            file: *i,
            name: name.clone(),
            depth,
        });
    }
}

/// A row of the list of files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListRow {
    /// Index into the files the list was built from.
    pub file: usize,
    /// `src/ui/`, shown dimmed; empty at the root.
    pub folder: String,
    pub name: String,
}

/// The files by their full path, ignoring case.
pub fn list_rows(files: &[ChangedFile]) -> Vec<ListRow> {
    let mut rows: Vec<ListRow> = files
        .iter()
        .enumerate()
        .map(|(file, f)| {
            let (folder, name) = match f.path.rfind('/') {
                Some(i) => (f.path[..=i].to_string(), f.path[i + 1..].to_string()),
                None => (String::new(), f.path.clone()),
            };
            ListRow { file, folder, name }
        })
        .collect();
    rows.sort_by_key(|r| {
        let path = &files[r.file].path;
        (path.to_lowercase(), path.clone())
    });
    rows
}
