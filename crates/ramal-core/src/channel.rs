//! The channel this copy of Ramal comes from and so who updates it (PRD 05,
//! "Detección del canal"): the installer of GitHub or the Microsoft Store.
//! Known at run time, from the package identity of the process (ADR 0009).

use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Channel {
    /// The installer of GitHub; also every copy without a package, such as
    /// a build of one's own or Ramal outside Windows.
    #[default]
    Nsis,
    /// An MSIX: from the Microsoft Store, or installed by hand.
    Packaged,
}

impl Channel {
    /// The channel of this process, asked to Windows only once.
    pub fn current() -> Self {
        static CURRENT: OnceLock<Channel> = OnceLock::new();
        *CURRENT.get_or_init(detect)
    }
}

#[cfg(windows)]
fn detect() -> Channel {
    // An error (APPMODEL_ERROR_NO_PACKAGE) without package identity.
    match windows::ApplicationModel::Package::Current() {
        Ok(_) => Channel::Packaged,
        Err(_) => Channel::Nsis,
    }
}

#[cfg(not(windows))]
fn detect() -> Channel {
    Channel::Nsis
}
