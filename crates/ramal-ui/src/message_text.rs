//! A message as the views draw it (PRD 02, stories 46-48), from the spans
//! of `ramal_core::message`: the text and its marks for a row of the graph,
//! and, for the detail, Markdown that the Kit's `TextView` draws with
//! selection, links and the code font.
//!
//! That Markdown is written by Ramal, never the message itself: everything
//! that is not a mark found by the tokenizer is escaped, indentation uses
//! no-break spaces and each line ends in a hard break, so headings, lists,
//! blocks, HTML and autolinks never appear and no line is joined.

use std::ops::Range;

use ramal_core::message::{Marks, Span};
use rust_i18n::t;

/// One line of text and the ranges (UTF-8 offsets) of its marks, in order
/// and without overlap. Links are plain text here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Flat {
    pub text: String,
    pub marks: Vec<(Range<usize>, Marks)>,
}

/// The spans of a subject as one string with its marks.
pub fn flatten(spans: &[Span]) -> Flat {
    let mut flat = Flat::default();
    for s in spans {
        let start = flat.text.len();
        flat.text.push_str(&s.text);
        if s.marks != Marks::default() {
            flat.marks.push((start..flat.text.len(), s.marks));
        }
    }
    flat
}

/// Markdown for a `TextView`, with where each link is in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarkdownSource {
    pub source: String,
    /// The source range of each link (`[text](<url>)`) and its URL.
    pub links: Vec<(Range<usize>, String)>,
}

impl MarkdownSource {
    /// The URL of the link at a source offset, if there is one.
    pub fn link_at(&self, offset: usize) -> Option<&str> {
        self.links
            .iter()
            .find(|(r, _)| r.contains(&offset))
            .map(|(_, url)| url.as_str())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Strike,
    Bold,
    Italic,
}

impl Mark {
    const ALL: [Mark; 3] = [Mark::Strike, Mark::Bold, Mark::Italic];

    fn on(self, m: Marks) -> bool {
        match self {
            Mark::Strike => m.strike,
            Mark::Bold => m.bold,
            Mark::Italic => m.italic,
        }
    }

    fn delimiter(self) -> &'static str {
        match self {
            Mark::Strike => "~~",
            Mark::Bold => "**",
            Mark::Italic => "*",
        }
    }
}

/// The spans of a message as Markdown that shows exactly them.
pub fn to_markdown(spans: &[Span]) -> MarkdownSource {
    let mut out = MarkdownSource::default();
    let mut open: Vec<Mark> = Vec::new();
    let mut line_start = true;
    // A message never ends in a line break; a trailing hard break would show.
    let end = spans
        .iter()
        .rposition(|s| s.text.chars().any(|c| c != '\n'))
        .map_or(0, |i| i + 1);
    for (i, s) in spans[..end].iter().enumerate() {
        let text = if i + 1 == end {
            s.text.trim_end_matches('\n')
        } else {
            &s.text
        };
        // Close what this span does not have, and what was opened after it.
        let keep = open.iter().take_while(|m| m.on(s.marks)).count();
        for m in open.drain(keep..).rev() {
            out.source.push_str(m.delimiter());
        }
        for m in Mark::ALL {
            if m.on(s.marks) && !open.contains(&m) {
                out.source.push_str(m.delimiter());
                open.push(m);
            }
        }
        if let Some(url) = &s.link {
            let start = out.source.len();
            out.source.push('[');
            escape(text, &mut line_start, &mut out.source);
            out.source.push_str("](<");
            out.source.push_str(&url.replace('\\', "\\\\"));
            out.source.push_str(">)");
            out.links.push((start..out.source.len(), url.clone()));
        } else if s.marks.code {
            code(text, &mut out.source);
            line_start = false;
        } else {
            escape(text, &mut line_start, &mut out.source);
        }
    }
    for m in open.drain(..).rev() {
        out.source.push_str(m.delimiter());
    }
    out
}

/// Plain text: ASCII punctuation escaped, a line break as a hard break, and
/// the indentation as no-break spaces (an indented line is not code).
fn escape(text: &str, line_start: &mut bool, out: &mut String) {
    for c in text.chars() {
        match c {
            '\n' => {
                out.push_str("\\\n");
                *line_start = true;
                continue;
            }
            ' ' if *line_start => out.push('\u{a0}'),
            '\t' if *line_start => out.push_str("\u{a0}\u{a0}\u{a0}\u{a0}"),
            c if c.is_ascii_punctuation() => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
        if !matches!(c, ' ' | '\t') {
            *line_start = false;
        }
    }
}

/// A code span: a fence longer than any run of backticks inside, and one
/// space on each side, which Markdown takes away again.
fn code(text: &str, out: &mut String) {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest + 1);
    out.push_str(&fence);
    out.push(' ');
    out.push_str(text);
    out.push(' ');
    out.push_str(&fence);
}

/// The colour of the "Signature" row (PRD 02, stories 43 and 44).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Green.
    Good,
    /// Dimmed green.
    Unknown,
    /// Amber.
    Warning,
    /// Red.
    Danger,
    /// Grey: it could not be checked.
    Muted,
}

/// The text of the "Signature" row, its colour and its tooltip (the
/// fingerprint, the key and the trust), in the current language.
pub fn signature_text(s: &ramal_git::Signature) -> (String, Tone, String) {
    use ramal_git::{SignatureStatus, Unverified};
    let signer = if s.signer.is_empty() {
        t!("detail.signature_unknown_signer").to_string()
    } else {
        s.signer.clone()
    };
    let (text, tone) = match &s.status {
        SignatureStatus::Good => (t!("detail.signature_good", signer = signer), Tone::Good),
        SignatureStatus::GoodUnknownValidity => (
            t!("detail.signature_good_unknown", signer = signer),
            Tone::Unknown,
        ),
        SignatureStatus::Expired => (
            t!("detail.signature_expired", signer = signer),
            Tone::Warning,
        ),
        SignatureStatus::Revoked => (
            t!("detail.signature_revoked", signer = signer),
            Tone::Danger,
        ),
        SignatureStatus::Bad => (t!("detail.signature_bad", signer = signer), Tone::Danger),
        SignatureStatus::Unverified(why) => {
            let reason = match why {
                Unverified::MissingKey => t!("detail.signature_missing_key"),
                Unverified::NoAllowedSigners => t!("detail.signature_no_allowed_signers"),
                Unverified::CannotSpawn(program) => {
                    t!("detail.signature_cannot_spawn", program = program)
                }
                Unverified::Other(said) if !said.is_empty() => said.clone().into(),
                Unverified::Other(_) => t!("detail.signature_unknown_reason"),
            };
            (
                t!("detail.signature_unverified", reason = reason),
                Tone::Muted,
            )
        }
    };
    let dash = |v: &str| {
        if v.is_empty() {
            "—".to_string()
        } else {
            v.to_string()
        }
    };
    let details = t!(
        "detail.signature_details",
        fingerprint = dash(&s.fingerprint),
        key = dash(&s.key),
        trust = dash(&s.trust)
    );
    (text.to_string(), tone, details.to_string())
}
