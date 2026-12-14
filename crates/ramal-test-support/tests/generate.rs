use ramal_test_support::{TestRepo, generate_history};

#[test]
fn generates_exactly_the_requested_commits_with_merges_and_many_authors() {
    let repo = TestRepo::new();
    let h = generate_history(&repo, 2_000, 7);
    assert_eq!(h.commits, 2_000);
    let count = repo.git(&["rev-list", "--count", "--branches", "--tags"]);
    assert_eq!(count.trim(), "2000");
    let merges = repo.git(&["rev-list", "--count", "--merges", "--branches", "--tags"]);
    let merges: usize = merges.trim().parse().unwrap();
    assert_eq!(merges, h.merges);
    assert!(merges > 100, "{merges} merges");
    let authors = repo.git(&["log", "--branches", "--format=%ae"]);
    let mut authors: Vec<_> = authors.lines().collect();
    authors.sort_unstable();
    authors.dedup();
    assert!(authors.len() > 50, "{} authors", authors.len());
    assert!(repo.git(&["tag"]).lines().count() >= 3);
}

#[test]
fn generation_is_deterministic() {
    let tip = |seed| {
        let repo = TestRepo::new();
        generate_history(&repo, 300, seed);
        repo.rev_parse("main")
    };
    assert_eq!(tip(1), tip(1));
    assert_ne!(tip(1), tip(2));
}
