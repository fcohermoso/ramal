//! The progress git writes on stderr with `--progress` (PRD 01, "Vía de
//! red"): `Phase: NN% (cur/total)[, size | speed]` lines ended by `\r`,
//! `, done.` and `\n` at the end of a phase, and the same from the server
//! after `remote: `. A pure parser fed with the bytes as they arrive.

/// An update of a phase.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    /// Sent by the server (`remote: `).
    pub remote: bool,
    /// As git names it, in English (`LC_ALL=C`), or as the server sends it.
    pub phase: String,
    /// `None` while git does not know the total.
    pub percent: Option<u8>,
    pub current: u64,
    pub total: Option<u64>,
    /// The last update of the phase (`, done.`).
    pub done: bool,
}

/// What a line of stderr is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProgressEvent {
    Progress(Progress),
    /// Anything else, as git wrote it, without trailing spaces: for the log.
    Line(String),
}

const REMOTE: &str = "remote:";

/// Cuts stderr at `\r` and `\n` and parses each piece. Bytes may arrive cut
/// anywhere; the parser keeps the unfinished piece for the next call.
#[derive(Debug, Default)]
pub struct ProgressParser {
    partial: Vec<u8>,
    /// A title that git wrote alone because the line did not fit
    /// (`COLUMNS`), for the local side and for the server.
    titles: [Option<Title>; 2],
}

#[derive(Clone, Debug)]
struct Title {
    name: String,
    /// Whether a count followed it: if not, it was a line like any other.
    counted: bool,
}

impl ProgressParser {
    pub fn new() -> Self {
        Self::default()
    }

    /// The events of the pieces that `bytes` completes.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<ProgressEvent> {
        let mut events = Vec::new();
        for &b in bytes {
            if b == b'\r' || b == b'\n' {
                let piece = std::mem::take(&mut self.partial);
                self.piece(&piece, &mut events);
            } else {
                self.partial.push(b);
            }
        }
        events
    }

    /// The events left when stderr closes.
    pub fn finish(&mut self) -> Vec<ProgressEvent> {
        let mut events = Vec::new();
        let piece = std::mem::take(&mut self.partial);
        self.piece(&piece, &mut events);
        for side in 0..2 {
            self.drop_title(side, &mut events);
        }
        events
    }

    /// Forgets the title written alone; one never counted was a line.
    fn drop_title(&mut self, side: usize, events: &mut Vec<ProgressEvent>) {
        if let Some(t) = self.titles[side].take()
            && !t.counted
        {
            events.push(ProgressEvent::Line(raw(side == 1, &format!("{}:", t.name))));
        }
    }

    fn piece(&mut self, bytes: &[u8], events: &mut Vec<ProgressEvent>) {
        let text = String::from_utf8_lossy(bytes);
        let text = text.trim_end();
        if text.trim().is_empty() {
            return;
        }
        let (remote, body) = match text.strip_prefix(REMOTE) {
            Some(rest) => (true, rest.strip_prefix(' ').unwrap_or(rest)),
            None => (false, text),
        };
        let side = usize::from(remote);
        // The counts of a title written alone, until the phase is done.
        if body.starts_with(' ')
            && let Some(title) = &mut self.titles[side]
            && let Some(c) = counter(body.trim_start())
        {
            title.counted = true;
            let name = title.name.clone();
            if c.done {
                self.titles[side] = None;
            }
            events.push(c.into_event(remote, name));
            return;
        }
        self.drop_title(side, events);
        if let Some(title) = body.strip_suffix(':')
            && is_title(title)
        {
            self.titles[side] = Some(Title {
                name: title.to_string(),
                counted: false,
            });
            return;
        }
        let parsed = body
            .split_once(": ")
            .filter(|(title, _)| is_title(title))
            .and_then(|(title, rest)| Some((title, counter(rest.trim_start())?)));
        match parsed {
            Some((title, c)) => events.push(c.into_event(remote, title.to_string())),
            None => events.push(ProgressEvent::Line(text.to_string())),
        }
    }
}

fn raw(remote: bool, body: &str) -> String {
    if remote {
        format!("{REMOTE} {body}")
    } else {
        body.to_string()
    }
}

/// A phase name: words, no colon.
fn is_title(s: &str) -> bool {
    !s.is_empty() && !s.starts_with(' ') && !s.contains(':')
}

struct Counter {
    percent: Option<u8>,
    current: u64,
    total: Option<u64>,
    done: bool,
}

impl Counter {
    fn into_event(self, remote: bool, phase: String) -> ProgressEvent {
        ProgressEvent::Progress(Progress {
            remote,
            phase,
            percent: self.percent,
            current: self.current,
            total: self.total,
            done: self.done,
        })
    }
}

/// `NN% (cur/total)[rest]` or `cur[rest]`, where the rest is empty or
/// starts with `, ` (throughput, `done.`).
fn counter(s: &str) -> Option<Counter> {
    let (number, rest) = split_digits(s)?;
    let (percent, current, total, rest) = match rest.strip_prefix("% (") {
        Some(r) => {
            let (cur, r) = split_digits(r)?;
            let r = r.strip_prefix('/')?;
            let (total, r) = split_digits(r)?;
            let r = r.strip_prefix(')')?;
            (Some(number.min(100) as u8), cur, Some(total), r)
        }
        None => (None, number, None, rest),
    };
    if !rest.is_empty() && !rest.starts_with(", ") {
        return None;
    }
    Some(Counter {
        percent,
        current,
        total,
        done: rest.ends_with(", done.") || rest.ends_with(", done"),
    })
}

fn split_digits(s: &str) -> Option<(u64, &str)> {
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    let n = s[..end].parse().ok()?;
    Some((n, &s[end..]))
}
