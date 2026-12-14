use ramal_git::{GitVersion, MIN_GIT_VERSION};

#[test]
fn parses_plain_windows_and_apple_version_strings() {
    assert_eq!(
        GitVersion::parse(b"git version 2.31.0\n"),
        Some(GitVersion::new(2, 31, 0))
    );
    assert_eq!(
        GitVersion::parse(b"git version 2.39.1.windows.1\n"),
        Some(GitVersion::new(2, 39, 1))
    );
    assert_eq!(
        GitVersion::parse(b"git version 2.39.5 (Apple Git-154)\n"),
        Some(GitVersion::new(2, 39, 5))
    );
    assert_eq!(
        GitVersion::parse(b"git version 3.0\n"),
        Some(GitVersion::new(3, 0, 0))
    );
}

#[test]
fn rejects_output_that_is_not_a_git_version() {
    assert_eq!(GitVersion::parse(b""), None);
    assert_eq!(GitVersion::parse(b"hg version 2.31.0"), None);
    assert_eq!(GitVersion::parse(b"git version banana"), None);
}

#[test]
fn minimum_supported_version_is_2_31() {
    assert_eq!(MIN_GIT_VERSION, GitVersion::new(2, 31, 0));
    assert!(GitVersion::new(2, 30, 9) < MIN_GIT_VERSION);
    assert!(GitVersion::new(2, 31, 0) >= MIN_GIT_VERSION);
    assert!(GitVersion::new(3, 0, 0) > MIN_GIT_VERSION);
    assert_eq!(GitVersion::new(2, 39, 1).to_string(), "2.39.1");
}
