//! Branch patterns and the resolution of the branch filter against a set
//! of refs (PRD 02, stories 16, 17, 20 and 25), without git.

use ramal_core::filter::{is_pattern, pattern_matches};
use ramal_core::{BranchFilter, FilterItem};
use ramal_git::{GitRef, ObjectId, RefKind, Refs};

#[test]
fn patterns_match_short_names() {
    let cases = [
        ("release/*", "release/1.2", true),
        ("release/*", "release/1.2/hotfix", false),
        ("release/*", "release", false),
        ("release/**", "release/1.2/hotfix", true),
        ("**/fix", "fix", true),
        ("**/fix", "a/b/fix", true),
        ("**/fix", "a/b/fixes", false),
        ("feat*", "feature/x", false),
        ("feat**", "feature/x", true),
        ("v?.0", "v1.0", true),
        ("v?.0", "v10.0", false),
        ("a?b", "a/b", false),
        ("*", "main", true),
        ("*", "origin/main", false),
        ("origin/*", "origin/main", true),
        ("*/main", "origin/main", true),
        ("main", "main", true),
        ("main", "mainline", false),
        ("*-ñ", "rama-ñ", true),
        ("", "", true),
        ("**", "", true),
    ];
    for (p, name, expected) in cases {
        assert_eq!(pattern_matches(p, name), expected, "{p:?} on {name:?}");
    }
    assert!(is_pattern("release/*") && is_pattern("v?") && !is_pattern("main"));
}

fn id(c: char) -> ObjectId {
    ObjectId::from_hex(std::iter::repeat_n(c, 40).collect::<String>().as_bytes()).unwrap()
}

fn r(kind: RefKind, name: &str) -> GitRef {
    GitRef {
        kind,
        name: name.into(),
        target: id('a'),
    }
}

/// A `RefIndex` of a test: two local branches, two remote ones, its
/// `origin/HEAD`, and a tag named like a release branch.
fn refs() -> Refs {
    Refs {
        head: Some(id('a')),
        head_branch: Some("main".into()),
        refs: vec![
            r(RefKind::Branch, "main"),
            r(RefKind::Branch, "release/1.0"),
            r(RefKind::RemoteHead, "origin/HEAD"),
            r(RefKind::Remote, "origin/main"),
            r(RefKind::Remote, "origin/release/2.0"),
            r(RefKind::Tag, "release/3.0"),
        ],
    }
}

#[test]
fn the_filter_resolves_to_full_names_once_each() {
    let f = BranchFilter::new([
        FilterItem::Current,
        FilterItem::Branch("refs/heads/main".into()),
        FilterItem::Pattern("**release/*".into()),
    ]);
    let got = f.resolve(&refs());
    assert_eq!(
        got.refs,
        [
            "refs/heads/main",
            "refs/heads/release/1.0",
            "refs/remotes/origin/release/2.0"
        ]
    );
    assert_eq!(got.filter, f);
    // Not origin/HEAD, which is no branch, nor the tag.
    let got = BranchFilter::new([FilterItem::Pattern("origin/*".into())]).resolve(&refs());
    assert_eq!(got.refs, ["refs/remotes/origin/main"]);
}

#[test]
fn what_is_gone_is_dropped_and_with_nothing_left_it_is_all() {
    let f = BranchFilter::new([
        FilterItem::Branch("refs/heads/gone".into()),
        FilterItem::Pattern("release/*".into()),
    ]);
    let got = f.resolve(&refs());
    assert_eq!(
        got.filter,
        BranchFilter::new([FilterItem::Pattern("release/*".into())])
    );
    assert_eq!(got.refs, ["refs/heads/release/1.0"]);

    let got = BranchFilter::branch("refs/heads/gone").resolve(&refs());
    assert!(got.filter.is_all() && got.refs.is_empty());

    let mut detached = refs();
    detached.head_branch = None;
    assert_eq!(BranchFilter::current().resolve(&detached).refs, ["HEAD"]);
}

#[test]
fn ticking_and_unticking() {
    let f = BranchFilter::all().toggle(FilterItem::Current);
    assert_eq!(f, BranchFilter::current());
    let f = f.toggle(FilterItem::Pattern("x/*".into()));
    assert_eq!(f.items().len(), 2);
    assert!(f.contains(&FilterItem::Current));
    let f = f.without_pattern("x/*").toggle(FilterItem::Current);
    assert!(f.is_all());
    // Each once.
    assert_eq!(
        BranchFilter::new([FilterItem::Current, FilterItem::Current]),
        BranchFilter::current()
    );
}

#[test]
fn the_filter_is_saved_as_a_list() {
    let f = BranchFilter::new([
        FilterItem::Current,
        FilterItem::Branch("refs/heads/main".into()),
        FilterItem::Pattern("release/*".into()),
    ]);
    let json = serde_json::to_string(&f).unwrap();
    assert_eq!(
        json,
        r#"["current",{"branch":"refs/heads/main"},{"pattern":"release/*"}]"#
    );
    assert_eq!(serde_json::from_str::<BranchFilter>(&json).unwrap(), f);
}
