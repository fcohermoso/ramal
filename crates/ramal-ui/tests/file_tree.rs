//! The collapsible tree of changed files in the detail (PRD story 30).

use std::collections::HashSet;

use ramal_git::{ChangeKind, ChangedFile, Lines};
use ramal_ui::file_tree::{FileTree, TreeRow};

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
