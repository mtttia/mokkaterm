//! Unit tests, grouped by the module they cover.

use crate::*;

mod input;
mod links;
mod menus;
mod modal;
mod paint;
mod session;
mod shell;
mod shortcuts;
mod theme;

/// Legacy encoding (no keyboard protocol requested).
fn key_bytes(k: &gpui::Keystroke, application_cursor: bool) -> Option<Vec<u8>> {
    keyboard::encode(
        k,
        false,
        keyboard::KeyModes {
            application_cursor,
            ..Default::default()
        },
    )
}

/// Shortcut for a key press with the default bindings of the current platform.
fn global_shortcut(k: &gpui::Keystroke) -> Option<GlobalShortcut> {
    Bindings::new(&Preferences::default()).lookup(k)
}
