use super::*;
use mokkaterm_terminal::WorkingDirectory;

#[test]
fn a_reported_host_is_local_when_empty_localhost_or_this_machine() {
    assert!(is_local_host("", "my-mac.local"));
    assert!(is_local_host("localhost", "my-mac.local"));
    assert!(is_local_host("LOCALHOST", ""));
    assert!(is_local_host("my-mac.local", "my-mac.local"));
    // The same machine under its short name, or in other case.
    assert!(is_local_host("my-mac", "my-mac.local"));
    assert!(is_local_host("My-Mac.lan", "my-mac.local"));
    // Another machine: a shell logged in over ssh.
    assert!(!is_local_host("build-server", "my-mac.local"));
    assert!(!is_local_host("build-server.example.com", ""));
}

#[test]
fn only_an_existing_local_directory_is_inherited() {
    let directory = std::env::temp_dir().canonicalize().unwrap();
    let report = |host: &str, path: &str| WorkingDirectory {
        host: host.into(),
        path: path.into(),
    };
    let path = directory.to_str().unwrap();
    assert_eq!(
        local_directory(&report("", path), "my-mac"),
        Some(directory.clone())
    );
    assert_eq!(
        local_directory(&report("my-mac", path), "my-mac"),
        Some(directory.clone())
    );
    // Another machine, a missing directory, a file and a relative path are all refused.
    assert_eq!(local_directory(&report("other", path), "my-mac"), None);
    assert_eq!(
        local_directory(&report("", "/surely/not/a/real/directory"), "my-mac"),
        None
    );
    assert_eq!(local_directory(&report("", "/etc/hosts"), "my-mac"), None);
    assert_eq!(local_directory(&report("", "relative/dir"), "my-mac"), None);
}
