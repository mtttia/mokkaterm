//! Installing a release in place (macOS).
//!
//! The archive named by a verified manifest is downloaded, checked against the
//! manifest's size and SHA-256, unpacked with `ditto` and its bundle checked
//! (identifier and version). Installing swaps the running bundle for the new
//! one with two renames in the bundle's own folder, so the old bundle comes
//! back if the second rename fails. A running process keeps its open files, so
//! the swap is safe while the app runs; the new version starts on next launch.
use std::{
    io::Read,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};

use crate::{Asset, Update};

/// The manifest entry of the build this binary belongs to.
pub const ASSET_KEY: &str = "macos-arm64";
pub const BUNDLE_ID: &str = "io.github.mtttia.mokkaterm";
const BUNDLE_NAME: &str = "MokkaTerm.app";
/// Refuse archives the manifest claims are larger than this.
const MAX_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;
const DOWNLOAD_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// A verified, unpacked release waiting to be installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staged {
    pub version: String,
    /// The unpacked `MokkaTerm.app`.
    pub app: PathBuf,
}

/// Why the running copy cannot replace itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotInstallable {
    /// Not running from an app bundle (a development build, for instance).
    NoBundle,
    /// macOS runs the app from a randomised read-only copy, which happens to
    /// quarantined apps and to apps opened from the disk image.
    Translocated,
    /// The folder holding the bundle cannot be written by this user.
    ReadOnly,
}

/// The bundle the running binary belongs to, when it can be replaced.
pub fn installed_bundle() -> Result<PathBuf, NotInstallable> {
    let exe = std::env::current_exe().map_err(|_| NotInstallable::NoBundle)?;
    let exe = exe.canonicalize().unwrap_or(exe);
    let bundle = bundle_of(&exe).ok_or(NotInstallable::NoBundle)?;
    let text = bundle.to_string_lossy();
    if text.contains("/AppTranslocation/") || text.starts_with("/Volumes/") {
        return Err(NotInstallable::Translocated);
    }
    let parent = bundle.parent().ok_or(NotInstallable::NoBundle)?;
    if !writable(parent) || !writable(&bundle) {
        return Err(NotInstallable::ReadOnly);
    }
    Ok(bundle)
}

/// `…/X.app` for an executable at `…/X.app/Contents/MacOS/<name>`.
pub fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    (macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && bundle.extension()? == "app")
        .then(|| bundle.to_path_buf())
}

fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".mokkaterm-write-test-{}", std::process::id()));
    let ok = std::fs::File::create(&probe).is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// Where downloads are kept: `~/Library/Caches/mokkaterm/updates`.
pub fn cache_dir() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").context("HOME is not set")?;
    Ok(PathBuf::from(home).join("Library/Caches/mokkaterm/updates"))
}

/// Download, verify and unpack `update` under `cache`. Blocking: run it on a
/// background thread. A release already staged by an earlier run is reused.
pub fn stage(update: &Update, cache: &Path) -> Result<Staged> {
    let asset = update
        .assets
        .get(ASSET_KEY)
        .with_context(|| format!("the release has no {ASSET_KEY} build"))?;
    let version = update.version.to_string();
    let dir = cache.join(&version);
    let app = dir.join(BUNDLE_NAME);
    if dir.join(".verified").is_file() && check_bundle(&app, &version).is_ok() {
        return Ok(Staged { version, app });
    }
    // Older or half-finished downloads go away before a new one starts.
    let _ = std::fs::remove_dir_all(cache);
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    let archive = dir.join("update.zip");
    download(asset, &archive)?;
    unpack(&archive, &dir)?;
    std::fs::remove_file(&archive).ok();
    check_bundle(&app, &version)?;
    std::fs::write(dir.join(".verified"), &version)?;
    Ok(Staged { version, app })
}

/// Fetch `asset` to `to`, checking its size and SHA-256 while it streams.
pub fn download(asset: &Asset, to: &Path) -> Result<()> {
    ensure!(
        asset.size > 0 && asset.size <= MAX_ARCHIVE_BYTES,
        "the archive size in the manifest is not plausible"
    );
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(DOWNLOAD_TIMEOUT))
        .user_agent(format!("MokkaTerm/{}", crate::current_version()))
        .build()
        .into();
    let mut response = agent
        .get(&asset.url)
        .call()
        .with_context(|| format!("requesting {}", asset.url))?;
    let mut reader = response
        .body_mut()
        .with_config()
        .limit(asset.size + 1)
        .reader();
    let mut file =
        std::fs::File::create(to).with_context(|| format!("creating {}", to.display()))?;
    let mut hasher = Sha256::new();
    let mut total = 0u64;
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let read = reader.read(&mut buffer).context("downloading the update")?;
        if read == 0 {
            break;
        }
        total += read as u64;
        ensure!(total <= asset.size, "the archive is larger than announced");
        hasher.update(&buffer[..read]);
        std::io::Write::write_all(&mut file, &buffer[..read])?;
    }
    verify_digest(total, &hasher.finalize(), asset)
}

/// Compare a downloaded archive with its manifest entry.
pub fn verify_digest(size: u64, digest: &[u8], asset: &Asset) -> Result<()> {
    ensure!(
        size == asset.size,
        "the archive is {size} bytes, the manifest says {}",
        asset.size
    );
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    ensure!(
        hex.eq_ignore_ascii_case(&asset.sha256),
        "the archive does not match the checksum in the signed manifest"
    );
    Ok(())
}

fn run(command: &mut Command) -> Result<String> {
    let output = command
        .output()
        .with_context(|| format!("running {command:?}"))?;
    if !output.status.success() {
        bail!(
            "{command:?} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn unpack(archive: &Path, into: &Path) -> Result<()> {
    run(Command::new("/usr/bin/ditto")
        .arg("-x")
        .arg("-k")
        .arg(archive)
        .arg(into))?;
    // Nothing downloaded here is quarantined, but an archive could carry the
    // attribute; it would make Gatekeeper block the new version.
    let _ = run(Command::new("/usr/bin/xattr")
        .args(["-dr", "com.apple.quarantine"])
        .arg(into.join(BUNDLE_NAME)));
    Ok(())
}

fn plist_value(app: &Path, key: &str) -> Result<String> {
    run(Command::new("/usr/bin/plutil")
        .args(["-extract", key, "raw", "-o", "-"])
        .arg(app.join("Contents/Info.plist")))
}

/// The unpacked bundle must be MokkaTerm at the announced version.
pub fn check_bundle(app: &Path, version: &str) -> Result<()> {
    ensure!(
        app.join("Contents/MacOS/mokkaterm").is_file(),
        "the archive does not contain {BUNDLE_NAME}"
    );
    let id = plist_value(app, "CFBundleIdentifier")?;
    ensure!(id == BUNDLE_ID, "the archive holds another app ({id})");
    let found = plist_value(app, "CFBundleShortVersionString")?;
    ensure!(
        found == version,
        "the archive holds version {found}, not {version}"
    );
    Ok(())
}

/// Replace the bundle at `target` with `staged`. The old bundle is restored if
/// the new one cannot be moved in.
pub fn install(staged: &Staged, target: &Path) -> Result<()> {
    let parent = target.parent().context("the app has no parent folder")?;
    let name = target
        .file_name()
        .context("the app has no name")?
        .to_string_lossy();
    let old = parent.join(format!(".{name}.old"));
    let incoming = parent.join(format!(".{name}.new"));
    let _ = std::fs::remove_dir_all(&old);
    let _ = std::fs::remove_dir_all(&incoming);
    // Move the new bundle next to the target first: a rename only works on
    // one volume, and the cache may live on another one.
    if std::fs::rename(&staged.app, &incoming).is_err() {
        run(Command::new("/usr/bin/ditto")
            .arg(&staged.app)
            .arg(&incoming))
        .context("copying the new version next to the app")?;
    }
    if let Err(error) = std::fs::rename(target, &old) {
        let _ = std::fs::remove_dir_all(&incoming);
        return Err(error).with_context(|| format!("moving {} aside", target.display()));
    }
    if let Err(error) = std::fs::rename(&incoming, target) {
        let _ = std::fs::rename(&old, target);
        let _ = std::fs::remove_dir_all(&incoming);
        return Err(error).context("moving the new version in place");
    }
    // The running process keeps its mapped binary; the files can go.
    let _ = std::fs::remove_dir_all(&old);
    if let Some(cache) = staged.app.parent() {
        let _ = std::fs::remove_dir_all(cache);
    }
    Ok(())
}

/// Open `app` once the process `pid` has exited. The helper outlives us.
pub fn relaunch_after_exit(pid: u32, app: &Path) -> Result<()> {
    Command::new("/bin/sh")
        .args([
            "-c",
            "while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; exec /usr/bin/open \"$2\"",
            "mokkaterm-relaunch",
        ])
        .arg(pid.to_string())
        .arg(app)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .context("starting the relaunch helper")?;
    Ok(())
}
