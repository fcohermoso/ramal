//! Whether there is a newer version (PRD 05, "Decisiones de tests"), against
//! a server on 127.0.0.1: nothing here leaves the machine.
//!
//! The fixtures were signed with `cargo packager signer sign` 0.11.8 and
//! keys made only for them, already thrown away: `a` and `b` are the two
//! keys that Ramal would carry, and `other` is somebody else's.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use ramal_core::update::{
    CheckError, Endpoint, InvalidSignature, MANIFEST, Update, check, current_version, verify,
};
use semver::Version;

const KEYS: [&str; 2] = [
    "RWTgLWl28kmlW144T3IjyVmOWK3HDBYsWP6MeSeFp+Td0nqT5waBUplp",
    "RWTICGdEPBUJFxpARLazdfrtA0YjfohiCBTVzu0cti0OAATKblIQhMKa",
];

/// Long enough for a busy machine.
const PATIENCE: Duration = Duration::from_secs(30);

macro_rules! fixture {
    ($name:literal) => {
        include_bytes!(concat!("fixtures/update/", $name)).as_slice()
    };
}

/// What the server answers to a path.
#[derive(Clone)]
enum Answer {
    /// The status line without its version, and the body.
    With(&'static str, Vec<u8>),
    Redirect(&'static str),
    /// Nothing: it reads the request and waits.
    Silence,
}

fn ok(body: &[u8]) -> Answer {
    Answer::With("200 OK", body.to_vec())
}

/// Serves until the process ends; the requests, as they arrive.
fn serve(answers: Vec<(&'static str, Answer)>) -> (u16, Receiver<Vec<String>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut silent = Vec::new();
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            // One request per connection: the answers close it.
            let request = read_request(&stream);
            let path = request[0].split(' ').nth(1).unwrap_or_default().to_string();
            let _ = tx.send(request);
            let answer = answers.iter().find(|(p, _)| *p == path);
            match answer.map(|(_, a)| a.clone()) {
                Some(Answer::With(status, body)) => reply(&mut stream, status, "", &body),
                Some(Answer::Redirect(to)) => {
                    let location = format!("Location: {to}\r\n");
                    reply(&mut stream, "302 Found", &location, b"");
                }
                Some(Answer::Silence) => silent.push(stream),
                None => reply(&mut stream, "404 Not Found", "", b"Not Found"),
            }
        }
    });
    (port, rx)
}

fn read_request(stream: &TcpStream) -> Vec<String> {
    let lines = BufReader::new(stream).lines();
    let head = lines
        .map_while(Result::ok)
        .take_while(|l| !l.is_empty())
        .collect::<Vec<_>>();
    if head.is_empty() {
        vec![String::new()]
    } else {
        head
    }
}

fn reply(stream: &mut TcpStream, status: &str, headers: &str, body: &[u8]) {
    let length = body.len();
    let head = format!(
        "HTTP/1.1 {status}\r\n{headers}Content-Length: {length}\r\nConnection: close\r\n\r\n"
    );
    // The client may leave before the end of a body that is too large.
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
}

fn version(v: &str) -> Version {
    Version::parse(v).unwrap()
}

/// Checks from the 0.6.0 against a server with these answers.
fn check_with(answers: Vec<(&'static str, Answer)>) -> Result<Option<Update>, CheckError> {
    let (port, _) = serve(answers);
    check(
        &Endpoint::loopback(port, &KEYS, PATIENCE),
        &version("0.6.0"),
    )
}

/// Checks a manifest with its signature, from the version `current`.
fn check_from(
    current: &str,
    manifest: &[u8],
    signature: &[u8],
) -> Result<Option<Update>, CheckError> {
    let (port, _) = serve(vec![
        ("/latest.json", ok(manifest)),
        ("/latest.json.sig", ok(signature)),
    ]);
    check(
        &Endpoint::loopback(port, &KEYS, PATIENCE),
        &version(current),
    )
}

fn new_version() -> Update {
    let releases = "https://github.com/fcohermoso/ramal/releases";
    Update {
        version: version("0.7.0"),
        url: format!("{releases}/download/v0.7.0/ramal_0.7.0_x64-setup.exe"),
        signature: String::from_utf8(fixture!("installer.a.sig").to_vec()).unwrap(),
        notes: format!("{releases}/tag/v0.7.0"),
    }
}

#[test]
fn only_a_newer_stable_version_is_an_update() {
    let from = |current| check_from(current, fixture!("new.json"), fixture!("new.a.sig"));
    assert_eq!(from("0.6.0"), Ok(Some(new_version())));
    assert_eq!(from("0.6.10"), Ok(Some(new_version())));
    // Whoever runs a candidate of it gets the final one.
    assert_eq!(from("0.7.0-rc.1"), Ok(Some(new_version())));
    assert_eq!(from("0.7.0"), Ok(None), "the same");
    assert_eq!(from("0.7.0+local"), Ok(None), "the same, by precedence");
    assert_eq!(from("0.10.0"), Ok(None), "older, not by its text");
    let candidate = check_from(
        "0.6.0",
        fixture!("prerelease.json"),
        fixture!("prerelease.a.sig"),
    );
    assert_eq!(candidate, Ok(None), "a pre-release is not announced");
}

#[test]
fn either_key_signs_the_manifest_and_no_other() {
    let signed = |signature| check_from("0.6.0", fixture!("new.json"), signature);
    assert_eq!(signed(fixture!("new.a.sig")), Ok(Some(new_version())));
    assert_eq!(signed(fixture!("new.b.sig")), Ok(Some(new_version())));
    for (what, bad) in [
        ("another key", fixture!("new.other.sig")),
        ("the signature of another manifest", fixture!("http.a.sig")),
        ("another name of file", fixture!("new.renamed.sig")),
        ("not a signature", b"hello".as_slice()),
        ("empty", b"".as_slice()),
        ("not text", b"\xff\xfe".as_slice()),
    ] {
        assert_eq!(signed(bad), Err(CheckError::Signature), "{what}");
    }
}

#[test]
fn a_manifest_without_a_signature_is_not_trusted() {
    let answers = vec![("/latest.json", ok(fixture!("new.json")))];
    assert_eq!(check_with(answers), Err(CheckError::Signature));
}

#[test]
fn one_byte_changed_breaks_the_signature() {
    let mut manifest = fixture!("new.json").to_vec();
    let at = manifest.windows(5).position(|w| w == b"0.7.0").unwrap();
    manifest[at + 2] = b'8';
    let answer = check_from("0.6.0", &manifest, fixture!("new.a.sig"));
    assert_eq!(answer, Err(CheckError::Signature));
}

#[test]
fn a_signed_manifest_still_has_to_make_sense() {
    for (what, manifest, signature) in [
        ("broken", fixture!("broken.json"), fixture!("broken.a.sig")),
        (
            "fields missing",
            fixture!("incomplete.json"),
            fixture!("incomplete.a.sig"),
        ),
        (
            "not a version",
            fixture!("version.json"),
            fixture!("version.a.sig"),
        ),
        ("http://", fixture!("http.json"), fixture!("http.a.sig")),
    ] {
        let answer = check_from("0.6.0", manifest, signature);
        assert_eq!(answer, Err(CheckError::Manifest), "{what}");
    }
    // The signature goes first: unsigned, the same text is not even read.
    let unsigned = check_from("0.6.0", fixture!("broken.json"), fixture!("new.a.sig"));
    assert_eq!(unsigned, Err(CheckError::Signature));
}

#[test]
fn more_than_64_kib_is_not_a_manifest() {
    let large = vec![b' '; 64 * 1024 + 1];
    let answer = check_from("0.6.0", &large, fixture!("new.a.sig"));
    assert_eq!(answer, Err(CheckError::Manifest));
    // 64 KiB are read, and then its signature is not good.
    let answer = check_from("0.6.0", &large[1..], fixture!("new.a.sig"));
    assert_eq!(answer, Err(CheckError::Signature));
}

#[test]
fn the_status_of_the_server_is_told() {
    assert_eq!(check_with(vec![]), Err(CheckError::Http(404)));
    let broken = Answer::With("500 Internal Server Error", b"oops".to_vec());
    let answers = vec![("/latest.json", broken.clone())];
    assert_eq!(check_with(answers), Err(CheckError::Http(500)));
    let answers = vec![
        ("/latest.json", ok(fixture!("new.json"))),
        ("/latest.json.sig", broken),
    ];
    assert_eq!(check_with(answers), Err(CheckError::Http(500)));
}

#[test]
fn a_server_that_does_not_answer_times_out() {
    let (port, _) = serve(vec![("/latest.json", Answer::Silence)]);
    let endpoint = Endpoint::loopback(port, &KEYS, Duration::from_millis(300));
    let start = Instant::now();
    let answer = check(&endpoint, &version("0.6.0"));
    assert_eq!(answer, Err(CheckError::Timeout));
    assert!(start.elapsed() < PATIENCE);
}

#[test]
fn without_network_there_is_no_connection() {
    // A port that was free a moment ago: nobody listens.
    let closed = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = closed.local_addr().unwrap().port();
    drop(closed);
    let endpoint = Endpoint::loopback(port, &KEYS, PATIENCE);
    let answer = check(&endpoint, &version("0.6.0"));
    assert_eq!(answer, Err(CheckError::Connection));
}

/// GitHub sends the downloads to its CDN.
#[test]
fn a_redirect_is_followed() {
    let answers = vec![
        ("/latest.json", Answer::Redirect("/cdn/latest.json")),
        ("/cdn/latest.json", ok(fixture!("new.json"))),
        ("/latest.json.sig", Answer::Redirect("/cdn/latest.json.sig")),
        ("/cdn/latest.json.sig", ok(fixture!("new.a.sig"))),
    ];
    assert_eq!(check_with(answers), Ok(Some(new_version())));
}

/// PRIVACY.md: the version in the `User-Agent`, and nothing else.
#[test]
fn it_sends_its_version_and_nothing_else() {
    let (port, requests) = serve(vec![
        ("/latest.json", ok(fixture!("new.json"))),
        ("/latest.json.sig", ok(fixture!("new.a.sig"))),
    ]);
    let endpoint = Endpoint::loopback(port, &KEYS, PATIENCE);
    check(&endpoint, &version("0.6.0")).unwrap();
    for path in ["/latest.json", "/latest.json.sig"] {
        let mut request = requests.recv_timeout(PATIENCE).unwrap();
        assert_eq!(request.remove(0), format!("GET {path} HTTP/1.1"));
        request.iter_mut().for_each(|h| h.make_ascii_lowercase());
        request.sort();
        assert_eq!(
            request,
            [
                format!("host: 127.0.0.1:{port}"),
                format!("user-agent: ramal/{}", current_version()),
            ]
        );
    }
}

/// What the download of the installer checks (corte 4).
#[test]
fn an_installer_is_signed_under_the_name_of_its_version() {
    let installer = fixture!("installer.txt");
    let name = new_version().installer_name();
    assert_eq!(name, "ramal_0.7.0_x64-setup.exe");
    let signed = |content, signature| {
        let signature = str::from_utf8(signature).unwrap();
        verify(content, signature, &KEYS, &name)
    };
    assert_eq!(signed(installer, fixture!("installer.a.sig")), Ok(()));
    assert_eq!(signed(installer, fixture!("installer.b.sig")), Ok(()));
    let bad = Err(InvalidSignature);
    assert_eq!(signed(installer, fixture!("installer.other.sig")), bad);
    // An older installer, well signed, is not this version.
    assert_eq!(signed(installer, fixture!("installer.old.sig")), bad);
    assert_eq!(signed(b"something else", fixture!("installer.a.sig")), bad);
    // Nor is the signature of an installer the one of a manifest.
    let signature = str::from_utf8(fixture!("installer.a.sig")).unwrap();
    assert_eq!(verify(installer, signature, &KEYS, MANIFEST), bad);
}
