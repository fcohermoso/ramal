//! The progress of network actions (PRD 01, stories 1-2): what git writes
//! on stderr with `--progress`, parsed. The fixtures are real stderr of
//! git 2.39 on Windows, with their `\r`, `remote:` lines and, with
//! `COLUMNS=20`, titles on a line of their own.

use ramal_git::{Progress, ProgressEvent, ProgressParser};

fn fixture(name: &str) -> Vec<u8> {
    let path = format!(
        "{}/tests/fixtures/progress/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(path).unwrap()
}

fn parse(bytes: &[u8], chunk: usize) -> Vec<ProgressEvent> {
    let mut p = ProgressParser::new();
    let mut events = Vec::new();
    for c in bytes.chunks(chunk) {
        events.extend(p.feed(c));
    }
    events.extend(p.finish());
    events
}

/// One line per event, with the runs of one phase folded into their first
/// and last update, so that the snapshot stays readable.
fn render(events: &[ProgressEvent]) -> String {
    let show = |p: &Progress| {
        let side = if p.remote { "remote " } else { "" };
        let pct = p.percent.map_or(String::new(), |n| format!(" {n}%"));
        let total = p.total.map_or(String::new(), |t| format!("/{t}"));
        let done = if p.done { " done" } else { "" };
        format!("{side}[{}]{pct} {}{total}{done}", p.phase, p.current)
    };
    let mut out = String::new();
    let mut i = 0;
    while i < events.len() {
        match &events[i] {
            ProgressEvent::Line(l) => {
                out.push_str(&format!("line: {l}\n"));
                i += 1;
            }
            ProgressEvent::Progress(first) => {
                let mut j = i;
                while let Some(ProgressEvent::Progress(p)) = events.get(j + 1)
                    && p.phase == first.phase
                    && p.remote == first.remote
                {
                    j += 1;
                }
                let ProgressEvent::Progress(last) = &events[j] else {
                    unreachable!()
                };
                if i == j {
                    out.push_str(&format!("{}\n", show(first)));
                } else {
                    out.push_str(&format!(
                        "{} .. {} ({} updates)\n",
                        show(first),
                        show(last),
                        j - i + 1
                    ));
                }
                i = j + 1;
            }
        }
    }
    out
}

fn check(name: &str) {
    let bytes = fixture(name);
    let whole = parse(&bytes, bytes.len().max(1));
    // However the pipe cuts the bytes, the events are the same.
    for chunk in [1, 7, 4096] {
        assert_eq!(parse(&bytes, chunk), whole, "{name} in chunks of {chunk}");
    }
    insta::assert_snapshot!(name, render(&whole));
}

#[test]
fn clone_with_remote_phases() {
    check("clone.txt");
}

#[test]
fn clone_with_titles_on_their_own_line() {
    check("clone-columns-20.txt");
    // The split lines read as the same phases as the whole ones.
    let split = parse(&fixture("clone-columns-20.txt"), 4096);
    let whole = parse(&fixture("clone.txt"), 4096);
    let phases = |e: &[ProgressEvent]| {
        e.iter()
            .filter_map(|e| match e {
                ProgressEvent::Progress(p) => Some((p.remote, p.phase.clone(), p.done)),
                ProgressEvent::Line(_) => None,
            })
            .filter(|(_, _, done)| *done)
            .collect::<Vec<_>>()
    };
    assert_eq!(phases(&split), phases(&whole));
}

#[test]
fn push_with_throughput() {
    check("push.txt");
}

#[test]
fn fetch() {
    check("fetch.txt");
}

#[test]
fn a_failed_fetch_is_only_lines() {
    check("fetch-error.txt");
}

#[test]
fn one_update() {
    let e = parse(
        b"Receiving objects:  42% (420/1000), 1.20 MiB | 2.00 MiB/s\r",
        64,
    );
    assert_eq!(
        e,
        [ProgressEvent::Progress(Progress {
            remote: false,
            phase: "Receiving objects".into(),
            percent: Some(42),
            current: 420,
            total: Some(1000),
            done: false,
        })]
    );
    // Without a total there is only the count.
    let e = parse(b"remote: Counting objects: 1234        \r", 64);
    assert_eq!(
        e,
        [ProgressEvent::Progress(Progress {
            remote: true,
            phase: "Counting objects".into(),
            percent: None,
            current: 1234,
            total: None,
            done: false,
        })]
    );
}

#[test]
fn lines_that_only_look_like_progress_are_lines() {
    let e = parse(
        b"error: 3 things went wrong\nhint: Updates were rejected\nTotal 3 (delta 0)\n",
        64,
    );
    assert_eq!(
        e,
        [
            ProgressEvent::Line("error: 3 things went wrong".into()),
            ProgressEvent::Line("hint: Updates were rejected".into()),
            ProgressEvent::Line("Total 3 (delta 0)".into()),
        ]
    );
}

#[test]
fn a_title_alone_that_is_not_followed_by_a_count_is_a_line() {
    let e = parse(b"Something:\nplain text\n", 64);
    assert_eq!(
        e,
        [
            ProgressEvent::Line("Something:".into()),
            ProgressEvent::Line("plain text".into()),
        ]
    );
}
