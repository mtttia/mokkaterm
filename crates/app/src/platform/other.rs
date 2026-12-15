pub(crate) fn request_attention(_critical: bool) {}

pub(crate) fn request_bell_attention() {}

/// Show a notification banner through `notify-send`, when the desktop has it.
pub(crate) fn send_notification(title: &str, body: &str) {
    let _ = std::process::Command::new("notify-send")
        .args(["--app-name=MokkaTerm", "--", title, body])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

pub(crate) fn set_dock_icon_if_unbundled() {}

pub(crate) fn drag_native_window() {}

/// The system "Reduce motion" accessibility setting (not queried on this platform).
pub(crate) fn reduce_motion() -> bool {
    false
}
