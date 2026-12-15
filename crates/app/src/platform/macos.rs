/// Ask the system for attention. A critical request makes the Dock icon jump until the
/// application is brought to the front; an informational one jumps once.
pub(crate) fn request_attention(critical: bool) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSRequestUserAttentionType};
    if let Some(main_thread) = MainThreadMarker::new() {
        NSApplication::sharedApplication(main_thread).requestUserAttention(if critical {
            NSRequestUserAttentionType::CriticalRequest
        } else {
            NSRequestUserAttentionType::InformationalRequest
        });
    }
}

pub(crate) fn request_bell_attention() {
    request_attention(false);
}

/// Whether the program runs from an application bundle, which the notification centre
/// needs to know who is posting.
fn is_bundled() -> bool {
    objc2_foundation::NSBundle::mainBundle()
        .bundleIdentifier()
        .is_some()
}

/// Show a notification banner. The text is the caller's: keep terminal output out of it.
/// Without a bundle (a build run from the source tree) the notification centre cannot be
/// used, so the text goes through `osascript` instead.
pub(crate) fn send_notification(title: &str, body: &str) {
    if !is_bundled() {
        send_with_osascript(title, body);
        return;
    }
    use block2::RcBlock;
    use objc2::runtime::Bool;
    use objc2_foundation::{NSError, NSString};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNMutableNotificationContent, UNNotificationRequest,
        UNNotificationSound, UNUserNotificationCenter,
    };
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let center = UNUserNotificationCenter::currentNotificationCenter();
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(title));
    content.setBody(&NSString::from_str(body));
    content.setSound(Some(&UNNotificationSound::defaultSound()));
    let identifier = NSString::from_str(&format!(
        "mokkaterm-{}",
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let request =
        UNNotificationRequest::requestWithIdentifier_content_trigger(&identifier, &content, None);
    // The first time this asks the user for permission; the banner is posted once the
    // answer is known, and never when it is no.
    let post_center = center.clone();
    let handler = RcBlock::new(move |granted: Bool, _error: *mut NSError| {
        if granted.as_bool() {
            post_center.addNotificationRequest_withCompletionHandler(&request, None);
        }
    });
    center.requestAuthorizationWithOptions_completionHandler(
        UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
        &handler,
    );
}

fn send_with_osascript(title: &str, body: &str) {
    // The text travels as arguments, so nothing in it can be taken for script.
    let _ = std::process::Command::new("osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "display notification (item 2 of argv) with title (item 1 of argv)",
            "-e",
            "end run",
            "--",
            title,
            body,
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

/// A build run from the source tree has no bundle and so no icon: give the Dock the logo.
pub(crate) fn set_dock_icon_if_unbundled() {
    use objc2::{AnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;
    const LOGO: &[u8] = include_bytes!("../../../../assets/logo/mokkaterm-icon.png");
    if is_bundled() {
        return;
    }
    if let Some(main_thread) = MainThreadMarker::new() {
        let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(LOGO));
        // SAFETY: called on the main thread with an image that lives for the call.
        unsafe {
            NSApplication::sharedApplication(main_thread).setApplicationIconImage(image.as_deref());
        }
    }
}

pub(crate) fn drag_native_window() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    if let Some(main_thread) = MainThreadMarker::new() {
        let app = NSApplication::sharedApplication(main_thread);
        if let (Some(window), Some(event)) = (app.keyWindow(), app.currentEvent()) {
            window.performWindowDragWithEvent(&event);
        }
    }
}

/// The system "Reduce motion" accessibility setting.
pub(crate) fn reduce_motion() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}
