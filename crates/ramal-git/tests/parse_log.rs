use ramal_git::{LogReader, ObjectId, parse_log_record};

const A: &str = "1111111111111111111111111111111111111111";
const B: &str = "2222222222222222222222222222222222222222";
const C: &str = "3333333333333333333333333333333333333333";

fn record(fields: &[&str]) -> Vec<u8> {
    fields.join("\x1f").into_bytes()
}

#[test]
fn parses_every_field_of_a_merge() {
    let raw = record(&[
        A,
        &format!("{B} {C}"),
        "José Ñandú",
        "jose@example.com",
        "1700000000",
        "1700000060",
        "Merge 'x' into main",
    ]);
    let r = parse_log_record(&raw).unwrap();
    assert_eq!(r.hash, ObjectId::from_hex(A.as_bytes()).unwrap());
    assert_eq!(
        r.parents().map(|p| p.to_string()).collect::<Vec<_>>(),
        [B, C]
    );
    assert_eq!(r.parent_count(), 2);
    assert_eq!(r.author_name, "José Ñandú".as_bytes());
    assert_eq!(r.author_email, b"jose@example.com");
    assert_eq!(
        (r.author_time, r.commit_time),
        (1_700_000_000, 1_700_000_060)
    );
    assert_eq!(r.subject, b"Merge 'x' into main");
}

#[test]
fn root_commit_and_empty_subject_are_valid() {
    let raw = record(&[A, "", "a", "", "0", "-5", ""]);
    let r = parse_log_record(&raw).unwrap();
    assert_eq!(r.parent_count(), 0);
    assert_eq!(r.subject, b"");
    assert_eq!(r.author_email, b"");
    assert_eq!(r.commit_time, -5);
}

#[test]
fn malformed_records_are_explicit_errors_carrying_the_record() {
    let too_few = record(&[A, "", "a", "e", "1", "1"]);
    let e = parse_log_record(&too_few).unwrap_err();
    assert!(e.record.starts_with(A), "{e}");

    let too_many = record(&[A, "", "a", "e", "1", "1", "s", "extra"]);
    assert!(parse_log_record(&too_many).is_err());

    let bad_hash = record(&["xyz", "", "a", "e", "1", "1", "s"]);
    assert!(parse_log_record(&bad_hash).is_err());

    let bad_parent = record(&[A, "12", "a", "e", "1", "1", "s"]);
    assert!(parse_log_record(&bad_parent).is_err());

    let bad_time = record(&[A, "", "a", "e", "soon", "1", "s"]);
    assert!(parse_log_record(&bad_time).is_err());
}

#[test]
fn reader_splits_a_stream_on_nul_and_tolerates_a_missing_final_terminator() {
    let mut stream = record(&[A, B, "a", "e", "2", "2", "second"]);
    stream.push(0);
    stream.extend(record(&[B, "", "a", "e", "1", "1", "first"]));
    let mut reader = LogReader::new(&stream[..]);
    let mut subjects = Vec::new();
    while let Some(r) = reader.next_record().unwrap() {
        subjects.push(String::from_utf8(r.subject.to_vec()).unwrap());
    }
    assert_eq!(subjects, ["second", "first"]);
}

#[test]
fn object_ids_round_trip_through_hex() {
    let id = ObjectId::from_hex(b"0123456789abcdefABCDEF0123456789abcdef01").unwrap();
    assert_eq!(id.to_string(), "0123456789abcdefabcdef0123456789abcdef01");
    assert!(ObjectId::from_hex(b"0123").is_none());
}
