use std::{
    io::{Cursor, Read, Write},
    net::TcpListener,
    thread,
};

use mokkaterm_update::{Endpoints, Version, check, newer_than, verify_manifest};

const FIXTURE_KEY: &str = include_str!("fixtures/test.pub");
const FIXTURE_MANIFEST: &[u8] = include_bytes!("fixtures/manifest.json");
const FIXTURE_SIGNATURE: &str = include_str!("fixtures/manifest.json.minisig");

fn manifest(version: &str) -> String {
    format!(
        r#"{{"version":"{version}","notes_url":"https://github.com/mtttia/mokkaterm/releases/tag/v{version}"}}"#
    )
}

struct Keys {
    public: String,
    secret: minisign::SecretKey,
}
fn keys() -> Keys {
    let pair = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
    Keys {
        public: pair.pk.to_box().unwrap().to_string(),
        secret: pair.sk,
    }
}
fn sign(keys: &Keys, data: &[u8]) -> String {
    minisign::sign(None, &keys.secret, Cursor::new(data), None, None)
        .unwrap()
        .to_string()
}

/// Serves `(path, status, body)` entries on a local port until dropped.
fn serve(routes: Vec<(&'static str, u16, Vec<u8>)>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut request = [0u8; 2048];
            let read = stream.read(&mut request).unwrap_or(0);
            let head = String::from_utf8_lossy(&request[..read]);
            let path = head.split_whitespace().nth(1).unwrap_or("/");
            let (status, body) = routes
                .iter()
                .find(|(route, ..)| *route == path)
                .map(|(_, status, body)| (*status, body.clone()))
                .unwrap_or((404, Vec::new()));
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(&body);
        }
    });
    base
}

#[test]
fn versions_parse_strictly_and_compare_numerically() {
    assert_eq!(
        Version::parse("v0.10.2"),
        Some(Version {
            major: 0,
            minor: 10,
            patch: 2
        })
    );
    assert!(Version::parse("0.10.0") > Version::parse("0.9.9"));
    assert!(Version::parse("1.0.0") > Version::parse("0.99.99"));
    assert_eq!(Version::parse("0.2.1").unwrap().to_string(), "0.2.1");
    for bad in [
        "",
        "1",
        "1.2",
        "1.2.3.4",
        "1.2.x",
        "1.2.3-beta",
        "-1.0.0",
        "1..3",
        "9999999999.0.0",
    ] {
        assert_eq!(Version::parse(bad), None, "{bad:?}");
    }
}

#[test]
fn a_manifest_signed_with_the_release_tool_verifies() {
    let parsed = verify_manifest(FIXTURE_MANIFEST, FIXTURE_SIGNATURE, FIXTURE_KEY).unwrap();
    assert_eq!(parsed.version, "0.2.1");
    assert_eq!(parsed.assets["macos-arm64"].size, 1);
    // The production key does not accept it, and any change breaks the signature.
    assert!(
        verify_manifest(
            FIXTURE_MANIFEST,
            FIXTURE_SIGNATURE,
            mokkaterm_update::PUBLIC_KEY
        )
        .is_err()
    );
    let mut tampered = FIXTURE_MANIFEST.to_vec();
    tampered[12] = b'9';
    assert!(verify_manifest(&tampered, FIXTURE_SIGNATURE, FIXTURE_KEY).is_err());
    assert!(verify_manifest(FIXTURE_MANIFEST, "garbage", FIXTURE_KEY).is_err());
}

#[test]
fn the_embedded_public_key_is_valid() {
    assert!(minisign_verify::PublicKey::decode(mokkaterm_update::PUBLIC_KEY).is_ok());
}

#[test]
fn links_outside_the_project_are_rejected_even_when_signed() {
    let keys = keys();
    for body in [
        r#"{"version":"9.0.0","notes_url":"https://evil.example/release"}"#,
        r#"{"version":"9.0.0","notes_url":"https://github.com/mtttia/mokkaterm-evil/x"}"#,
        r#"{"version":"9.0.0","notes_url":"https://github.com/mtttia/mokkaterm/x","assets":{"a":{"url":"https://evil.example/a.zip","sha256":"0","size":1}}}"#,
        r#"{"version":"9.0.0"}"#,
        "not json",
    ] {
        let signature = sign(&keys, body.as_bytes());
        assert!(
            verify_manifest(body.as_bytes(), &signature, &keys.public).is_err(),
            "{body}"
        );
    }
}

#[test]
fn only_newer_versions_are_offered() {
    let keys = keys();
    let current = Version::parse("0.2.0").unwrap();
    let check_version = |version: &str| {
        let body = manifest(version);
        let parsed =
            verify_manifest(body.as_bytes(), &sign(&keys, body.as_bytes()), &keys.public).unwrap();
        newer_than(current, parsed)
    };
    assert_eq!(check_version("0.2.1").unwrap().unwrap().version.patch, 1);
    assert!(check_version("0.2.0").unwrap().is_none());
    assert!(check_version("0.1.9").unwrap().is_none());
    assert!(check_version("0.10.0").unwrap().is_some());
    assert!(check_version("0.3.0-beta").is_err());
}

#[test]
fn checking_downloads_and_verifies_over_http() {
    let keys = keys();
    let body = manifest("0.3.0");
    let signature = sign(&keys, body.as_bytes());
    let base = serve(vec![
        ("/latest.json", 200, body.clone().into_bytes()),
        ("/latest.json.minisig", 200, signature.into_bytes()),
        ("/forged.json", 200, manifest("9.9.9").into_bytes()),
        ("/missing-signature.json", 200, body.into_bytes()),
    ]);
    let url = |path: &str| format!("{base}{path}");
    let endpoints = |manifest: &str, signature: &str| (url(manifest), url(signature));

    let (manifest_url, signature_url) = endpoints("/latest.json", "/latest.json.minisig");
    let ep = Endpoints {
        manifest: &manifest_url,
        signature: &signature_url,
    };
    let update = check("0.2.0", ep, &keys.public).unwrap().unwrap();
    assert_eq!(update.version.to_string(), "0.3.0");
    assert!(update.notes_url.ends_with("/v0.3.0"));
    assert!(check("0.3.0", ep, &keys.public).unwrap().is_none());
    assert!(check("dev", ep, &keys.public).is_err());

    // A manifest that does not match the signature served with it is refused.
    let (manifest_url, signature_url) = endpoints("/forged.json", "/latest.json.minisig");
    let forged = Endpoints {
        manifest: &manifest_url,
        signature: &signature_url,
    };
    assert!(check("0.2.0", forged, &keys.public).is_err());
    // So is a missing signature or an HTTP error.
    let (manifest_url, signature_url) = endpoints("/missing-signature.json", "/nope.minisig");
    let missing = Endpoints {
        manifest: &manifest_url,
        signature: &signature_url,
    };
    assert!(check("0.2.0", missing, &keys.public).is_err());
}

#[test]
fn oversized_responses_are_refused() {
    let keys = keys();
    let huge = vec![b' '; 200 * 1024];
    let base = serve(vec![
        ("/latest.json", 200, huge),
        ("/latest.json.minisig", 200, b"x".to_vec()),
    ]);
    let (manifest_url, signature_url) = (
        format!("{base}/latest.json"),
        format!("{base}/latest.json.minisig"),
    );
    let ep = Endpoints {
        manifest: &manifest_url,
        signature: &signature_url,
    };
    assert!(check("0.2.0", ep, &keys.public).is_err());
}
