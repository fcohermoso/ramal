//! Whether there is a newer Ramal than this one (PRD 05, "Manifiesto de
//! actualización y firma" and "Red"): reads the update manifest of the
//! latest release, `latest.json`, checks its minisign signature before
//! parsing it, and compares versions. Then downloads its installer and runs
//! it ([`install`]). Only for the copy of the NSIS installer; the one of the
//! Store is updated by the Store (ADR 0009).
//!
//! It blocks: the UI calls it from a background thread.

pub mod install;

use std::io;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde::Deserialize;
use ureq::Agent;
use ureq::config::{AutoHeaderValue, ConfigBuilder};
use ureq::tls::{RootCerts, TlsConfig};
use ureq::typestate::AgentScope;

/// The public keys of Ramal's releases: a signature of either is good.
/// The first is the one of the CI; the second never leaves the maintainer,
/// and signs the release that replaces the first (PRD 05, "Rotar la clave
/// del CI").
pub const PUBLIC_KEYS: [&str; 2] = [
    "RWT1P7IyQqDbTo7OLaORtcK2dVpSlf/Nrh//jnHGV/oxtDQ6QK2BDRp7",
    "RWSyeADocT1ApARS7y/w8eHI2CJ5zINr+OBCmK5wMAvDVF4sciqEFcHR",
];

/// Where the latest stable release is: GitHub leaves out the drafts and
/// the pre-releases (story 6).
const RELEASES: &str = "https://github.com/fcohermoso/ramal/releases/latest/download";

/// The name of the manifest, also in its signature.
pub const MANIFEST: &str = "latest.json";

/// Of the manifest and of its signature, each with its redirects.
const TIMEOUT: Duration = Duration::from_secs(10);

/// How long the download of the installer goes on without receiving anything.
const STALLED: Duration = Duration::from_secs(30);

/// A larger manifest or signature is not one of Ramal's.
const MAX_MANIFEST: u64 = 64 * 1024;

/// Nor is a larger installer.
const MAX_INSTALLER: u64 = 200 * 1024 * 1024;

/// The version of this copy.
pub fn current_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo versions are semver")
}

/// Where the manifest is read from and the keys it is checked against.
#[derive(Clone, Debug)]
pub struct Endpoint {
    base: String,
    keys: Vec<String>,
    timeout: Duration,
    stalled: Duration,
    max_installer: u64,
    /// A server of the tests, the only one without TLS.
    loopback: bool,
}

impl Endpoint {
    /// The releases of Ramal on GitHub.
    pub fn github() -> Self {
        Self {
            base: RELEASES.to_string(),
            keys: PUBLIC_KEYS.map(str::to_string).to_vec(),
            timeout: TIMEOUT,
            stalled: STALLED,
            max_installer: MAX_INSTALLER,
            loopback: false,
        }
    }

    /// A server on `127.0.0.1` with keys of its own. For tests: without
    /// TLS and without the proxy. `timeout` is also how long a download may
    /// go without data.
    #[doc(hidden)]
    pub fn loopback(port: u16, keys: &[&str], timeout: Duration) -> Self {
        Self {
            base: format!("http://127.0.0.1:{port}"),
            keys: keys.iter().map(|k| k.to_string()).collect(),
            timeout,
            stalled: timeout,
            max_installer: MAX_INSTALLER,
            loopback: true,
        }
    }

    /// Installers of up to `bytes`. For tests.
    #[doc(hidden)]
    pub fn with_max_installer(self, bytes: u64) -> Self {
        Self {
            max_installer: bytes,
            ..self
        }
    }

    /// For the manifest and its signature.
    fn agent(&self) -> Agent {
        self.agent_with(|config| config.timeout_global(Some(self.timeout)))
    }

    /// For the installer: as long as it takes, while something arrives.
    fn download_agent(&self) -> Agent {
        let stalled = Some(self.stalled);
        self.agent_with(|config| {
            config
                .timeout_resolve(stalled)
                .timeout_connect(stalled)
                .timeout_per_read(stalled)
                .timeout_per_write(stalled)
        })
    }

    /// Asks as `Ramal/<version>` and says nothing else (PRD 05,
    /// "Privacidad"): no other header, and always the same URL.
    fn agent_with(
        &self,
        timeouts: impl FnOnce(ConfigBuilder<AgentScope>) -> ConfigBuilder<AgentScope>,
    ) -> Agent {
        // Deprecated for its lack of post-quantum algorithms: they protect what
        // must stay secret for years, and here everything is public and signed.
        // aws-lc-rs would add a large C library to build and to ship.
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = Agent::config_builder()
            // Of every request, those of a redirect too.
            .https_only(!self.loopback)
            .user_agent(format!("Ramal/{}", env!("CARGO_PKG_VERSION")))
            .accept(AutoHeaderValue::None)
            .accept_encoding(AutoHeaderValue::None)
            .tls_config(
                TlsConfig::builder()
                    .root_certs(RootCerts::PlatformVerifier)
                    .unversioned_rustls_crypto_provider(provider)
                    .build(),
            );
        // Otherwise the one of the environment or of the system.
        let config = if self.loopback {
            config.proxy(None)
        } else {
            config
        };
        timeouts(config).build().into()
    }

    fn get(&self, agent: &Agent, file: &str) -> Result<Vec<u8>, CheckError> {
        let mut response = agent.get(format!("{}/{file}", self.base)).call()?;
        let body = response.body_mut().with_config().limit(MAX_MANIFEST);
        Ok(body.read_to_vec()?)
    }
}

/// A version newer than this one, as its signed manifest announces it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Update {
    pub version: Version,
    /// Its installer; always `https://`.
    pub url: String,
    /// The signature of the installer, for [`verify`].
    pub signature: String,
    /// The page of the release; always `https://`.
    pub notes: String,
}

impl Update {
    /// The name the installer has to be signed with, so that an old one,
    /// well signed, does not pass for this version.
    pub fn installer_name(&self) -> String {
        format!("ramal_{}_x64-setup.exe", self.version)
    }
}

/// Why there is no answer. The UI says it in its language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckError {
    /// No network, no such host, a proxy that refuses or no secure
    /// connection.
    Connection,
    Timeout,
    /// The status the server answered with.
    Http(u16),
    /// Signed, but not a manifest of Ramal; or too large to be one.
    Manifest,
    /// Not signed with a key of the [`Endpoint`].
    Signature,
}

impl From<ureq::Error> for CheckError {
    fn from(e: ureq::Error) -> Self {
        match e {
            ureq::Error::StatusCode(code) => Self::Http(code),
            ureq::Error::Timeout(_) => Self::Timeout,
            ureq::Error::Io(e) if e.kind() == io::ErrorKind::TimedOut => Self::Timeout,
            ureq::Error::BodyExceedsLimit(_) => Self::Manifest,
            _ => Self::Connection,
        }
    }
}

/// The version of the latest release, if it is newer than `current`.
pub fn check(endpoint: &Endpoint, current: &Version) -> Result<Option<Update>, CheckError> {
    let agent = endpoint.agent();
    let manifest = endpoint.get(&agent, MANIFEST)?;
    let signature = match endpoint.get(&agent, &format!("{MANIFEST}.sig")) {
        // There is a manifest, but nobody signed it.
        Err(CheckError::Http(404)) => return Err(CheckError::Signature),
        other => other?,
    };
    let signature = str::from_utf8(&signature).map_err(|_| CheckError::Signature)?;
    // Before parsing it: nothing in it is trusted until then.
    verify(&manifest, signature, &endpoint.keys, MANIFEST).map_err(|_| CheckError::Signature)?;
    let update = parse(&manifest).ok_or(CheckError::Manifest)?;
    // A pre-release is never announced (story 6). By precedence: the build
    // metadata does not make a version newer.
    let newer = update.version.pre.is_empty() && update.version.cmp_precedence(current).is_gt();
    Ok(newer.then_some(update))
}

/// `latest.json`, in the format of cargo-packager and Tauri for one
/// platform. `pub_date` is not used.
#[derive(Deserialize)]
struct Manifest {
    version: Version,
    url: String,
    signature: String,
    format: String,
    notes: String,
}

fn parse(manifest: &[u8]) -> Option<Update> {
    let m: Manifest = serde_json::from_slice(manifest).ok()?;
    let https = |url: &str| url.starts_with("https://");
    (m.format == "nsis" && https(&m.url) && https(&m.notes)).then_some(Update {
        version: m.version,
        url: m.url,
        signature: m.signature,
        notes: m.notes,
    })
}

/// A signature that is not good for a file, whatever the reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidSignature;

/// Whether one of `keys` signed `content` under the name `file`.
///
/// `signature` is what `cargo packager signer sign` writes in a `.sig`: the
/// whole minisign file in base64. Its trusted comment, which the signature
/// covers, is `timestamp:<n>\tfile:<name>`.
pub fn verify(
    content: &[u8],
    signature: &str,
    keys: &[impl AsRef<str>],
    file: &str,
) -> Result<(), InvalidSignature> {
    let text = BASE64
        .decode(signature.trim())
        .map_err(|_| InvalidSignature)?;
    let text = String::from_utf8(text).map_err(|_| InvalidSignature)?;
    let signature = Signature::decode(&text).map_err(|_| InvalidSignature)?;
    let signed = keys
        .iter()
        .filter_map(|k| PublicKey::from_base64(k.as_ref()).ok())
        .any(|k| k.verify(content, &signature, false).is_ok());
    let mut names = signature
        .trusted_comment()
        .split('\t')
        .filter_map(|field| field.strip_prefix("file:"));
    let named = names.next() == Some(file) && names.next().is_none();
    (signed && named).then_some(()).ok_or(InvalidSignature)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_of_the_releases_are_two_and_valid() {
        let [ci, reserve] = PUBLIC_KEYS.map(|k| PublicKey::from_base64(k).unwrap());
        assert_ne!(ci, reserve);
    }

    /// ureq checks it for each request, so for each redirect too.
    #[test]
    fn github_is_only_asked_over_https() {
        let endpoint = Endpoint::github();
        assert!(endpoint.base.starts_with("https://github.com/"));
        let agent = endpoint.agent();
        assert!(agent.config().https_only());
        assert_eq!(agent.config().timeouts().global, Some(TIMEOUT));
        // Refused before connecting.
        let refused = agent.get("http://127.0.0.1:9/latest.json").call();
        assert!(matches!(refused, Err(ureq::Error::RequireHttpsOnly(_))));
    }

    #[test]
    fn the_installer_is_asked_over_https_without_a_total_time() {
        let endpoint = Endpoint::github();
        assert_eq!(endpoint.max_installer, 200 * 1024 * 1024);
        let agent = endpoint.download_agent();
        assert!(agent.config().https_only());
        assert_eq!(agent.config().timeouts().global, None);
        assert_eq!(agent.config().timeouts().connect, Some(STALLED));
        assert_eq!(agent.config().timeout_per_read(), Some(STALLED));
        let refused = agent.get("http://127.0.0.1:9/setup.exe").call();
        assert!(matches!(refused, Err(ureq::Error::RequireHttpsOnly(_))));
    }
}
