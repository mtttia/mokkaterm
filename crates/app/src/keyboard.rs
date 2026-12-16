//! Keystroke encoding for the PTY.
//!
//! Option (Alt) is Meta for the program unless the layout gives it a character: an
//! Italian keyboard types `@` with Option-ò, which must reach the shell as `@`, not as
//! `ESC @`. See [`OptionAsAlt`] for the policy.
//!
//! Three encodings, chosen by what the program in the pane asked for:
//! - the kitty keyboard protocol (`CSI > flags u`), tracked by
//!   `alacritty_terminal`: every combination gets its own sequence, such as
//!   `CSI 13;2u` for Shift-Enter;
//! - xterm's `modifyOtherKeys` (`CSI > 4 ; n m`): `CSI 27;mods;code~` for
//!   combinations the legacy encoding cannot tell apart;
//! - the legacy xterm encoding, used by shells: modifiers on cursor and
//!   function keys are kept (`CSI 1;5C` for Ctrl-Right), Enter stays `\r`.

pub(crate) use mokkaterm_config::OptionAsAlt;

/// What the program in the pane asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct KeyModes {
    pub(crate) application_cursor: bool,
    /// Active kitty keyboard flags (1 disambiguate, 2 event types,
    /// 4 alternate keys, 8 all keys as escape codes, 16 associated text).
    pub(crate) kitty: u8,
    /// xterm `modifyOtherKeys` level: 0 off, 1 or 2.
    pub(crate) modify_other_keys: u8,
    /// What Option (Alt) does when the layout gives it a character.
    pub(crate) option: OptionAsAlt,
}

const DISAMBIGUATE: u8 = 1;
const EVENT_TYPES: u8 = 2;
const ALTERNATE_KEYS: u8 = 4;
const ALL_KEYS: u8 = 8;
const ASSOCIATED_TEXT: u8 = 16;

/// Keys with an escape-sequence form: `CSI number ; mods final`.
#[derive(Clone, Copy)]
struct Functional {
    number: u32,
    final_byte: char,
    /// Unmodified legacy form is `SS3 final` (F1-F4, and cursor keys in
    /// application cursor mode).
    ss3: bool,
    /// Cursor keys follow the application cursor mode.
    cursor: bool,
}

enum Key {
    /// Enter, Tab, Backspace, Escape: their kitty code and legacy byte.
    Control {
        code: u32,
        legacy: u8,
    },
    Functional(Functional),
    Text {
        base: char,
    },
}

fn classify(name: &str) -> Option<Key> {
    let func = |number, final_byte, ss3, cursor| {
        Some(Key::Functional(Functional {
            number,
            final_byte,
            ss3,
            cursor,
        }))
    };
    match name {
        "enter" => Some(Key::Control {
            code: 13,
            legacy: b'\r',
        }),
        "tab" => Some(Key::Control {
            code: 9,
            legacy: b'\t',
        }),
        "backspace" => Some(Key::Control {
            code: 127,
            legacy: 0x7f,
        }),
        "escape" => Some(Key::Control {
            code: 27,
            legacy: 0x1b,
        }),
        "space" => Some(Key::Text { base: ' ' }),
        "up" => func(1, 'A', false, true),
        "down" => func(1, 'B', false, true),
        "right" => func(1, 'C', false, true),
        "left" => func(1, 'D', false, true),
        "home" => func(1, 'H', false, true),
        "end" => func(1, 'F', false, true),
        "insert" => func(2, '~', false, false),
        "delete" => func(3, '~', false, false),
        "pageup" => func(5, '~', false, false),
        "pagedown" => func(6, '~', false, false),
        "f1" => func(1, 'P', true, false),
        "f2" => func(1, 'Q', true, false),
        "f3" => func(1, 'R', true, false),
        "f4" => func(1, 'S', true, false),
        "f5" => func(15, '~', false, false),
        "f6" => func(17, '~', false, false),
        "f7" => func(18, '~', false, false),
        "f8" => func(19, '~', false, false),
        "f9" => func(20, '~', false, false),
        "f10" => func(21, '~', false, false),
        "f11" => func(23, '~', false, false),
        "f12" => func(24, '~', false, false),
        _ => {
            let mut chars = name.chars();
            let base = chars.next()?;
            chars.next().is_none().then_some(Key::Text {
                base: base.to_lowercase().next().unwrap_or(base),
            })
        }
    }
}

/// xterm modifier parameter: 1 + Shift 1 + Alt 2 + Ctrl 4.
fn modifier_param(m: &gpui::Modifiers) -> u32 {
    1 + u32::from(m.shift) + 2 * u32::from(m.alt) + 4 * u32::from(m.control)
}

fn functional_legacy(f: Functional, mods: u32, modes: KeyModes, kitty: bool) -> String {
    // F3 is `CSI 13 ~` under the kitty protocol: `CSI 1;mods R` is also a
    // cursor position report.
    let f = if kitty && f.final_byte == 'R' {
        Functional {
            number: 13,
            final_byte: '~',
            ss3: false,
            cursor: false,
        }
    } else {
        f
    };
    if mods > 1 {
        return format!("\x1b[{};{mods}{}", f.number, f.final_byte);
    }
    if f.final_byte == '~' {
        return format!("\x1b[{}~", f.number);
    }
    let ss3 = f.ss3 || (f.cursor && modes.application_cursor);
    if ss3 && !(kitty && modes.kitty & ALL_KEYS != 0) {
        format!("\x1bO{}", f.final_byte)
    } else {
        format!("\x1b[{}", f.final_byte)
    }
}

/// `CSI code[:alternate] [; mods[:event]] [; text] u`.
fn csi_u(
    code: u32,
    alternate: Option<char>,
    mods: u32,
    held: bool,
    text: Option<&str>,
    flags: u8,
) -> String {
    let mut out = format!("\x1b[{code}");
    if flags & ALTERNATE_KEYS != 0
        && let Some(alternate) = alternate
    {
        out.push_str(&format!(":{}", u32::from(alternate)));
    }
    let repeat = flags & EVENT_TYPES != 0 && held;
    let text = text.filter(|t| flags & ASSOCIATED_TEXT != 0 && !t.chars().any(char::is_control));
    if mods > 1 || repeat || text.is_some() {
        out.push_str(&format!(";{mods}"));
        if repeat {
            out.push_str(":2");
        }
    }
    if let Some(text) = text {
        let points: Vec<String> = text.chars().map(|c| u32::from(c).to_string()).collect();
        out.push(';');
        out.push_str(&points.join(":"));
    }
    out.push('u');
    out
}

/// The legacy control character for Ctrl plus `base`, if there is one.
fn control_char(base: char) -> Option<u8> {
    match base {
        'a'..='z' => Some(base as u8 - b'a' + 1),
        ' ' | '@' | '2' => Some(0),
        '[' | '3' => Some(0x1b),
        '\\' | '4' => Some(0x1c),
        ']' | '5' => Some(0x1d),
        '^' | '6' => Some(0x1e),
        '_' | '/' | '-' | '7' => Some(0x1f),
        '?' | '8' => Some(0x7f),
        _ => None,
    }
}

/// The key press as the character Option composed, when it should be typed as such
/// rather than sent as Meta: Option (and no Ctrl or Cmd) with a character key whose
/// layout gave it text other than the key itself. Shift took part in the composition
/// (Option-Shift-è is `{`), so it is dropped along with Option.
fn composed(k: &gpui::Keystroke, policy: OptionAsAlt) -> Option<gpui::Keystroke> {
    let m = &k.modifiers;
    if !m.alt || m.control || m.platform || policy == OptionAsAlt::Always {
        return None;
    }
    let text = k.key_char.as_deref().filter(|t| !t.is_empty())?;
    // Only character keys compose: Enter, arrows and the like keep their meaning.
    let Some(Key::Text { base }) = classify(&k.key) else {
        return None;
    };
    let mut chars = text.chars();
    let (first, rest) = (chars.next()?, chars.next());
    if text.chars().any(char::is_control) || first.to_lowercase().eq(base.to_lowercase()) {
        return None;
    }
    // Auto: the printable ASCII characters (`@ # [ ] { } ~ \ |`) are typed, the
    // rest (`∫`, `ß`, `€`) leaves Option as Meta so Option-b and Option-f keep working.
    if policy == OptionAsAlt::Auto && !(rest.is_none() && first.is_ascii_graphic()) {
        return None;
    }
    let mut keystroke = k.clone();
    keystroke.key = text.to_owned();
    keystroke.modifiers.alt = false;
    keystroke.modifiers.shift = false;
    Some(keystroke)
}

/// Bytes for a key press, or `None` when the key sends nothing (Cmd chords
/// belong to the application, modifier keys alone produce no input).
pub(crate) fn encode(k: &gpui::Keystroke, held: bool, modes: KeyModes) -> Option<Vec<u8>> {
    if let Some(typed) = composed(k, modes.option) {
        return encode(&typed, held, modes);
    }
    let m = &k.modifiers;
    if m.platform {
        return None;
    }
    let key = classify(&k.key)?;
    let mods = modifier_param(m);
    let flags = modes.kitty;
    let text = k.key_char.clone().filter(|t| !t.is_empty());
    let alt_prefix = |s: String| -> Vec<u8> {
        let mut bytes = s.into_bytes();
        if m.alt {
            bytes.insert(0, 0x1b);
        }
        bytes
    };

    // Kitty keyboard protocol.
    if flags & (DISAMBIGUATE | ALL_KEYS) != 0 {
        let all = flags & ALL_KEYS != 0;
        let out = match key {
            Key::Functional(f) => {
                if all || mods > 1 || held && flags & EVENT_TYPES != 0 {
                    let f = if f.final_byte == 'R' {
                        Functional {
                            number: 13,
                            final_byte: '~',
                            ..f
                        }
                    } else {
                        f
                    };
                    let event = if held && flags & EVENT_TYPES != 0 {
                        ":2"
                    } else {
                        ""
                    };
                    if mods > 1 || !event.is_empty() {
                        format!("\x1b[{};{mods}{event}{}", f.number, f.final_byte)
                    } else if f.final_byte == '~' {
                        format!("\x1b[{}~", f.number)
                    } else {
                        format!("\x1b[{}", f.final_byte)
                    }
                } else {
                    functional_legacy(f, mods, modes, true)
                }
            }
            Key::Control { code, legacy } => {
                if all || mods > 1 || code == 27 {
                    csi_u(code, None, mods, held, None, flags)
                } else {
                    return Some(vec![legacy]);
                }
            }
            Key::Text { base } => {
                if all || m.control || m.alt {
                    let alternate = text
                        .as_deref()
                        .and_then(|t| t.chars().next())
                        .filter(|c| m.shift && *c != base);
                    csi_u(
                        u32::from(base),
                        alternate,
                        mods,
                        held,
                        text.as_deref(),
                        flags,
                    )
                } else {
                    return text
                        .map(String::into_bytes)
                        .or_else(|| Some(base.to_string().into_bytes()));
                }
            }
        };
        return Some(out.into_bytes());
    }

    match key {
        Key::Functional(f) => {
            // Zsh's ZLE and readline use Meta-b/Meta-f for backward/forward-word.
            if m.alt && !m.control && !m.shift && f.cursor && f.number == 1 {
                match f.final_byte {
                    'D' => return Some(b"\x1bb".to_vec()),
                    'C' => return Some(b"\x1bf".to_vec()),
                    _ => {}
                }
            }
            Some(functional_legacy(f, mods, modes, false).into_bytes())
        }
        Key::Control { code, legacy } => {
            let other = modes.modify_other_keys;
            let distinct = match code {
                // Shift- and Ctrl-Enter have no legacy form.
                13 => m.shift || m.control,
                9 => m.control || (other == 2 && m.shift),
                _ => other == 2 && mods > 1,
            };
            if other > 0 && distinct {
                return Some(format!("\x1b[27;{mods};{code}~").into_bytes());
            }
            Some(match code {
                9 if m.shift => alt_prefix("\x1b[Z".into()),
                127 if m.control => alt_prefix("\x08".into()),
                _ => alt_prefix(char::from(legacy).to_string()),
            })
        }
        Key::Text { base } => {
            let other = modes.modify_other_keys;
            if other > 0 && (m.control || m.alt) {
                let legacy_ok =
                    other == 1 && !m.shift && (!m.control || control_char(base).is_some());
                if !legacy_ok {
                    let code = if m.shift {
                        base.to_uppercase().next().unwrap_or(base)
                    } else {
                        base
                    };
                    return Some(format!("\x1b[27;{mods};{}~", u32::from(code)).into_bytes());
                }
            }
            if m.control
                && let Some(byte) = control_char(base)
            {
                return Some(alt_prefix(char::from(byte).to_string()));
            }
            // Meta sends the key itself (`ESC b`), not what Option composed from it (`∫`).
            let text = if m.alt {
                match (m.shift, base.is_alphabetic()) {
                    (true, true) => base.to_uppercase().collect(),
                    _ => base.to_string(),
                }
            } else {
                text.unwrap_or_else(|| base.to_string())
            };
            Some(alt_prefix(text))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(name: &str, text: Option<&str>, mods: &str) -> gpui::Keystroke {
        let mut k = gpui::Keystroke {
            key: name.into(),
            key_char: text.map(Into::into),
            ..Default::default()
        };
        k.modifiers.shift = mods.contains('s');
        k.modifiers.control = mods.contains('c');
        k.modifiers.alt = mods.contains('a');
        k.modifiers.platform = mods.contains('m');
        k
    }
    fn enc(k: &gpui::Keystroke, modes: KeyModes) -> String {
        String::from_utf8(encode(k, false, modes).expect("bytes")).unwrap()
    }
    const LEGACY: KeyModes = KeyModes {
        application_cursor: false,
        kitty: 0,
        modify_other_keys: 0,
        option: OptionAsAlt::Auto,
    };
    fn kitty(flags: u8) -> KeyModes {
        KeyModes {
            kitty: flags,
            ..LEGACY
        }
    }
    fn other(level: u8) -> KeyModes {
        KeyModes {
            modify_other_keys: level,
            ..LEGACY
        }
    }

    #[test]
    fn kitty_disambiguate_sends_every_combination() {
        let k = kitty(DISAMBIGUATE);
        assert_eq!(enc(&key("enter", Some("\n"), ""), k), "\r");
        assert_eq!(enc(&key("enter", Some("\n"), "s"), k), "\x1b[13;2u");
        assert_eq!(enc(&key("enter", Some("\n"), "c"), k), "\x1b[13;5u");
        assert_eq!(enc(&key("enter", Some("\n"), "a"), k), "\x1b[13;3u");
        assert_eq!(enc(&key("tab", Some("\t"), "s"), k), "\x1b[9;2u");
        assert_eq!(enc(&key("backspace", None, "c"), k), "\x1b[127;5u");
        assert_eq!(enc(&key("escape", None, ""), k), "\x1b[27u");
        assert_eq!(enc(&key("a", Some("a"), ""), k), "a");
        assert_eq!(enc(&key("a", Some("A"), "s"), k), "A");
        assert_eq!(enc(&key("c", None, "c"), k), "\x1b[99;5u");
        assert_eq!(enc(&key("x", Some("≈"), "a"), k), "\x1b[120;3u");
        assert_eq!(enc(&key("left", None, "c"), k), "\x1b[1;5D");
        assert_eq!(enc(&key("left", None, ""), k), "\x1b[D");
        assert_eq!(enc(&key("f3", None, "s"), k), "\x1b[13;2~");
    }

    #[test]
    fn kitty_all_keys_alternates_and_text() {
        let k = kitty(DISAMBIGUATE | ALL_KEYS);
        assert_eq!(enc(&key("enter", Some("\n"), ""), k), "\x1b[13u");
        assert_eq!(enc(&key("a", Some("a"), ""), k), "\x1b[97u");
        assert_eq!(enc(&key("a", Some("A"), "s"), k), "\x1b[97;2u");
        let k = kitty(DISAMBIGUATE | ALL_KEYS | ALTERNATE_KEYS | ASSOCIATED_TEXT);
        assert_eq!(enc(&key("a", Some("A"), "s"), k), "\x1b[97:65;2;65u");
        assert_eq!(enc(&key("a", Some("a"), ""), k), "\x1b[97;1;97u");
        let k = kitty(DISAMBIGUATE | EVENT_TYPES);
        let held = encode(&key("enter", Some("\n"), "s"), true, k).unwrap();
        assert_eq!(held, b"\x1b[13;2:2u");
    }

    #[test]
    fn modify_other_keys_marks_ambiguous_chords() {
        assert_eq!(
            enc(&key("enter", Some("\n"), "s"), other(1)),
            "\x1b[27;2;13~"
        );
        assert_eq!(
            enc(&key("enter", Some("\n"), "c"), other(2)),
            "\x1b[27;5;13~"
        );
        assert_eq!(enc(&key("tab", Some("\t"), "c"), other(1)), "\x1b[27;5;9~");
        // Level 1 keeps the well-known legacy forms.
        assert_eq!(enc(&key("c", None, "c"), other(1)), "\x03");
        assert_eq!(enc(&key("tab", Some("\t"), "s"), other(1)), "\x1b[Z");
        assert_eq!(enc(&key("c", None, "c"), other(2)), "\x1b[27;5;99~");
        assert_eq!(enc(&key("c", None, "cs"), other(1)), "\x1b[27;6;67~");
        assert_eq!(enc(&key("1", None, "c"), other(1)), "\x1b[27;5;49~");
    }

    #[test]
    fn legacy_keeps_modifiers_on_cursor_and_function_keys() {
        assert_eq!(enc(&key("enter", Some("\n"), "s"), LEGACY), "\r");
        assert_eq!(enc(&key("enter", Some("\n"), "a"), LEGACY), "\x1b\r");
        assert_eq!(enc(&key("tab", Some("\t"), "s"), LEGACY), "\x1b[Z");
        assert_eq!(enc(&key("backspace", None, "c"), LEGACY), "\x08");
        assert_eq!(enc(&key("right", None, "c"), LEGACY), "\x1b[1;5C");
        assert_eq!(enc(&key("up", None, "s"), LEGACY), "\x1b[1;2A");
        assert_eq!(enc(&key("delete", None, "c"), LEGACY), "\x1b[3;5~");
        assert_eq!(enc(&key("f1", None, ""), LEGACY), "\x1bOP");
        assert_eq!(enc(&key("f5", None, ""), LEGACY), "\x1b[15~");
        assert_eq!(enc(&key("f5", None, "s"), LEGACY), "\x1b[15;2~");
        assert_eq!(enc(&key("left", None, "a"), LEGACY), "\x1bb");
        assert_eq!(enc(&key("space", Some(" "), "c"), LEGACY), "\0");
        assert_eq!(enc(&key("[", None, "c"), LEGACY), "\x1b");
        let app = KeyModes {
            application_cursor: true,
            ..LEGACY
        };
        assert_eq!(enc(&key("up", None, ""), app), "\x1bOA");
        assert_eq!(enc(&key("up", None, "c"), app), "\x1b[1;5A");
    }

    #[test]
    fn option_types_the_ascii_characters_of_the_layout() {
        // Italian layout: Option-ò is `@`, Option-à `#`, Option-è `[`, Option-+ `]`,
        // and Option-Shift-è `{`. GPUI reports the key of the layout and the text.
        for (key, text, mods) in [
            ("ò", "@", "a"),
            ("à", "#", "a"),
            ("è", "[", "a"),
            ("+", "]", "a"),
            ("é", "{", "as"),
            ("5", "~", "a"),
        ] {
            assert_eq!(enc(&key_for(key, text, mods), LEGACY), text, "{key}");
            // The same in the protocols that mark Alt: the character is what is typed.
            assert_eq!(enc(&key_for(key, text, mods), kitty(DISAMBIGUATE)), text);
            assert_eq!(enc(&key_for(key, text, mods), other(2)), text);
        }
        // With Ctrl the chord is for the program: Meta plus the key, nothing typed.
        assert_eq!(enc(&key("ò", Some("@"), "ac"), LEGACY), "\x1bò");
    }

    fn key_for(name: &str, text: &str, mods: &str) -> gpui::Keystroke {
        key(name, Some(text), mods)
    }

    #[test]
    fn option_stays_meta_for_letters_and_non_ascii_text_in_auto() {
        // US layout: Option-b types `∫`, but shells read it as Meta-b.
        assert_eq!(enc(&key("b", Some("∫"), "a"), LEGACY), "\x1bb");
        assert_eq!(enc(&key("f", Some("ƒ"), "a"), LEGACY), "\x1bf");
        // Where Option adds nothing (other platforms), Alt is Meta.
        assert_eq!(enc(&key("b", Some("b"), "a"), LEGACY), "\x1bb");
        assert_eq!(enc(&key("b", Some("B"), "as"), LEGACY), "\x1bB");
        assert_eq!(enc(&key("enter", Some("\n"), "a"), LEGACY), "\x1b\r");
        assert_eq!(enc(&key("space", Some(" "), "a"), LEGACY), "\x1b ");
    }

    #[test]
    fn option_policy_can_force_either_behaviour() {
        let always = KeyModes {
            option: OptionAsAlt::Always,
            ..LEGACY
        };
        // Meta plus the key itself, never what the layout composed from it.
        assert_eq!(enc(&key("ò", Some("@"), "a"), always), "\x1bò");
        assert_eq!(enc(&key("b", Some("∫"), "a"), always), "\x1bb");
        let never = KeyModes {
            option: OptionAsAlt::Never,
            ..LEGACY
        };
        assert_eq!(enc(&key("b", Some("∫"), "a"), never), "∫");
        assert_eq!(enc(&key("s", Some("ß"), "a"), never), "ß");
        assert_eq!(enc(&key("ò", Some("@"), "a"), never), "@");
        // Keys without a character stay as they are.
        assert_eq!(enc(&key("left", None, "a"), never), "\x1bb");
    }

    #[test]
    fn command_chords_and_bare_modifiers_send_nothing() {
        assert_eq!(
            encode(&key("c", Some("c"), "m"), false, kitty(ALL_KEYS)),
            None
        );
        assert_eq!(encode(&key("shift", None, "s"), false, LEGACY), None);
    }
}
