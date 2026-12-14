pub(crate) fn request_bell_attention() {}

pub(crate) fn drag_native_window() {}

/// The system "Reduce motion" accessibility setting (not queried on this platform).
pub(crate) fn reduce_motion() -> bool {
    false
}
