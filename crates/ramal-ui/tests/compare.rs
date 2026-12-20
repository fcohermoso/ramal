//! The comparison and the menu of a file in a headless window (PRD 02,
//! stories 35-42): Ctrl+click compares the detail with a second row, from
//! the older to the newer; ⇄ swaps it; Ctrl+click on one of the two, Esc or
//! ✕ go back. The uncommitted changes compare with their untracked files
//! apart and follow a refresh. The menu of a file views it at its revision,
//! resets it with a confirmation, and says why an entry is off.

mod support;
use gpui_kit::Modifiers;
use ramal_ui::{DetailTarget, FileView};
use support::*;

/// Rows: 0 "third" adds c.txt; 1 "second" changes a.txt and removes
/// gone.txt; 2 "first" adds a.txt and gone.txt.
fn three() -> TestRepo {
    let mut t = TestRepo::new();
    t.write("a.txt", "1\n");
    t.write("gone.txt", "g\n");
    t.commit_all("first");
    t.write("a.txt", "2\n");
    t.git(&["rm", "-q", "gone.txt"]);
    t.commit_all("second");
    t.write("c.txt", "c\n");
    t.commit_all("third");
    t
}

fn wait_for_rows(cx: &mut TestAppContext, o: &Open, rows: usize) {
    wait_until(cx, o, "the rows", move |w, _| {
        w.try_find(("row", rows - 1)).is_some()
    });
}

/// Ctrl+click (Cmd on macOS) on an element.
fn secondary_click(cx: &mut TestAppContext, o: &Open, target: impl Into<gpui_kit::ElementId>) {
    let target = target.into();
    act(cx, o, |w, cx| {
        let position = w.find(target).bounds().center();
        let modifiers = if cfg!(target_os = "macos") {
            Modifiers::command()
        } else {
            Modifiers::control()
        };
        w.dispatch_event(
            MouseMoveEvent {
                position,
                pressed_button: None,
                modifiers,
            }
            .to_platform_input(),
            cx,
        );
        w.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position,
                modifiers,
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        w.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position,
                modifiers,
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
        // Ctrl is let go.
        w.dispatch_event(
            gpui_kit::ModifiersChangedEvent {
                modifiers: Modifiers::default(),
                capslock: Default::default(),
            }
            .to_platform_input(),
            cx,
        );
    });
}

fn compared(cx: &mut TestAppContext, o: &Open) -> Option<DetailTarget> {
    view(o, cx).read_with(cx, |v, _| v.compare_other())
}

fn opened(cx: &mut TestAppContext, o: &Open) -> Option<DetailTarget> {
    view(o, cx).read_with(cx, |v, _| v.open_detail())
}

/// The files of the comparison, once read.
fn compare_files(cx: &mut TestAppContext, o: &Open) -> (Vec<String>, Vec<String>) {
    let mut files = None;
    wait_until(cx, o, "the files of the comparison", |_, cx| {
        let v = o.ws.read(cx).tab_view(0).unwrap();
        files = v.read(cx).compare_files();
        files.is_some()
    });
    files.unwrap()
}

#[gpui_kit::test]
fn ctrl_click_compares_from_the_older_to_the_newer_and_goes_back(cx: &mut TestAppContext) {
    let t = three();
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 3);
    act(cx, &o, |w, cx| w.click(("row", 0usize), cx));
    wait_until(cx, &o, "the detail", |w, _| {
        w.try_find("file:c.txt").is_some()
    });

    // From "first" to "third", whichever was clicked first: no merge-base.
    secondary_click(cx, &o, ("row", 2usize));
    assert_eq!(compared(cx, &o), Some(DetailTarget::Commit(2)));
    assert_eq!(opened(cx, &o), Some(DetailTarget::Commit(0)));
    let (files, untracked) = compare_files(cx, &o);
    assert_eq!(files, ["a.txt", "c.txt", "gone.txt"]);
    assert!(untracked.is_empty());
    wait_until(cx, &o, "the header", |w, _| {
        w.try_find("compare-header").is_some() && w.try_find("compare:file:gone.txt").is_some()
    });
    act(cx, &o, |w, _| {
        assert!(w.try_find("compare-from").is_some() && w.try_find("compare-to").is_some())
    });

    // ⇄ goes from the newer to the older.
    act(cx, &o, |w, cx| w.click("compare-swap", cx));
    let (files, _) = compare_files(cx, &o);
    assert_eq!(files, ["a.txt", "c.txt", "gone.txt"]);
    assert!(view(&o, cx).read_with(cx, |v, _| v.compare_reversed()));

    // Ctrl+click on the second row ends it; on another, it moves there.
    secondary_click(cx, &o, ("row", 2usize));
    assert_eq!(compared(cx, &o), None);
    assert_eq!(opened(cx, &o), Some(DetailTarget::Commit(0)));
    secondary_click(cx, &o, ("row", 1usize));
    assert_eq!(compared(cx, &o), Some(DetailTarget::Commit(1)));
    secondary_click(cx, &o, ("row", 2usize));
    assert_eq!(compared(cx, &o), Some(DetailTarget::Commit(2)));
    // Ctrl+click on the row of the detail ends it too.
    secondary_click(cx, &o, ("row", 0usize));
    assert_eq!(compared(cx, &o), None);

    // Esc and ✕ go back to the detail, which stays open.
    secondary_click(cx, &o, ("row", 1usize));
    act(cx, &o, |w, cx| w.press("escape", cx));
    assert_eq!(compared(cx, &o), None);
    assert_eq!(opened(cx, &o), Some(DetailTarget::Commit(0)));
    secondary_click(cx, &o, ("row", 1usize));
    wait_until(cx, &o, "the close button", |w, _| {
        w.try_find("compare-close").is_some()
    });
    act(cx, &o, |w, cx| w.click("compare-close", cx));
    assert_eq!(compared(cx, &o), None);
    assert_eq!(opened(cx, &o), Some(DetailTarget::Commit(0)));

    // A plain click on another row leaves the comparison.
    secondary_click(cx, &o, ("row", 2usize));
    act(cx, &o, |w, cx| w.click(("row", 1usize), cx));
    assert_eq!(compared(cx, &o), None);
    assert_eq!(opened(cx, &o), Some(DetailTarget::Commit(1)));
}

#[gpui_kit::test]
fn a_file_of_the_comparison_opens_its_diff(cx: &mut TestAppContext) {
    let t = three();
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 3);
    act(cx, &o, |w, cx| w.click(("row", 0usize), cx));
    wait_until(cx, &o, "the detail", |w, _| {
        w.try_find("file:c.txt").is_some()
    });
    secondary_click(cx, &o, ("row", 2usize));
    wait_until(cx, &o, "the files", |w, _| {
        w.try_find("compare:file:a.txt").is_some()
    });
    act(cx, &o, |w, cx| w.click("compare:file:a.txt", cx));
    wait_until(cx, &o, "the diff of the comparison", |w, cx| {
        let v = o.ws.read(cx).tab_view(0).unwrap();
        v.read(cx).diff().is_some_and(|d| d.read(cx).loaded())
            && w.try_find("diff-list:gone.txt").is_some()
            && w.try_find("diff-list:c.txt").is_some()
    });
    let added = view(&o, cx).read_with(cx, |v, cx| {
        v.diff().unwrap().read(cx).additions("a.txt", cx)
    });
    assert_eq!(added, Some(1));
}

#[gpui_kit::test]
fn the_menu_compares_with_the_uncommitted_changes_which_follow_a_refresh(cx: &mut TestAppContext) {
    let t = three();
    t.write("a.txt", "working\n");
    t.write("new.txt", "u\n");
    let o = open(cx, t.path());
    wait_until(cx, &o, "the rows", |w, _| {
        w.try_find("uncommitted").is_some() && w.try_find(("row", 2usize)).is_some()
    });
    pick(cx, &o, ("row", 1usize), "Compare with Uncommitted Changes");
    assert_eq!(opened(cx, &o), Some(DetailTarget::Commit(1)));
    assert_eq!(compared(cx, &o), Some(DetailTarget::Uncommitted));
    let (files, untracked) = compare_files(cx, &o);
    assert_eq!(files, ["a.txt", "c.txt"]);
    assert_eq!(untracked, ["new.txt"]);
    wait_until(cx, &o, "the untracked group", |w, _| {
        w.try_find("compare-untracked:file:new.txt").is_some()
    });
    // ⇄ is off: the uncommitted changes are always the newer end.
    act(cx, &o, |w, _| {
        assert_eq!(w.find("compare-swap").disabled(), Some(true))
    });

    // More untracked files show after a refresh.
    t.write("more.txt", "m\n");
    let v = view(&o, cx);
    act(cx, &o, |_, cx| v.update(cx, |v, cx| v.refresh(cx)));
    wait_until(cx, &o, "the new untracked file", |_, cx| {
        let v = o.ws.read(cx).tab_view(0).unwrap();
        v.read(cx)
            .compare_files()
            .is_some_and(|(_, u)| u.iter().any(|p| p == "more.txt"))
    });
}

#[gpui_kit::test]
fn compare_with_selected_compares_the_menu_row_with_the_selected_one(cx: &mut TestAppContext) {
    let t = three();
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 3);
    act(cx, &o, |w, cx| w.click(("row", 2usize), cx));
    wait_until(cx, &o, "the detail", |w, _| {
        w.try_find("file:gone.txt").is_some()
    });
    // The row of the detail has nothing to compare with.
    let labels = menu_labels(cx, &o, ("row", 2usize), &["Compare with Selected"]);
    assert_eq!(labels, ["Compare with Selected"]);
    settle(cx, &o);
    act(cx, &o, |w, cx| w.right_click(("row", 2usize), cx));
    wait_for_menu(cx, &o);
    act(cx, &o, |w, cx| {
        let menu = w.within("popup-menu");
        assert_eq!(
            menu.find_by_label("Compare with Selected").disabled(),
            Some(true)
        );
        w.within("popup-menu").press("escape", cx);
    });

    pick(cx, &o, ("row", 0usize), "Compare with Selected");
    assert_eq!(opened(cx, &o), Some(DetailTarget::Commit(2)));
    assert_eq!(compared(cx, &o), Some(DetailTarget::Commit(0)));
    let (files, _) = compare_files(cx, &o);
    assert_eq!(files, ["a.txt", "c.txt", "gone.txt"]);
}

/// The detail of row 1 ("second"), with the menu of `file`.
fn file_menu(cx: &mut TestAppContext, o: &Open, file: &str) -> SharedString {
    wait_for_rows(cx, o, 3);
    if opened(cx, o).is_none() {
        act(cx, o, |w, cx| w.click(("row", 1usize), cx));
    }
    let id = id(format!("file:{file}"));
    let wait = id.clone();
    wait_until(cx, o, "the file", move |w, _| {
        w.try_find(wait.clone()).is_some()
    });
    id
}

#[gpui_kit::test]
fn the_menu_of_a_file_resets_it_to_the_revision(cx: &mut TestAppContext) {
    let t = three();
    t.write("a.txt", "working\n");
    let o = open(cx, t.path());
    wait_until(cx, &o, "the uncommitted row", |w, _| {
        w.try_find("uncommitted").is_some()
    });
    let file = file_menu(cx, &o, "a.txt");
    pick(cx, &o, file, "Reset File to this Revision…");
    wait_until(cx, &o, "the confirmation", |w, _| {
        w.try_find("dialog-ok").is_some()
    });
    act(cx, &o, |w, cx| w.click("dialog-ok", cx));
    wait_until(cx, &o, "the file reset", |_, _| {
        std::fs::read_to_string(t.path().join("a.txt")).unwrap() == "2\n"
    });
    assert_eq!(t.git(&["status", "--porcelain"]).trim(), "");
}

#[gpui_kit::test]
fn a_deleted_file_cannot_be_viewed_or_reset(cx: &mut TestAppContext) {
    let t = three();
    let o = open(cx, t.path());
    let file = file_menu(cx, &o, "gone.txt");
    settle(cx, &o);
    act(cx, &o, |w, cx| w.right_click(file, cx));
    wait_for_menu(cx, &o);
    act(cx, &o, |w, cx| {
        let menu = w.within("popup-menu");
        for l in [
            "View File at this Revision",
            "Reset File to this Revision…",
            "Open File",
        ] {
            assert_eq!(menu.find_by_label(l).disabled(), Some(true), "{l}");
        }
        assert_ne!(
            menu.find_by_label("Copy Relative Path").disabled(),
            Some(true)
        );
        w.within("popup-menu").press("escape", cx);
    });
}

fn file_view(cx: &mut TestAppContext, o: &Open) -> Entity<FileView> {
    let mut found = None;
    wait_until(cx, o, "the file view", |_, cx| {
        let v = o.ws.read(cx).tab_view(0).unwrap();
        found = v
            .read(cx)
            .file_view()
            .filter(|f| f.read(cx).loaded())
            .cloned();
        found.is_some()
    });
    found.unwrap()
}

#[gpui_kit::test]
fn view_file_shows_it_at_the_revision_and_escape_goes_back(cx: &mut TestAppContext) {
    let t = three();
    t.write("a.txt", "working\n");
    let o = open(cx, t.path());
    wait_until(cx, &o, "the uncommitted row", |w, _| {
        w.try_find("uncommitted").is_some()
    });
    let file = file_menu(cx, &o, "a.txt");
    pick(cx, &o, file, "View File at this Revision");
    let f = file_view(cx, &o);
    assert_eq!(f.read_with(cx, |f, cx| f.text(cx)).as_deref(), Some("2\n"));
    act(cx, &o, |w, _| {
        assert!(w.try_find("file-text").is_some());
        assert!(w.try_find("file-title").is_some());
    });
    act(cx, &o, |w, cx| w.press("escape", cx));
    wait_until(cx, &o, "the detail again", |w, _| {
        w.try_find("file-view").is_none() && w.try_find("file:a.txt").is_some()
    });
}

#[gpui_kit::test]
fn a_binary_file_is_not_shown(cx: &mut TestAppContext) {
    let mut t = TestRepo::new();
    t.write("a.bin", [0u8, 1, 2, 3]);
    t.commit_all("binary");
    let o = open(cx, t.path());
    wait_for_rows(cx, &o, 1);
    act(cx, &o, |w, cx| w.click(("row", 0usize), cx));
    wait_until(cx, &o, "the file", |w, _| {
        w.try_find("file:a.bin").is_some()
    });
    pick(cx, &o, "file:a.bin", "View File at this Revision");
    file_view(cx, &o);
    act(cx, &o, |w, _| {
        assert!(w.try_find("file-binary").is_some());
        assert!(w.try_find("file-text").is_none());
    });
}

#[gpui_kit::test]
fn the_file_list_of_the_diff_view_has_the_menu(cx: &mut TestAppContext) {
    let t = three();
    let o = open(cx, t.path());
    let file = file_menu(cx, &o, "a.txt");
    act(cx, &o, |w, cx| w.click(file, cx));
    wait_until(cx, &o, "the diff view", |w, _| {
        w.try_find("diff-list:a.txt").is_some()
    });
    pick(cx, &o, "diff-list:a.txt", "View File at this Revision");
    let f = file_view(cx, &o);
    assert_eq!(f.read_with(cx, |f, cx| f.text(cx)).as_deref(), Some("2\n"));
    // Esc goes back to the diff view it came from.
    act(cx, &o, |w, cx| w.press("escape", cx));
    wait_until(cx, &o, "the diff view again", |w, _| {
        w.try_find("file-view").is_none() && w.try_find("diff-view").is_some()
    });
}
