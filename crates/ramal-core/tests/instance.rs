//! Single instance (PRD story 4): the first Ramal listens on a local socket;
//! a second one sends it the paths to open and ends.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use ramal_core::channel::Channel;
use ramal_core::instance::{Instance, acquire, default_name};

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

/// PRD 05, story 17: the NSIS copy and that of the Store do not know of each
/// other.
#[test]
fn each_channel_has_an_instance_of_its_own() {
    let (nsis, store) = (default_name(Channel::Nsis), default_name(Channel::Packaged));
    // 0.5.0 listens on this one: both must find each other.
    let user = nsis.strip_prefix("ramal-").unwrap();
    assert_eq!(store, format!("ramal-store-{user}"));

    // With a suffix, not to talk to the Ramal of whoever runs the tests.
    let suffix = unique_name("channel");
    let (nsis, store) = (format!("{nsis}-{suffix}"), format!("{store}-{suffix}"));
    let (nsis_tx, nsis_rx) = mpsc::channel();
    let (store_tx, store_rx) = mpsc::channel();
    let Instance::Primary(primary) = acquire(&nsis, &[]).unwrap() else {
        panic!("the NSIS copy listens");
    };
    primary.serve(move |paths| nsis_tx.send(paths).unwrap());
    let Instance::Primary(primary) = acquire(&store, &[]).unwrap() else {
        panic!("the copy of the Store listens too");
    };
    primary.serve(move |paths| store_tx.send(paths).unwrap());

    let paths = vec![PathBuf::from("/repos/a")];
    assert!(matches!(
        acquire(&store, &paths).unwrap(),
        Instance::Secondary
    ));
    assert_eq!(
        store_rx.recv_timeout(Duration::from_secs(10)).unwrap(),
        paths
    );
    assert!(nsis_rx.try_recv().is_err());
}
