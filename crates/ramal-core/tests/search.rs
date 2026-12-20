//! The finder (PRD 02, stories 2-5 and 7): which rows match a query, by
//! which fields, with case and regular expressions, and how Enter and
//! Shift+Enter move from one match to the next.

use std::sync::mpsc;
use std::time::Duration;

use ramal_core::search::{self, Pattern, Query, Step};
use ramal_core::{History, HistoryConfig, LoadEvent, RepoSession};
use ramal_git::Repo;
use ramal_test_support::TestRepo;

fn load(repo: &TestRepo) -> History {
    let mut s = RepoSession::new(Repo::open(repo.git_exe(), repo.path()).unwrap());
    let (tx, rx) = mpsc::channel();
    s.load_history(HistoryConfig::default(), move |e| {
        let _ = tx.send(e);
    });
    loop {
        match rx.recv_timeout(Duration::from_secs(60)).unwrap() {
            LoadEvent::Snapshot(h) if h.is_complete() => return h,
            LoadEvent::Snapshot(_) => {}
            LoadEvent::Failed(e) => panic!("{e}"),
        }
    }
}

fn text(t: &str) -> Query {
    Query {
        text: t.to_string(),
        ..Query::default()
    }
}

/// The date of a row as the graph would show it: here, a fixed text.
fn date(r: usize) -> String {
    format!("2026-12-{:02} 10:00", r + 1)
}

/// The subjects of the rows that match `q`, top first.
fn found(h: &History, q: &Query) -> Vec<String> {
    let p = Pattern::new(q).unwrap().expect("a query");
    search::scan(h, 0..h.len(), &p, date)
        .into_iter()
        .map(|r| h.subject(r).to_string())
        .collect()
}

/// Rows, top first:
///   0  stash@{0}: On main: WIP lento     (a stash of a change on 1)
///   1  Arregla el parser                 main, tag v1.0, origin/feature
///   2  Añade README                      by Ana <ana@ejemplo.org>
///   3  first
fn repo() -> (TestRepo, String) {
    let mut t = TestRepo::new();
    t.commit("first");
    t.commit_as("Ana", "ana@ejemplo.org", "Añade README");
    let fix = t.commit("Arregla el parser");
    t.tag("v1.0");
    t.remote_branch("feature", &fix);
    t.write("a.txt", "a");
    t.git(&["add", "a.txt"]);
    t.stash("WIP lento", false);
    (t, fix)
}

#[test]
fn a_query_matches_subject_author_email_date_and_refs() {
    let (t, fix) = repo();
    let h = load(&t);
    assert_eq!(h.len(), 4);
    let cases: &[(&str, &[&str])] = &[
        // Subject, contained and without case.
        ("parser", &["Arregla el parser"]),
        ("ARREGLA", &["Arregla el parser"]),
        // Author name and email.
        ("ana", &["Añade README"]),
        ("ejemplo.org", &["Añade README"]),
        // The date as shown.
        ("2026-12-03", &["Añade README"]),
        // Branches, tags and remote branches.
        ("main", &["On main: WIP lento", "Arregla el parser"]),
        ("v1.0", &["Arregla el parser"]),
        ("origin/feat", &["Arregla el parser"]),
        // The stash, by its name and its message.
        ("stash@{0}", &["On main: WIP lento"]),
        ("lento", &["On main: WIP lento"]),
        ("nada de esto", &[]),
    ];
    for (q, want) in cases {
        assert_eq!(found(&h, &text(q)), *want, "query {q:?}");
    }
    // A hash, by a prefix of 4 or more characters, in any case.
    assert_eq!(found(&h, &text(&fix[..7])), ["Arregla el parser"]);
    assert_eq!(
        found(&h, &text(&fix[..4].to_uppercase())),
        ["Arregla el parser"]
    );
    // Not the middle of a hash, and not 3 characters.
    assert!(!found(&h, &text(&fix[1..9])).contains(&"Arregla el parser".to_string()));
    let three = Pattern::new(&text(&fix[..3])).unwrap().unwrap();
    assert!(!three.hash_matches(&fix));
}

#[test]
fn match_case_and_regex_change_what_matches() {
    let (t, _) = repo();
    let h = load(&t);
    let q = |text: &str, match_case: bool, regex: bool| Query {
        text: text.to_string(),
        match_case,
        regex,
    };
    let cases: &[(Query, &[&str])] = &[
        (q("readme", false, false), &["Añade README"]),
        (q("readme", true, false), &[]),
        (q("README", true, false), &["Añade README"]),
        // Without .*, the regex characters are plain text.
        (q("^Arr", false, false), &[]),
        (q("^Arr", false, true), &["Arregla el parser"]),
        (q("^(first|añade)", false, true), &["Añade README", "first"]),
        (q("^(first|añade)", true, true), &["first"]),
        // Accents are letters like any other.
        (q("AÑADE", false, false), &["Añade README"]),
    ];
    for (query, want) in cases {
        assert_eq!(found(&h, query), *want, "query {query:?}");
    }
}

#[test]
fn an_invalid_regex_does_not_search_and_an_empty_query_finds_nothing() {
    let bad = Query {
        text: "(sin cerrar".to_string(),
        regex: true,
        ..Query::default()
    };
    assert!(Pattern::new(&bad).is_err());
    // As text it is fine.
    assert!(Pattern::new(&text("(sin cerrar")).unwrap().is_some());
    assert!(Pattern::new(&text("")).unwrap().is_none());
}

#[test]
fn the_text_found_is_marked_in_each_field() {
    let p = Pattern::new(&text("ar")).unwrap().unwrap();
    assert_eq!(p.ranges("Arregla el parser"), [0..2, 12..14]);
    let re = Pattern::new(&Query {
        text: "x*".to_string(),
        regex: true,
        ..Query::default()
    })
    .unwrap()
    .unwrap();
    // A regex that matches nothing visible marks nothing.
    assert!(re.ranges("abc").is_empty());
}

#[test]
fn only_new_rows_are_scanned_as_the_history_grows() {
    let (t, _) = repo();
    let h = load(&t);
    let p = Pattern::new(&text("a")).unwrap().unwrap();
    let all = search::scan(&h, 0..h.len(), &p, date);
    let mut parts = search::scan(&h, 0..2, &p, date);
    parts.extend(search::scan(&h, 2..h.len(), &p, date));
    assert_eq!(all, parts);
}

#[test]
fn enter_goes_down_to_older_matches_and_wraps_once_all_is_loaded() {
    let m = [2, 5, 9];
    // From no match: the first one.
    assert_eq!(search::step(&m, None, true, true), Step::To(2));
    assert_eq!(search::step(&m, Some(2), true, true), Step::To(5));
    // From a row between matches.
    assert_eq!(search::step(&m, Some(6), true, true), Step::To(9));
    assert_eq!(search::step(&m, Some(9), true, true), Step::Wrapped(2));
    // Shift+Enter goes up, and wraps to the last.
    assert_eq!(search::step(&m, Some(5), false, true), Step::To(2));
    assert_eq!(search::step(&m, Some(2), false, true), Step::Wrapped(9));
    assert_eq!(search::step(&m, None, false, true), Step::Wrapped(9));
    // Nothing to go to.
    assert_eq!(search::step(&[], None, true, true), Step::Nothing);
}

#[test]
fn past_the_last_loaded_match_it_offers_to_search_the_whole_history() {
    let m = [2, 5];
    assert_eq!(search::step(&m, Some(2), true, false), Step::To(5));
    // More rows may match: it never wraps nor loads by itself.
    assert_eq!(search::step(&m, Some(5), true, false), Step::End);
    assert_eq!(search::step(&m, Some(2), false, false), Step::End);
    assert_eq!(search::step(&[], None, true, false), Step::End);
}

#[test]
fn typing_starts_at_the_first_match_from_the_selection() {
    let m = [2, 5, 9];
    assert_eq!(search::first_from(&m, 0), Some(2));
    assert_eq!(search::first_from(&m, 5), Some(5));
    assert_eq!(search::first_from(&m, 6), Some(9));
    // Below the last one: back to the first.
    assert_eq!(search::first_from(&m, 10), Some(2));
    assert_eq!(search::first_from(&[], 0), None);
}

#[test]
fn the_counter_says_which_match_of_how_many() {
    let m = [2, 5, 9];
    assert_eq!(search::position(&m, Some(5)), Some(2));
    assert_eq!(search::position(&m, Some(6)), None);
    assert_eq!(search::position(&m, None), None);
}
