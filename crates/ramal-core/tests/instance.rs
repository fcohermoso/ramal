//! Single instance (PRD story 4): the first Ramal listens on a local socket;
//! a second one sends it the paths to open and ends.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use ramal_core::instance::{Instance, acquire};

/// A socket name no other test or Ramal uses.
fn unique_name(test: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .subsec_nanos();
    format!("ramal-test-{test}-{}-{nanos}", std::process::id())
}

#[test]
fn a_second_instance_hands_its_paths_to_the_first() {
    let name = unique_name("hand");
    let Instance::Primary(primary) = acquire(&name, &[]).unwrap() else {
        panic!("the first one listens");
    };
    let (tx, rx) = mpsc::channel();
    primary.serve(move |paths| tx.send(paths).unwrap());

    let paths = vec![PathBuf::from("/repos/ñ a"), PathBuf::from("/repos/b")];
    assert!(matches!(
        acquire(&name, &paths).unwrap(),
        Instance::Secondary
    ));
    assert_eq!(rx.recv_timeout(Duration::from_secs(10)).unwrap(), paths);

    // Without paths it only asks the first one to come to the front.
    assert!(matches!(acquire(&name, &[]).unwrap(), Instance::Secondary));
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(10)).unwrap(),
        Vec::<PathBuf>::new()
    );
}

#[test]
fn once_the_first_one_is_gone_the_next_one_listens() {
    let name = unique_name("gone");
    let first = acquire(&name, &[]).unwrap();
    assert!(matches!(first, Instance::Primary(_)));
    drop(first);
    assert!(matches!(acquire(&name, &[]).unwrap(), Instance::Primary(_)));
}
