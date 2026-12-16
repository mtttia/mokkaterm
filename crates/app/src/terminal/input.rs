use crate::*;

/// The keystroke as typed with Caps Lock taken into account. GPUI builds
/// `key_char` from Shift and Option only, so with Caps Lock on letters would
/// still arrive in lower case. As on macOS, Caps Lock upper-cases letters
/// (with or without Shift) and leaves digits and symbols alone.
pub(crate) fn with_capslock(k: &gpui::Keystroke, capslock: bool) -> gpui::Keystroke {
    let mut k = k.clone();
    if capslock && !k.modifiers.control && !k.modifiers.platform {
        k.key_char = k
            .key_char
            .map(|text| text.chars().flat_map(char::to_uppercase).collect());
    }
    k
}
/// The PTY is untrusted; clipboard input is explicit and control escapes are removed.
pub(crate) fn paste_bytes(text: &str, bracketed: bool) -> Option<Vec<u8>> {
    if text.len() > 65_536 || (!bracketed && text.contains(['\n', '\r'])) {
        return None;
    }
    let clean: String = text
        .chars()
        .filter(|c| !c.is_control() || matches!(*c, '\t' | '\r' | '\n'))
        .collect();
    if bracketed {
        Some(
            format!(
                "\x1b[200~{}\x1b[201~",
                clean.replace("\r\n", "\n").replace('\n', "\r")
            )
            .into_bytes(),
        )
    } else {
        Some(clean.into_bytes())
    }
}

/// What dropping files on a pane types: their paths, escaped for the shell the way the
/// other macOS terminals do, each followed by a space. `None` when a name cannot be typed
/// safely: one with control characters (a newline would run a command) or not UTF-8.
pub(crate) fn dropped_paths_text(paths: &[std::path::PathBuf]) -> Option<String> {
    const SPECIAL: &str = " !\"#$&'()*,:;<=>?[\\]^`{|}~";
    let mut text = String::new();
    for path in paths {
        let path = path.to_str()?;
        if path.chars().any(char::is_control) {
            return None;
        }
        for c in path.chars() {
            if SPECIAL.contains(c) {
                text.push('\\');
            }
            text.push(c);
        }
        text.push(' ');
    }
    Some(text)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WheelRoute {
    History,
    Mouse,
    Alternate,
}

pub(crate) fn wheel_route(mode: TermMode, bypass_mouse: bool) -> WheelRoute {
    if bypass_mouse {
        WheelRoute::History
    } else if mode.intersects(TermMode::MOUSE_MODE) {
        WheelRoute::Mouse
    } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
        WheelRoute::Alternate
    } else {
        WheelRoute::History
    }
}

#[derive(Default)]
pub(crate) struct WheelAccumulator {
    pub(crate) remainder: f32,
    pub(crate) route: Option<WheelRoute>,
}
impl WheelAccumulator {
    pub(crate) fn consume(&mut self, route: WheelRoute, delta: f32) -> i32 {
        if self.route != Some(route) {
            self.remainder = 0.;
            self.route = Some(route);
        }
        if !delta.is_finite() || delta == 0. {
            return 0;
        }
        if self.remainder.signum() != delta.signum() {
            self.remainder = 0.;
        }
        self.remainder += delta.clamp(-100., 100.);
        let steps = self.remainder.trunc() as i32;
        self.remainder -= steps as f32;
        steps
    }
}

pub(crate) fn alternate_scroll_bytes(up: bool, application_cursor: bool) -> &'static [u8] {
    match (up, application_cursor) {
        (true, false) => b"\x1b[A",
        (false, false) => b"\x1b[B",
        (true, true) => b"\x1bOA",
        (false, true) => b"\x1bOB",
    }
}

/// Encode a wheel press in the active xterm mouse protocol.
pub(crate) fn wheel_mouse_bytes(
    point: Point,
    mode: TermMode,
    up: bool,
    modifiers: gpui::Modifiers,
) -> Option<Vec<u8>> {
    let col = point.column.0.checked_add(1)?;
    let row = usize::try_from(point.line.0).ok()?.checked_add(1)?;
    let code = if up { 64_u8 } else { 65_u8 }
        + if modifiers.alt { 8 } else { 0 }
        + if modifiers.control { 16 } else { 0 };
    if mode.contains(TermMode::SGR_MOUSE) {
        return Some(format!("\x1b[<{code};{col};{row}M").into_bytes());
    }
    if mode.contains(TermMode::UTF8_MOUSE) {
        if col > 2015 || row > 2015 {
            return None;
        }
        let mut report = String::from("\x1b[M");
        report.push(char::from(code + 32));
        report.push(char::from_u32((col + 32) as u32)?);
        report.push(char::from_u32((row + 32) as u32)?);
        return Some(report.into_bytes());
    }
    if col <= 223 && row <= 223 {
        Some(vec![
            27,
            b'[',
            b'M',
            code + 32,
            (col + 32) as u8,
            (row + 32) as u8,
        ])
    } else {
        None
    }
}

pub(crate) fn mouse_bytes(
    point: Point,
    sgr: bool,
    released: bool,
    motion: bool,
) -> Option<Vec<u8>> {
    let col = point.column.0 + 1;
    let row = usize::try_from(point.line.0).ok()? + 1;
    if sgr {
        let code = if motion { 32 } else { 0 };
        Some(
            format!(
                "\x1b[<{code};{col};{row}{}",
                if released { 'm' } else { 'M' }
            )
            .into_bytes(),
        )
    } else if col <= 223 && row <= 223 {
        let code = if released {
            3
        } else if motion {
            32
        } else {
            0
        };
        Some(vec![
            27,
            b'[',
            b'M',
            32 + code,
            (32 + col) as u8,
            (32 + row) as u8,
        ])
    } else {
        None
    }
}
