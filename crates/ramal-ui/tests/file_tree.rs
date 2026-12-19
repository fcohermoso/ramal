//! The collapsible tree of changed files in the detail (PRD story 30).

use std::collections::HashSet;

use ramal_git::{ChangeKind, ChangedFile, Lines};
use ramal_ui::file_tree::{FileTree, TreeRow, list_rows};

fn file(path: &str, added: u32, deleted: u32) -> ChangedFile {
    ChangedFile {
        kind: ChangeKind::Modified,
        path: path.to_string(),
        old_path: None,
        lines: Lines::Counted { added, deleted },
    }
}

/// One line per row: indentation, folder marker and totals.
fn render(rows: &[TreeRow], files: &[ChangedFile]) -> Vec<String> {
    rows.iter()
        .map(|r| match r {
            TreeRow::Folder {
                name,
                depth,
                expanded,
                added,
                deleted,
                ..
            } => format!(
                "{}{} {name}/ +{added} -{deleted}",
                "  ".repeat(*depth),
                if *expanded { "v" } else { ">" }
            ),
            TreeRow::File { file, name, depth } => {
                assert!(files[*file].path.ends_with(name.as_str()));
                format!("{}{name}", "  ".repeat(*depth))
            }
        })
        .collect()
}

fn sample() -> Vec<ChangedFile> {
    vec![
        file("README.md", 1, 0),
        file("src/ui/view.rs", 10, 2),
        file("src/lib.rs", 3, 3),
        file("docs/a.md", 1, 1),
        file("src/Graph.rs", 5, 0),
    ]
}

#[test]
fn folders_come_first_and_names_sort_ignoring_case() {
    let files = sample();
    let tree = FileTree::new(&files);
    assert_eq!(
        render(&tree.rows(&HashSet::new()), &files),
        [
            "v docs/ +1 -1",
            "  a.md",
            "v src/ +18 -5",
            "  v ui/ +10 -2",
            "    view.rs",
            "  Graph.rs",
            "  lib.rs",
            "README.md",
        ]
    );
}

#[test]
fn a_collapsed_folder_hides_its_contents() {
    let files = sample();
    let tree = FileTree::new(&files);
    let collapsed = HashSet::from(["src".to_string()]);
    assert_eq!(
        render(&tree.rows(&collapsed), &files),
        ["v docs/ +1 -1", "  a.md", "> src/ +18 -5", "README.md"]
    );
}

#[test]
fn binaries_and_untracked_files_add_nothing_to_the_totals() {
    let mut files = vec![file("d/a.txt", 2, 1)];
    files.push(ChangedFile {
        lines: Lines::Binary,
        ..file("d/b.bin", 0, 0)
    });
    files.push(ChangedFile {
        kind: ChangeKind::Added,
        lines: Lines::Unknown,
        ..file("d/new.txt", 0, 0)
    });
    let tree = FileTree::new(&files);
    assert_eq!(render(&tree.rows(&HashSet::new()), &files)[0], "v d/ +2 -1");
}

#[test]
fn folder_rows_carry_their_full_path_to_collapse_them() {
    let files = sample();
    let rows = FileTree::new(&files).rows(&HashSet::new());
    let folders: Vec<&str> = rows
        .iter()
        .filter_map(|r| match r {
            TreeRow::Folder { path, .. } => Some(path.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(folders, ["docs", "src", "src/ui"]);
}

#[test]
fn chains_of_only_children_are_compacted_into_one_row() {
    let files = vec![
        file("crates/ramal-ui/src/lib.rs", 1, 0),
        file("crates/ramal-ui/Cargo.toml", 1, 0),
        file("a/b/c/d.txt", 2, 2),
    ];
    let tree = FileTree::new(&files);
    assert_eq!(
        render(&tree.rows(&HashSet::new()), &files),
        [
            "v a/b/c/ +2 -2",
            "  d.txt",
            "v crates/ramal-ui/ +2 -0",
            "  v src/ +1 -0",
            "    lib.rs",
            "  Cargo.toml",
        ]
    );
}

#[test]
fn a_compacted_folder_collapses_by_the_path_of_its_last_folder() {
    let files = vec![file("a/b/c/d.txt", 2, 2), file("e.txt", 1, 0)];
    let tree = FileTree::new(&files);
    let rows = tree.rows(&HashSet::new());
    let TreeRow::Folder { path, .. } = &rows[0] else {
        panic!("{rows:?}");
    };
    assert_eq!(path, "a/b/c");
    let collapsed = HashSet::from(["a/b/c".to_string()]);
    assert_eq!(
        render(&tree.rows(&collapsed), &files),
        ["> a/b/c/ +2 -2", "e.txt"]
    );
}

#[test]
fn the_list_has_every_file_by_its_path_with_its_folder_apart() {
    let files = sample();
    let list: Vec<(String, String, usize)> = list_rows(&files)
        .into_iter()
        .map(|r| (r.folder, r.name, r.file))
        .collect();
    assert_eq!(
        list,
        [
            ("docs/".to_string(), "a.md".to_string(), 3),
            (String::new(), "README.md".to_string(), 0),
            ("src/".to_string(), "Graph.rs".to_string(), 4),
            ("src/".to_string(), "lib.rs".to_string(), 2),
            ("src/ui/".to_string(), "view.rs".to_string(), 1),
        ]
    );
}
