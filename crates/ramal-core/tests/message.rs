//! How a message is shown (PRD 02, stories 46-48): gitmoji shortcodes,
//! the inline Markdown marks and the `http(s)://` links, as a table.

use ramal_core::message::{
    Marks, MessageFormat, Span, gitmoji, replace_shortcodes, shown_text, spans, spans_linked,
};

const ALL: MessageFormat = MessageFormat {
    markdown: true,
    shortcodes: true,
};

/// The spans in a compact notation: `text` plain, `[c:text]` code,
/// `[b:…]` bold, `[i:…]` italic, `[s:…]` struck (combined: `[bi:…]`),
/// `<url>` a link.
fn show(text: &str, format: MessageFormat) -> String {
    spans(text, format).iter().map(notation).collect()
}

fn notation(s: &Span) -> String {
    if let Some(url) = &s.link {
        assert_eq!(&s.text, url);
        return format!("<{url}>");
    }
    let Marks {
        code,
        bold,
        italic,
        strike,
    } = s.marks;
    let mut tag = String::new();
    for (on, c) in [(code, 'c'), (bold, 'b'), (italic, 'i'), (strike, 's')] {
        if on {
            tag.push(c);
        }
    }
    if tag.is_empty() {
        s.text.clone()
    } else {
        format!("[{tag}:{}]", s.text)
    }
}

#[test]
fn inline_markdown_and_urls() {
    let cases: &[(&str, &str)] = &[
        ("plain text", "plain text"),
        ("use `cargo test` now", "use [c:cargo test] now"),
        ("``a ` b``", "[c:a ` b]"),
        ("`unclosed", "`unclosed"),
        ("**bold** and *italic*", "[b:bold] and [i:italic]"),
        ("__bold__ and _italic_", "[b:bold] and [i:italic]"),
        ("~~gone~~", "[s:gone]"),
        ("~single~ tilde", "~single~ tilde"),
        ("***both***", "[bi:both]"),
        ("*a **b** c*", "[i:a ][bi:b][i: c]"),
        ("**bold `code` bold**", "[b:bold ][cb:code][b: bold]"),
        ("`**not bold**`", "[c:**not bold**]"),
        // `_` never inside a word.
        ("snake_case_name", "snake_case_name"),
        ("a_b_ c", "a_b_ c"),
        // A delimiter next to a space does not open or close.
        ("2 * 3 * 4", "2 * 3 * 4"),
        ("* not a list *", "* not a list *"),
        ("**unclosed", "**unclosed"),
        ("a**b", "a**b"),
        // No headings, lists or blocks: they stay as written.
        ("# Title", "# Title"),
        ("- item", "- item"),
        ("> quote", "> quote"),
        ("    indented", "    indented"),
        // Links.
        (
            "see https://example.com/a?b=1",
            "see <https://example.com/a?b=1>",
        ),
        (
            "(see http://example.com/x).",
            "(see <http://example.com/x>).",
        ),
        (
            "https://en.wikipedia.org/wiki/Foo_(bar)",
            "<https://en.wikipedia.org/wiki/Foo_(bar)>",
        ),
        ("<https://example.com>", "<<https://example.com>>"),
        (
            "go to https://example.com, then",
            "go to <https://example.com>, then",
        ),
        ("HTTPS://EXAMPLE.COM", "<HTTPS://EXAMPLE.COM>"),
        ("🦖🦖 ñ https://e.com", "🦖🦖 ñ <https://e.com>"),
        ("xhttps://example.com", "xhttps://example.com"),
        ("https://", "https://"),
        ("ftp://example.com", "ftp://example.com"),
        // Marks are not read inside a URL.
        (
            "https://example.com/a_b_c*d*",
            "<https://example.com/a_b_c*d>*",
        ),
        (
            "**see https://example.com**",
            "[b:see ]<https://example.com>",
        ),
        ("`https://example.com`", "[c:https://example.com]"),
    ];
    for (input, expected) in cases {
        assert_eq!(&show(input, ALL), expected, "input: {input:?}");
    }
}

#[test]
fn a_link_inside_a_mark_keeps_the_mark() {
    let s = spans("**see https://example.com now**", ALL);
    assert_eq!(s[1].link.as_deref(), Some("https://example.com"));
    assert!(s[1].marks.bold);
    assert_eq!(notation(&s[2]), "[b: now]");
}

#[test]
fn line_breaks_stay_and_marks_do_not_cross_them() {
    assert_eq!(
        show("Subject\n\n**a\nb** `c\nd`\r\nend", ALL),
        "Subject\n\n**a\nb** `c\nd`\nend"
    );
    assert_eq!(show("one *it*\n  two  ", ALL), "one [i:it]\n  two  ");
}

#[test]
fn without_markdown_only_links_and_shortcodes() {
    let format = MessageFormat {
        markdown: false,
        shortcodes: true,
    };
    assert_eq!(
        show(":sparkles: **x** `y` https://e.com", format),
        "✨ **x** `y` <https://e.com>"
    );
}

#[test]
fn shortcodes_become_their_emoji() {
    let cases: &[(&str, &str)] = &[
        (":sparkles: New feature", "✨ New feature"),
        (":bug::fire: two", "🐛🔥 two"),
        (":t-rex: compat", "🦖 compat"),
        (":white_check_mark: tests", "✅ tests"),
        // Unknown ones stay as they are.
        (":not_a_gitmoji: x", ":not_a_gitmoji: x"),
        ("time 10:30:00", "time 10:30:00"),
        (":unknown:bug: x", ":unknown🐛 x"),
        ("::", "::"),
        (":", ":"),
        ("no colons", "no colons"),
    ];
    for (input, expected) in cases {
        assert_eq!(&replace_shortcodes(input), expected, "input: {input:?}");
    }
}

#[test]
fn shortcodes_in_code_and_links_stay() {
    assert_eq!(
        show(":bug: `:bug:` https://e.com/:bug:/x", ALL),
        "🐛 [c::bug:] <https://e.com/:bug:/x>"
    );
    let off = MessageFormat {
        markdown: true,
        shortcodes: false,
    };
    assert_eq!(show(":bug: fix", off), ":bug: fix");
}

#[test]
fn some_emoji_keep_their_variation_selector() {
    // ⚡️ is U+26A1 U+FE0F: the whole string is replaced.
    assert_eq!(gitmoji("zap"), Some("\u{26a1}\u{fe0f}"));
    assert_eq!(gitmoji("sparkles"), Some("✨"));
    assert_eq!(gitmoji("nope"), None);
}

#[test]
fn the_shown_text_has_no_delimiters() {
    assert_eq!(
        shown_text(":sparkles: **Add** `x` to ~~y~~", ALL),
        "✨ Add x to y"
    );
}

/// With issue links (PRD 04, story 19): `<text|url>` an issue.
fn show_issues(text: &str, format: MessageFormat) -> String {
    let linker = ramal_core::integrations::IssueLinking {
        regex: r"#(\d+)".into(),
        url: "https://x.org/$1".into(),
    }
    .compile()
    .unwrap();
    spans_linked(text, format, Some(&linker))
        .iter()
        .map(|s| match &s.link {
            Some(url) if *url != s.text => format!("<{}|{url}>", s.text),
            _ => notation(s),
        })
        .collect()
}

#[test]
fn issue_numbers_are_links_too() {
    let cases: &[(&str, &str)] = &[
        ("Fix #12", "Fix <#12|https://x.org/12>"),
        ("#1 and #2", "<#1|https://x.org/1> and <#2|https://x.org/2>"),
        // Inside a mark, the mark stays.
        ("**fix #3**", "[b:fix ]<#3|https://x.org/3>"),
        // A URL is never an issue, even with a match inside.
        (
            "see https://e.com/#4 and #5",
            "see <https://e.com/#4> and <#5|https://x.org/5>",
        ),
        // Code is not linked.
        ("`#6` #7", "[c:#6] <#7|https://x.org/7>"),
        ("one\n#8", "one\n<#8|https://x.org/8>"),
    ];
    for (text, want) in cases {
        assert_eq!(show_issues(text, ALL), *want, "{text}");
    }
}

#[test]
fn an_anchored_regex_matches_at_the_start_of_each_line() {
    let linker = ramal_core::integrations::IssueLinking {
        regex: r"^(\d+)\.".into(),
        url: "https://x.org/$1".into(),
    }
    .compile()
    .unwrap();
    let links: Vec<_> = spans_linked("12. a\n13. b 14.", ALL, Some(&linker))
        .into_iter()
        .filter_map(|s| s.link)
        .collect();
    assert_eq!(links, ["https://x.org/12", "https://x.org/13"]);
}

#[test]
fn without_a_linker_nothing_changes() {
    assert_eq!(
        spans_linked("Fix #12", ALL, None),
        spans("Fix #12", ALL)
    );
}
