//! How a commit message is shown (PRD 02, stories 46-48): gitmoji
//! shortcodes as their emoji, the inline Markdown marks (`` `code` ``,
//! `**bold**`, `*italic*`, `~~struck~~`) and `http(s)://` links. A tokenizer
//! of its own: no headings, lists or blocks, and every line break stays.
//!
//! The marks follow the CommonMark rules for where a delimiter can open or
//! close (left- and right-flanking runs; `_` never inside a word), so that
//! what is marked here is what a Markdown renderer would mark too.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::OnceLock;

use crate::integrations::{IssueLink, IssueLinker};

/// `gitmojis.json` of `carloscuesta/gitmoji`, MIT (`assets/LICENSE-gitmoji`),
/// copied as is from commit `5b1f5f5c1042437127cacd1f6777aa2c10306972`
/// (25-11-2026, package `gitmojis` 3.15.0 plus `:t-rex:`).
const GITMOJIS: &str = include_str!("../assets/gitmojis.json");

#[derive(serde::Deserialize)]
struct Gitmojis<'a> {
    #[serde(borrow)]
    gitmojis: Vec<Gitmoji<'a>>,
}

#[derive(serde::Deserialize)]
struct Gitmoji<'a> {
    emoji: &'a str,
    code: &'a str,
}

/// Shortcode, without its colons, to emoji.
fn gitmojis() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| {
        let list: Gitmojis<'static> =
            serde_json::from_str(GITMOJIS).expect("gitmojis.json is valid");
        list.gitmojis
            .into_iter()
            .filter_map(|g| Some((g.code.strip_prefix(':')?.strip_suffix(':')?, g.emoji)))
            .collect()
    })
}

/// The emoji of a gitmoji shortcode, given without its colons.
pub fn gitmoji(shortcode: &str) -> Option<&'static str> {
    gitmojis().get(shortcode).copied()
}

/// How many shortcodes the list has.
pub fn gitmoji_count() -> usize {
    gitmojis().len()
}

/// Characters of a shortcode, as Git Graph takes them (`:t-rex:` has a `-`).
fn shortcode_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '+'
}

/// `:sparkles:` → ✨. Unknown shortcodes stay as they are.
pub fn replace_shortcodes(text: &str) -> Cow<'_, str> {
    if !text.contains(':') {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut changed = false;
    while let Some(start) = rest.find(':') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let name_len = after
            .char_indices()
            .find(|(_, c)| !shortcode_char(*c))
            .map_or(after.len(), |(i, _)| i);
        let emoji = (name_len > 0 && after[name_len..].starts_with(':'))
            .then(|| gitmoji(&after[..name_len]))
            .flatten();
        match emoji {
            Some(e) => {
                out.push_str(e);
                rest = &after[name_len + 1..];
                changed = true;
            }
            None => {
                out.push(':');
                rest = after;
            }
        }
    }
    if !changed {
        return Cow::Borrowed(text);
    }
    out.push_str(rest);
    Cow::Owned(out)
}

/// What a message is shown with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MessageFormat {
    /// The inline Markdown marks (story 47).
    pub markdown: bool,
    /// gitmoji shortcodes as emoji (story 46).
    pub shortcodes: bool,
}

impl Default for MessageFormat {
    fn default() -> Self {
        Self {
            markdown: true,
            shortcodes: true,
        }
    }
}

/// The marks on a piece of text. Code keeps the marks around it, but no
/// mark is read inside it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Marks {
    pub code: bool,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
}

/// A piece of a message, as shown: without the delimiters of its marks and
/// with the shortcodes replaced (except in code and links).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub marks: Marks,
    /// The URL, for a link; it is also the text.
    pub link: Option<String>,
}

impl Span {
    fn plain(text: &str, marks: Marks) -> Self {
        Self {
            text: text.to_string(),
            marks,
            link: None,
        }
    }
}

/// The spans of a message, line breaks included as `\n` in plain spans.
/// Neighbours with the same marks are joined.
pub fn spans(text: &str, format: MessageFormat) -> Vec<Span> {
    spans_linked(text, format, None)
}

/// [`spans`], with the issues that `linker` finds in each line as links
/// too (PRD 04, story 19): never over a URL, and not inside code. The link
/// of an issue keeps its text (`#12`) and opens its URL. The regex runs on
/// each line as written, so `^` is the start of a line.
pub fn spans_linked(text: &str, format: MessageFormat, linker: Option<&IssueLinker>) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            push(&mut out, Span::plain("\n", Marks::default()));
        }
        let line = line.strip_suffix('\r').unwrap_or(line);
        let issues = linker.map(|l| issues_in(line, l)).unwrap_or_default();
        let at = Issues {
            base: 0,
            list: &issues,
        };
        inline(line, at, Marks::default(), format.markdown, &mut out);
    }
    if format.shortcodes {
        for s in &mut out {
            if !s.marks.code
                && s.link.is_none()
                && let Cow::Owned(t) = replace_shortcodes(&s.text)
            {
                s.text = t;
            }
        }
    }
    out
}

/// The text of a message as shown, without marks: for the tooltip and for
/// anything that cannot draw them.
pub fn shown_text(text: &str, format: MessageFormat) -> String {
    spans(text, format).into_iter().map(|s| s.text).collect()
}

fn push(out: &mut Vec<Span>, span: Span) {
    if span.text.is_empty() {
        return;
    }
    match out.last_mut() {
        Some(last) if last.link.is_none() && span.link.is_none() && last.marks == span.marks => {
            last.text.push_str(&span.text);
        }
        _ => out.push(span),
    }
}

/// The issues of a line that do not touch any of its URLs.
fn issues_in(line: &str, linker: &IssueLinker) -> Vec<IssueLink> {
    let mut urls = Vec::new();
    let mut i = 0;
    while i < line.len() {
        match url_at(line, i) {
            Some(len) => {
                urls.push(i..i + len);
                i += len;
            }
            None => i += line[i..].chars().next().map_or(1, char::len_utf8),
        }
    }
    let mut issues = linker.links(line);
    issues.retain(|l| {
        !urls
            .iter()
            .any(|u| u.start < l.range.end && l.range.start < u.end)
    });
    issues
}

/// The issues of a line, and where the text being read starts in it.
#[derive(Clone, Copy)]
struct Issues<'a> {
    base: usize,
    list: &'a [IssueLink],
}

impl Issues<'_> {
    /// The issue that starts at `i` of a text of `len` bytes, if it ends
    /// inside it.
    fn at(&self, i: usize, len: usize) -> Option<&IssueLink> {
        let (start, end) = (self.base + i, self.base + len);
        self.list
            .iter()
            .find(|l| l.range.start == start && l.range.end <= end)
    }

    fn inside(self, offset: usize) -> Self {
        Self {
            base: self.base + offset,
            ..self
        }
    }
}

/// One line, or the inside of a mark, with the marks around it.
fn inline(s: &str, issues: Issues, marks: Marks, markdown: bool, out: &mut Vec<Span>) {
    let mut plain = 0;
    let mut i = 0;
    while i < s.len() {
        let rest = &s[i..];
        if let Some(issue) = issues.at(i, s.len()) {
            push(out, Span::plain(&s[plain..i], marks));
            out.push(Span {
                text: issue.text.clone(),
                marks,
                link: Some(issue.url.clone()),
            });
            i += issue.text.len();
            plain = i;
            continue;
        }
        if let Some(len) = url_at(s, i) {
            push(out, Span::plain(&s[plain..i], marks));
            out.push(Span {
                text: s[i..i + len].to_string(),
                marks,
                link: Some(s[i..i + len].to_string()),
            });
            i += len;
            plain = i;
            continue;
        }
        let c = rest.chars().next().expect("not at the end");
        if markdown && c == '`' {
            let run = run_len(rest, '`');
            if let Some(close) = closing_backticks(&s[i + run..], run) {
                push(out, Span::plain(&s[plain..i], marks));
                let inside = &s[i + run..i + run + close];
                let code = Marks {
                    code: true,
                    ..marks
                };
                push(out, Span::plain(inside, code));
                i += run + close + run;
                plain = i;
            } else {
                i += run;
            }
            continue;
        }
        if markdown && matches!(c, '*' | '_' | '~') {
            let Some((delim, inner, end)) = emphasis(s, i) else {
                // A run is one thing: it opens whole or not at all.
                i += run_len(rest, c);
                continue;
            };
            push(out, Span::plain(&s[plain..i], marks));
            let mut m = marks;
            match delim {
                "**" | "__" => m.bold = true,
                "*" | "_" => m.italic = true,
                _ => m.strike = true,
            }
            let offset = inner.as_ptr() as usize - s.as_ptr() as usize;
            inline(inner, issues.inside(offset), m, markdown, out);
            i = end;
            plain = i;
            continue;
        }
        i += c.len_utf8();
    }
    push(out, Span::plain(&s[plain..], marks));
}

fn run_len(s: &str, c: char) -> usize {
    s.chars().take_while(|x| *x == c).count() * c.len_utf8()
}

/// Where the run of exactly `n` backticks that closes a code span starts.
fn closing_backticks(s: &str, n: usize) -> Option<usize> {
    let mut i = 0;
    while i < s.len() {
        if s[i..].starts_with('`') {
            let run = run_len(&s[i..], '`');
            if run == n {
                return Some(i);
            }
            i += run;
        } else {
            i += s[i..].chars().next()?.len_utf8();
        }
    }
    None
}

fn before(s: &str, i: usize) -> Option<char> {
    s[..i].chars().next_back()
}

fn after(s: &str, i: usize) -> Option<char> {
    s[i..].chars().next()
}

/// Unicode whitespace, or the start or end of the line.
fn space(c: Option<char>) -> bool {
    c.is_none_or(char::is_whitespace)
}

fn punctuation(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_punctuation() || (!c.is_alphanumeric() && !c.is_whitespace()))
}

/// CommonMark: a run that can open (left-flanking) at `start..end`.
fn left_flanking(s: &str, start: usize, end: usize) -> bool {
    let (b, a) = (before(s, start), after(s, end));
    !space(a) && (!punctuation(a) || space(b) || punctuation(b))
}

/// CommonMark: a run that can close (right-flanking) at `start..end`.
fn right_flanking(s: &str, start: usize, end: usize) -> bool {
    let (b, a) = (before(s, start), after(s, end));
    !space(b) && (!punctuation(b) || space(a) || punctuation(a))
}

fn can_open(s: &str, start: usize, end: usize, c: char) -> bool {
    let left = left_flanking(s, start, end);
    match c {
        // Never inside a word: `snake_case_name`.
        '_' => left && (!right_flanking(s, start, end) || punctuation(before(s, start))),
        _ => left,
    }
}

fn can_close(s: &str, start: usize, end: usize, c: char) -> bool {
    let right = right_flanking(s, start, end);
    match c {
        '_' => right && (!left_flanking(s, start, end) || punctuation(after(s, end))),
        _ => right,
    }
}

/// A mark that opens at `i`: its delimiter, its inside and where it ends.
fn emphasis(s: &str, i: usize) -> Option<(&'static str, &str, usize)> {
    let c = after(s, i)?;
    let run = run_len(&s[i..], c);
    let candidates: &[&'static str] = match (c, run) {
        ('~', 2) => &["~~"],
        ('~', _) => &[],
        ('*', 1) => &["*"],
        ('*', _) => &["**", "*"],
        ('_', 1) => &["_"],
        (_, _) => &["__", "_"],
    };
    // The whole run must be able to open; then try the longest delimiter.
    if !can_open(s, i, i + run, c) {
        return None;
    }
    candidates.iter().find_map(|delim| {
        let open_end = i + delim.len();
        // The rest of the opening run belongs inside: `***a***`.
        let close = closer(s, i + run, delim, c)?;
        (close > open_end).then(|| (*delim, &s[open_end..close], close + delim.len()))
    })
}

/// Where the delimiter that closes a mark opened before `from` starts: the
/// end of the first run that can close and is long enough.
fn closer(s: &str, from: usize, delim: &str, c: char) -> Option<usize> {
    let mut j = from;
    while j < s.len() {
        let ch = after(s, j)?;
        if ch == '`' {
            // Marks do not close inside code.
            let run = run_len(&s[j..], '`');
            match closing_backticks(&s[j + run..], run) {
                Some(close) => j += run + close + run,
                None => j += run,
            }
            continue;
        }
        if ch != c {
            j += ch.len_utf8();
            continue;
        }
        let run = run_len(&s[j..], c);
        let fits = if c == '~' {
            run == 2
        } else {
            run >= delim.len()
        };
        if fits && can_close(s, j, j + run, c) {
            return Some(j + run - delim.len());
        }
        // A mark opened inside this one closes first: `*a **b** c*`.
        if can_open(s, j, j + run, c)
            && let Some((_, _, end)) = emphasis(s, j)
        {
            j = end;
            continue;
        }
        j += run;
    }
    None
}

/// The length of an `http(s)://` URL at `i`, if one starts there: up to
/// whitespace or `<>"`, without the punctuation that ends a sentence nor a
/// closing bracket it did not open.
fn url_at(s: &str, i: usize) -> Option<usize> {
    let rest = &s[i..];
    let scheme = ["https://", "http://"].into_iter().find(|p| {
        rest.get(..p.len())
            .is_some_and(|r| r.eq_ignore_ascii_case(p))
    })?;
    if before(s, i).is_some_and(|c| c.is_alphanumeric()) {
        return None;
    }
    let mut len = rest
        .char_indices()
        .find(|(_, c)| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '`'))
        .map_or(rest.len(), |(k, _)| k);
    loop {
        let url = &rest[..len];
        let last = url.chars().next_back()?;
        let unbalanced = |open: char, close: char| {
            last == close && url.matches(close).count() > url.matches(open).count()
        };
        let trailing = matches!(
            last,
            '.' | ',' | ':' | ';' | '!' | '?' | '\'' | '*' | '_' | '~'
        ) || unbalanced('(', ')')
            || unbalanced('[', ']')
            || unbalanced('{', '}');
        if !trailing {
            break;
        }
        len -= last.len_utf8();
    }
    (len > scheme.len()).then_some(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_has_every_gitmoji_once() {
        let list: Gitmojis = serde_json::from_str(GITMOJIS).unwrap();
        assert_eq!(list.gitmojis.len(), 75);
        assert_eq!(gitmoji_count(), 75, "no shortcode appears twice");
        for g in &list.gitmojis {
            assert!(
                g.code.starts_with(':') && g.code.ends_with(':'),
                "{}",
                g.code
            );
            assert!(
                g.code[1..g.code.len() - 1].chars().all(shortcode_char),
                "{}",
                g.code
            );
            assert!(!g.emoji.is_empty());
        }
    }
}
