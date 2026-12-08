use std::path::{Path, PathBuf};

use mokkaterm_update::{
    Asset,
    install::{BUNDLE_ID, Staged, bundle_of, check_bundle, install, verify_digest},
};
use sha2::{Digest, Sha256};

fn asset(data: &[u8]) -> Asset {
    Asset {
        url: "https://github.com/mtttia/mokkaterm/releases/download/v1.0.0/x.zip".into(),
        sha256: Sha256::digest(data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
        size: data.len() as u64,
    }
}

#[test]
fn digest_must_match_size_and_checksum() {
    let data = b"release archive";
    let expected = asset(data);
    let digest = Sha256::digest(data);
    assert!(verify_digest(data.len() as u64, &digest, &expected).is_ok());
    assert!(verify_digest(data.len() as u64 - 1, &digest, &expected).is_err());
    let other = Sha256::digest(b"tampered archive");
    assert!(verify_digest(data.len() as u64, &other, &expected).is_err());
}

#[test]
fn bundle_is_found_only_for_a_binary_inside_an_app() {
    assert_eq!(
        bundle_of(Path::new(
            "/Applications/MokkaTerm.app/Contents/MacOS/mokkaterm"
        )),
        Some(PathBuf::from("/Applications/MokkaTerm.app"))
    );
    assert_eq!(bundle_of(Path::new("/repo/target/release/mokkaterm")), None);
    assert_eq!(
        bundle_of(Path::new("/x/Foo/Contents/MacOS/mokkaterm")),
        None
    );
}

fn fake_bundle(at: &Path, id: &str, version: &str, marker: &str) {
    std::fs::create_dir_all(at.join("Contents/MacOS")).unwrap();
    std::fs::write(at.join("Contents/MacOS/mokkaterm"), marker).unwrap();
    std::fs::write(
        at.join("Contents/Info.plist"),
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{id}</string>
<key>CFBundleShortVersionString</key><string>{version}</string>
</dict></plist>"#
        ),
    )
    .unwrap();
}

#[cfg(target_os = "macos")]
#[test]
fn unpacked_bundle_must_be_mokkaterm_at_the_announced_version() {
    let dir = tempfile::tempdir().unwrap();
    let app = dir.path().join("MokkaTerm.app");
    fake_bundle(&app, BUNDLE_ID, "1.2.3", "new");
    assert!(check_bundle(&app, "1.2.3").is_ok());
    assert!(check_bundle(&app, "1.2.4").is_err());
    let other = dir.path().join("Other.app");
    fake_bundle(&other, "com.example.other", "1.2.3", "x");
    assert!(check_bundle(&other, "1.2.3").is_err());
}

#[test]
fn install_swaps_the_bundle_and_cleans_up() {
    let dir = tempfile::tempdir().unwrap();
    let apps = dir.path().join("Applications");
    let target = apps.join("MokkaTerm.app");
    fake_bundle(&target, BUNDLE_ID, "1.0.0", "old");
    let cache = dir.path().join("cache/1.1.0");
    let staged = Staged {
        version: "1.1.0".into(),
        app: cache.join("MokkaTerm.app"),
    };
    fake_bundle(&staged.app, BUNDLE_ID, "1.1.0", "new");
    install(&staged, &target).unwrap();
    assert_eq!(
        std::fs::read_to_string(target.join("Contents/MacOS/mokkaterm")).unwrap(),
        "new"
    );
    let leftovers: Vec<_> = std::fs::read_dir(&apps)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(leftovers, ["MokkaTerm.app"], "no .old or .new bundle stays");
    assert!(!cache.exists(), "the staged copy is removed");
}

#[test]
fn install_without_a_target_keeps_nothing_half_done() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("Applications/MokkaTerm.app");
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    let staged = Staged {
        version: "1.1.0".into(),
        app: dir.path().join("cache/1.1.0/MokkaTerm.app"),
    };
    fake_bundle(&staged.app, BUNDLE_ID, "1.1.0", "new");
    assert!(install(&staged, &target).is_err());
    assert!(!target.exists());
    let leftovers = std::fs::read_dir(target.parent().unwrap()).unwrap().count();
    assert_eq!(leftovers, 0, "the incoming copy is removed");
}

/// Serve `body` once over HTTP on localhost and return its URL.
fn serve_once(body: Vec<u8>) -> String {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/update.zip", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut request = [0; 4096];
            let _ = stream.read(&mut request);
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(header.as_bytes());
            let _ = stream.write_all(&body);
        }
    });
    url
}

#[cfg(target_os = "macos")]
#[test]
fn stage_downloads_verifies_and_unpacks_a_release() {
    use mokkaterm_update::{Update, Version, install::stage};
    let dir = tempfile::tempdir().unwrap();
    let app = dir.path().join("build/MokkaTerm.app");
    fake_bundle(&app, BUNDLE_ID, "9.9.9", "new");
    let zip = dir.path().join("release.zip");
    let status = std::process::Command::new("/usr/bin/ditto")
        .args(["-c", "-k", "--keepParent"])
        .arg(&app)
        .arg(&zip)
        .status()
        .unwrap();
    assert!(status.success());
    let data = std::fs::read(&zip).unwrap();
    let update = |data: &[u8], url: String| Update {
        version: Version::parse("9.9.9").unwrap(),
        notes_url: String::new(),
        assets: [("macos-arm64".to_owned(), Asset { url, ..asset(data) })].into(),
    };
    let cache = dir.path().join("cache");
    let good = update(&data, serve_once(data.clone()));
    let staged = stage(&good, &cache).unwrap();
    assert_eq!(staged.version, "9.9.9");
    assert_eq!(
        std::fs::read_to_string(staged.app.join("Contents/MacOS/mokkaterm")).unwrap(),
        "new"
    );
    // A second call reuses the verified copy without downloading again.
    assert_eq!(stage(&good, &cache).unwrap(), staged);

    // Bytes that differ from the signed checksum are rejected.
    let mut tampered = data.clone();
    let last = tampered.len() - 1;
    tampered[last] ^= 1;
    let mut bad = update(&data, serve_once(tampered));
    bad.version = Version::parse("9.9.10").unwrap();
    assert!(stage(&bad, &cache).is_err());
}
