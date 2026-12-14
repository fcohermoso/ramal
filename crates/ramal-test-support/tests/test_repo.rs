use ramal_test_support::TestRepo;

#[test]
fn same_script_gives_the_same_hashes() {
    let build = || {
        let mut r = TestRepo::new();
        let a = r.commit("first");
        r.branch("topic");
        r.checkout("topic");
        let b = r.commit("on topic");
        r.checkout("main");
        let c = r.commit("on main");
        let m = r.merge(&["topic"], "merge topic");
        (a, b, c, m)
    };
    let one = build();
    assert_eq!(one, build());
    assert_eq!(one.0.len(), 40);
}

#[test]
fn merge_records_every_parent_in_order() {
    let mut r = TestRepo::new();
    r.commit("base");
    for b in ["x", "y"] {
        r.branch(b);
        r.checkout(b);
        r.commit(b);
        r.checkout("main");
    }
    let main = r.commit("main");
    let x = r.rev_parse("x");
    let y = r.rev_parse("y");
    let m = r.merge(&["x", "y"], "octopus");
    assert_eq!(
        r.git(&["log", "-1", "--format=%P", &m]).trim(),
        format!("{main} {x} {y}")
    );
}
