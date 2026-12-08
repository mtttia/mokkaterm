//! Update checks.
//!
//! Every release publishes `latest.json` (the manifest) and `latest.json.minisig`
//! (its minisign signature). The app downloads both, verifies the signature
//! against the public key compiled into the binary and only then trusts the
//! manifest. Nothing but the two static files is requested: no identifier, no
//! telemetry. Failures are reported to the caller and never retried here.

pub mod install;

use std::{collections::BTreeMap, fmt, time::Duration};

use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;

/// Public key matching the secret key the release pipeline signs with.
pub const PUBLIC_KEY: &str = include_str!("../minisign.pub");
/// Latest stable release, resolved by GitHub (prereleases and drafts are skipped).
pub const MANIFEST_URL: &str =
    "https://github.com/mtttia/mokkaterm/releases/latest/download/latest.json";
pub const SIGNATURE_URL: &str =
    "https://github.com/mtttia/mokkaterm/releases/latest/download/latest.json.minisig";
/// Links taken from a manifest must point into the project's repository.
const TRUSTED_URL_PREFIX: &str = "https://github.com/mtttia/mokkaterm/";
const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
const MAX_SIGNATURE_BYTES: u64 = 4 * 1024;
const TIMEOUT: Duration = Duration::from_secs(15);

/// The running version: injected by the release pipeline, else the crate version.
pub fn current_version() -> &'static str {
    match option_env!("MOKKATERM_VERSION") {
        Some(version) if !version.is_empty() => version,
        _ => env!("CARGO_PKG_VERSION"),
    }
}

/// `MAJOR.MINOR.PATCH`, compared numerically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}
impl Version {
    /// Accepts `1.2.3` and `v1.2.3`; anything else (pre-release suffixes
    /// included) is rejected so an odd tag can never look newer than it is.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
        let mut number = || {
            let part = parts.next()?;
            (!part.is_empty() && part.len() <= 9 && part.bytes().all(|b| b.is_ascii_digit()))
                .then(|| part.parse().ok())
                .flatten()
        };
        let version = Self {
            major: number()?,
            minor: number()?,
            patch: number()?,
        };
        parts.next().is_none().then_some(version)
    }
}
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// A downloadable file listed in the manifest (used to install updates).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Asset {
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

/// Contents of `latest.json`. Unknown fields are ignored so that newer
/// manifests keep working with older apps.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Manifest {
    pub version: String,
    /// Human-readable release page.
    pub notes_url: String,
    #[serde(default)]
    pub assets: BTreeMap<String, Asset>,
}

/// A newer release than the running one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub version: Version,
    pub notes_url: String,
    pub assets: BTreeMap<String, Asset>,
}

/// Where the manifest and its signature live.
#[derive(Debug, Clone, Copy)]
pub struct Endpoints<'a> {
    pub manifest: &'a str,
    pub signature: &'a str,
}
impl Endpoints<'static> {
    pub const GITHUB: Self = Self {
        manifest: MANIFEST_URL,
        signature: SIGNATURE_URL,
    };
}

/// Check the signature of `manifest` and parse it. Nothing is returned for
/// unsigned, wrongly signed or malformed data.
pub fn verify_manifest(manifest: &[u8], signature: &str, public_key: &str) -> Result<Manifest> {
    let key = minisign_verify::PublicKey::decode(public_key).context("invalid public key")?;
    let signature = minisign_verify::Signature::decode(signature).context("malformed signature")?;
    key.verify(manifest, &signature, false)
        .context("the manifest signature does not match")?;
    let manifest: Manifest = serde_json::from_slice(manifest).context("malformed manifest")?;
    ensure!(
        manifest.notes_url.starts_with(TRUSTED_URL_PREFIX),
        "the manifest links outside the project"
    );
    for asset in manifest.assets.values() {
        ensure!(
            asset.url.starts_with(TRUSTED_URL_PREFIX),
            "the manifest links outside the project"
        );
    }
    Ok(manifest)
}

/// The update described by a verified manifest, if it is newer than `current`.
pub fn newer_than(current: Version, manifest: Manifest) -> Result<Option<Update>> {
    let Some(version) = Version::parse(&manifest.version) else {
        bail!("invalid version {:?} in the manifest", manifest.version);
    };
    Ok((version > current).then_some(Update {
        version,
        notes_url: manifest.notes_url,
        assets: manifest.assets,
    }))
}

fn fetch(agent: &ureq::Agent, url: &str, limit: u64) -> Result<Vec<u8>> {
    let mut response = agent
        .get(url)
        .call()
        .with_context(|| format!("requesting {url}"))?;
    response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .with_context(|| format!("reading {url}"))
}

/// Download, verify and compare the manifest. Blocking: run it on a background thread.
pub fn check(current: &str, endpoints: Endpoints<'_>, public_key: &str) -> Result<Option<Update>> {
    let current =
        Version::parse(current).context("the running version is not MAJOR.MINOR.PATCH")?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .user_agent(format!("MokkaTerm/{current}"))
        .build()
        .into();
    let manifest = fetch(&agent, endpoints.manifest, MAX_MANIFEST_BYTES)?;
    let signature = fetch(&agent, endpoints.signature, MAX_SIGNATURE_BYTES)?;
    let signature = String::from_utf8(signature).context("malformed signature")?;
    newer_than(current, verify_manifest(&manifest, &signature, public_key)?)
}
