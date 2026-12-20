use ramal_git::{ObjectId, RefKind, parse_show_ref};

fn id(c: char) -> String {
    std::iter::repeat_n(c, 40).collect()
}

#[test]
fn classifies_heads_remotes_tags_and_peels_annotated_tags() {
    let out = format!(
        "{a} HEAD\n{a} refs/heads/main\n{b} refs/heads/feature/ñ-y\n{c} refs/remotes/origin/HEAD\n{c} refs/remotes/origin/main\n{d} refs/tags/v1\n{a} refs/tags/v1^{{}}\n{b} refs/tags/light\n{e} refs/stash\n{e} refs/notes/commits\n",
        a = id('a'),
        b = id('b'),
        c = id('c'),
        d = id('d'),
        e = id('e'),
    );
    let refs = parse_show_ref(out.as_bytes()).unwrap();
    assert_eq!(refs.head, ObjectId::from_hex(id('a').as_bytes()));
    let got: Vec<_> = refs
        .refs
        .iter()
        .map(|r| {
            (
                r.kind,
                r.name.as_str(),
                r.target.to_string().chars().next().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (RefKind::Branch, "main", 'a'),
            (RefKind::Branch, "feature/ñ-y", 'b'),
            (RefKind::RemoteHead, "origin/HEAD", 'c'),
            (RefKind::Remote, "origin/main", 'c'),
            (RefKind::Tag, "v1", 'a'),
            (RefKind::Tag, "light", 'b'),
        ]
    );
}

#[test]
fn empty_output_means_no_refs_and_garbage_is_an_error() {
    let refs = parse_show_ref(b"").unwrap();
    assert!(refs.head.is_none() && refs.refs.is_empty());
    assert!(parse_show_ref(b"not a ref line\n").is_err());
}
