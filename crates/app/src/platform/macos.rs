pub(crate) fn request_bell_attention() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSRequestUserAttentionType};
    if let Some(main_thread) = MainThreadMarker::new() {
        NSApplication::sharedApplication(main_thread)
            .requestUserAttention(NSRequestUserAttentionType::InformationalRequest);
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
