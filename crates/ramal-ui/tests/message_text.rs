//! The Markdown the detail hands to `TextView` (PRD 02, stories 47 and 48),
//! read back with the parser GPUI Kit uses (`markdown` with GFM): it must
//! show exactly the spans of the tokenizer, line breaks included, and never
//! a heading, list, block, HTML or a link the tokenizer did not find.

use markdown::mdast::Node;
use markdown::{ParseOptions, to_mdast};
use ramal_core::message::{Marks, MessageFormat, Span, spans};
use ramal_git::{Signature, SignatureStatus, Unverified};
use ramal_ui::message_text::{Tone, flatten, signature_text, to_markdown};

const ALL: MessageFormat = MessageFormat {
    markdown: true,
    shortcodes: true,
};

/// `[b:text]`-style notation (see `ramal-core/tests/message.rs`).
fn tag(m: Marks) -> String {
    [
        (m.code, 'c'),
        (m.bold, 'b'),
        (m.italic, 'i'),
        (m.strike, 's'),
    ]
    .into_iter()
    .filter_map(|(on, c)| on.then_some(c))
    .collect()
}

fn piece(text: &str, m: Marks, link: Option<&str>, out: &mut Vec<(String, String, String)>) {
    let link = link.unwrap_or_default().to_string();
    match out.last_mut() {
        Some(last) if last.0 == tag(m) && last.2 == link && link.is_empty() => {
            last.1.push_str(text)
        }
        _ => out.push((tag(m), text.to_string(), link)),
    }
}

fn from_spans(s: &[Span]) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for span in s {
        piece(&span.text, span.marks, span.link.as_deref(), &mut out);
    }
    // A message shown never ends in a line break.
    while out.last().is_some_and(|p| p.1.chars().all(|c| c == '\n')) {
        out.pop();
    }
    if let Some(last) = out.last_mut() {
        last.1 = last.1.trim_end_matches('\n').to_string();
    }
    out
}

fn walk(n: &Node, m: Marks, link: Option<&str>, out: &mut Vec<(String, String, String)>) {
    let children = |m: Marks, link: Option<&str>, out: &mut Vec<_>| {
        for c in n.children().into_iter().flatten() {
            walk(c, m, link, out);
        }
    };
    match n {
        Node::Root(_) => children(m, link, out),
        Node::Paragraph(_) => children(m, link, out),
        Node::Text(t) => piece(&t.value.replace('\u{a0}', " "), m, link, out),
        Node::Break(_) => piece("\n", Marks::default(), None, out),
        Node::Strong(_) => children(Marks { bold: true, ..m }, link, out),
        Node::Emphasis(_) => children(Marks { italic: true, ..m }, link, out),
        Node::Delete(_) => children(Marks { strike: true, ..m }, link, out),
        Node::InlineCode(c) => piece(&c.value, Marks { code: true, ..m }, link, out),
        Node::Link(l) => children(m, Some(&l.url), out),
        other => panic!("unexpected Markdown node: {other:?}"),
    }
}

fn read_back(source: &str) -> Vec<(String, String, String)> {
    let tree = to_mdast(source, &ParseOptions::gfm()).unwrap();
    let mut out = Vec::new();
    walk(&tree, Marks::default(), None, &mut out);
    out
}

fn round_trip(message: &str) {
    let s = spans(message, ALL);
    let md = to_markdown(&s);
    // Leading spaces come back as no-break spaces: `walk` reads them as spaces.
    let expected = from_spans(&s);
    assert_eq!(
        read_back(&md.source),
        expected,
        "message: {message:?}\nmarkdown: {:?}",
        md.source
    );
}

#[test]
fn the_markdown_shows_the_spans_and_nothing_else() {
    for message in [
        "plain subject",
        ":sparkles: Add **bold**, *italic*, ~~struck~~ and `code`",
        "***both*** and *a **b** c*",
        "**bold `code` bold** and ``a ` b``",
        "Subject\n\nBody line one\nline two\n\n\nafter two empty lines",
        "# Not a heading\n- not a list\n> not a quote\n1. not ordered\n2) neither",
        "    indented four\n  two spaces\n x",
        "Setext?\n===\n---\n***",
        "<b>html</b> &amp; &copy; <!-- comment -->",
        "www.example.com and mail@example.com stay text",
        "see https://example.com/a_b?c=1&d=(2) and (http://x.org/y).",
        "**see https://example.com now**",
        "[not](a link) ![nor](an image) [^1]",
        "back\\slash \\* and a | table | row |\n|---|---|",
        "trailing spaces  \nand a backslash at the end\\",
        "2 * 3 * 4 and snake_case_name and a**b",
        "emoji 🦖 and accents ñ, é",
        "*(parenthesised)* and **\"quoted\"** words",
        "ends with a line break\n\n",
    ] {
        round_trip(message);
    }
}

#[test]
fn links_are_where_the_source_says() {
    let s = spans("see https://example.com and http://b.org/x", ALL);
    let md = to_markdown(&s);
    assert_eq!(md.links.len(), 2);
    for (range, url) in &md.links {
        assert!(md.source[range.clone()].contains(url.as_str()));
        assert_eq!(md.link_at(range.start + 1), Some(url.as_str()));
    }
    assert_eq!(md.link_at(0), None);
}

#[test]
fn a_subject_flattens_to_its_text_and_marks() {
    let f = flatten(&spans(":bug: Fix **the** `x` https://e.com", ALL));
    assert_eq!(f.text, "🐛 Fix the x https://e.com");
    let marked: Vec<&str> = f.marks.iter().map(|(r, _)| &f.text[r.clone()]).collect();
    assert_eq!(marked, ["the", "x"]);
}

#[test]
fn a_leading_tab_is_four_no_break_spaces() {
    let md = to_markdown(&spans("a\n\tb", ALL));
    assert_eq!(md.source, "a\\\n\u{a0}\u{a0}\u{a0}\u{a0}b");
}

fn signature(status: SignatureStatus, signer: &str, trust: &str) -> Signature {
    Signature {
        status,
        signer: signer.into(),
        key: "B705B74107BFEBC1".into(),
        fingerprint: "7AED16C1C13C9939CE7E6DC5B705B74107BFEBC1".into(),
        trust: trust.into(),
    }
}

#[test]
fn the_signature_row_says_what_git_found() {
    ramal_ui::i18n::set_language(ramal_core::settings::LanguageChoice::English);
    let ana = "Ana <ana@example.com>";
    let cases = [
        (
            SignatureStatus::Good,
            "✔ Verified: Ana <ana@example.com>",
            Tone::Good,
        ),
        (
            SignatureStatus::GoodUnknownValidity,
            "✔ Valid, unknown trust: Ana <ana@example.com>",
            Tone::Unknown,
        ),
        (
            SignatureStatus::Expired,
            "Signature or key expired: Ana <ana@example.com>",
            Tone::Warning,
        ),
        (
            SignatureStatus::Revoked,
            "Key revoked: Ana <ana@example.com>",
            Tone::Danger,
        ),
        (
            SignatureStatus::Bad,
            "Signature not valid: Ana <ana@example.com>",
            Tone::Danger,
        ),
    ];
    for (status, text, tone) in cases {
        let (t, k, _) = signature_text(&signature(status, ana, "ultimate"));
        assert_eq!((t.as_str(), k), (text, tone));
    }
    let unverified = |why| signature_text(&signature(SignatureStatus::Unverified(why), "", ""));
    for (why, text) in [
        (
            Unverified::MissingKey,
            "Signed, not verified: the key is missing",
        ),
        (
            Unverified::NoAllowedSigners,
            "Signed, not verified: gpg.ssh.allowedSignersFile is not set",
        ),
        (
            Unverified::CannotSpawn("C:/x/gpg.exe".into()),
            "Signed, not verified: C:/x/gpg.exe cannot be started",
        ),
        (Unverified::Other("odd".into()), "Signed, not verified: odd"),
        (
            Unverified::Other(String::new()),
            "Signed, not verified: unknown reason",
        ),
    ] {
        let (t, tone, _) = unverified(why);
        assert_eq!((t.as_str(), tone), (text, Tone::Muted));
    }
    let (_, _, tooltip) = signature_text(&signature(SignatureStatus::Good, ana, ""));
    assert_eq!(
        tooltip,
        "Fingerprint: 7AED16C1C13C9939CE7E6DC5B705B74107BFEBC1\nKey: B705B74107BFEBC1\nTrust: —"
    );
}
