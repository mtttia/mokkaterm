//! Editing a short line of text from key presses, for the fields the window draws itself
//! (tab and pane names, the search bar).

use crate::*;

/// Apply a key press to `text`: Backspace deletes the last character and a plain printable
/// key is appended while `text` stays within `max_bytes`. Returns whether `text` changed.
pub(crate) fn type_into(
    text: &mut String,
    event: &KeyDownEvent,
    capslock: bool,
    max_bytes: usize,
) -> bool {
    let modifiers = event.keystroke.modifiers;
    if event.keystroke.key == "backspace" {
        return text.pop().is_some();
    }
    if modifiers.control || modifiers.platform || modifiers.alt {
        return false;
    }
    let typed = with_capslock(&event.keystroke, capslock);
    let typed_text = typed
        .key_char
        .as_deref()
        .or_else(|| (typed.key.chars().count() == 1).then_some(typed.key.as_str()));
    match typed_text {
        Some(typed_text)
            if !typed_text.chars().any(char::is_control)
                && text.len() + typed_text.len() <= max_bytes =>
        {
            text.push_str(typed_text);
            true
        }
        _ => false,
    }
}
