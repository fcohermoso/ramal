//! An HTTP server on 127.0.0.1 with fixed answers, for the updater (PRD 05):
//! the tests never leave the machine.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

/// What the server answers to a path.
#[derive(Clone)]
pub enum Answer {
    /// The status line without its version, and the body.
    With(&'static str, Vec<u8>),
    Redirect(&'static str),
    /// Nothing: it reads the request and waits.
    Silence,
    /// The first half of the body, and the end of the connection.
    Cut(Vec<u8>),
    /// The first half of the body, and the rest once the flag is up.
    Half(Vec<u8>, Arc<AtomicBool>),
    /// This many bytes without saying how many.
    Endless(usize),
}

impl Answer {
    pub fn ok(body: &[u8]) -> Self {
        Self::With("200 OK", body.to_vec())
    }
}

/// Serves until the process ends; gives its port and the requests, as they
/// arrive. What is not in `answers` is a 404.
pub fn serve(answers: Vec<(&'static str, Answer)>) -> (u16, Receiver<Vec<String>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let (stream, tx, answers) = (stream.unwrap(), tx.clone(), answers.clone());
            // One request per connection: the answers close it.
            std::thread::spawn(move || answer(stream, &tx, &answers));
        }
    });
    (port, rx)
}

fn answer(mut stream: TcpStream, tx: &Sender<Vec<String>>, answers: &[(&'static str, Answer)]) {
    let request = read_request(&stream);
    let path = request[0].split(' ').nth(1).unwrap_or_default().to_string();
    let _ = tx.send(request);
    match answers.iter().find(|(p, _)| *p == path).map(|(_, a)| a) {
        Some(Answer::With(status, body)) => reply(&mut stream, status, "", body),
        Some(Answer::Redirect(to)) => {
            let location = format!("Location: {to}\r\n");
            reply(&mut stream, "302 Found", &location, b"");
        }
        Some(Answer::Silence) => loop {
            std::thread::park();
        },
        Some(Answer::Cut(body)) => {
            send(&mut stream, "200 OK", &length(body));
            let _ = stream.write_all(&body[..body.len() / 2]);
        }
        Some(Answer::Half(body, rest)) => {
            let (first, last) = body.split_at(body.len() / 2);
            send(&mut stream, "200 OK", &length(body));
            let _ = stream.write_all(first);
            while !rest.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
            let _ = stream.write_all(last);
        }
        Some(Answer::Endless(bytes)) => {
            send(&mut stream, "200 OK", "");
            let _ = stream.write_all(&vec![0; *bytes]);
        }
        None => reply(&mut stream, "404 Not Found", "", b"Not Found"),
    }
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

fn length(body: &[u8]) -> String {
    format!("Content-Length: {}\r\n", body.len())
}

fn reply(stream: &mut TcpStream, status: &str, headers: &str, body: &[u8]) {
    send(stream, status, &format!("{headers}{}", length(body)));
    // The client may leave before the end of a body that is too large.
    let _ = stream.write_all(body);
}

fn send(stream: &mut TcpStream, status: &str, headers: &str) {
    let head = format!("HTTP/1.1 {status}\r\n{headers}Connection: close\r\n\r\n");
    let _ = stream.write_all(head.as_bytes());
}
