//! Keyboard shortcut model: chords, the catalogue of customizable actions and
//! their default bindings.
//!
//! A chord is written in the configuration as modifiers and a key joined by
//! `+`, for example `cmd+shift+t`, `ctrl+tab` or `cmd+=`. The key `+` itself is
//! written `plus`. Keys are stored in their unshifted form (`]`, not `}`), the
//! shift modifier is explicit.
use anyhow::{Result, bail};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Chord {
    pub platform: bool,
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: String,
}

const NAMED_KEYS: &[&str] = &[
    "tab",
    "enter",
    "escape",
    "space",
    "backspace",
    "delete",
    "insert",
    "left",
    "right",
    "up",
    "down",
    "home",
    "end",
    "pageup",
    "pagedown",
];

/// Map a key as reported with Shift held (US layout) to its base key.
pub fn normalize_key(key: &str) -> String {
    let lower = key.to_ascii_lowercase();
    let mapped = match lower.as_str() {
        "+" | "plus" => "=",
        "_" | "minus" => "-",
        "{" => "[",
        "}" => "]",
        "<" => ",",
        ">" => ".",
        "?" => "/",
        ":" => ";",
        "\"" => "'",
        "|" => "\\",
        "~" => "`",
        "!" => "1",
        "@" => "2",
        "#" => "3",
        "$" => "4",
        "%" => "5",
        "^" => "6",
        "&" => "7",
        "*" => "8",
        "(" => "9",
        ")" => "0",
        "esc" => "escape",
        "return" => "enter",
        other => other,
    };
    mapped.to_owned()
}

fn is_valid_key(key: &str) -> bool {
    if NAMED_KEYS.contains(&key) {
        return true;
    }
    if let Some(number) = key.strip_prefix('f')
        && let Ok(n) = number.parse::<u8>()
    {
        return (1..=20).contains(&n);
    }
    let mut chars = key.chars();
    matches!((chars.next(), chars.next()), (Some(c), None) if !c.is_whitespace() && !c.is_control() && c != '+')
}

impl Chord {
    /// Parse the configuration spelling. Whitespace and case are ignored.
    pub fn parse(input: &str) -> Result<Self> {
        let cleaned: String = input
            .split_whitespace()
            .collect::<String>()
            .to_ascii_lowercase();
        if cleaned.is_empty() {
            bail!("empty shortcut");
        }
        let mut parts: Vec<&str> = cleaned.split('+').collect();
        let key_part = parts.pop().unwrap_or_default();
        let mut chord = Chord::default();
        for modifier in parts {
            match modifier {
                "cmd" | "command" | "super" | "platform" | "meta" => chord.platform = true,
                "ctrl" | "control" => chord.control = true,
                "alt" | "option" | "opt" => chord.alt = true,
                "shift" => chord.shift = true,
                other => bail!("unknown modifier {other:?} in shortcut {input:?}"),
            }
        }
        let key = normalize_key(key_part);
        if !is_valid_key(&key) {
            bail!("invalid key {key_part:?} in shortcut {input:?}");
        }
        chord.key = key;
        Ok(chord)
    }

    /// A binding must use a command, control or alt modifier: otherwise it would
    /// capture normal terminal input.
    pub fn is_valid_binding(&self) -> bool {
        self.platform || self.control || self.alt
    }

    /// Canonical configuration spelling; `Chord::parse` reads it back.
    pub fn to_config(&self) -> String {
        let mut out = String::new();
        for (on, name) in [
            (self.platform, "cmd"),
            (self.control, "ctrl"),
            (self.alt, "alt"),
            (self.shift, "shift"),
        ] {
            if on {
                out.push_str(name);
                out.push('+');
            }
        }
        out.push_str(if self.key == "+" { "plus" } else { &self.key });
        out
    }

    /// Human readable spelling: macOS symbols or `Ctrl Shift T`.
    pub fn display(&self, mac: bool) -> String {
        let mut parts: Vec<String> = Vec::new();
        if mac {
            if self.control {
                parts.push("⌃".into());
            }
            if self.alt {
                parts.push("⌥".into());
            }
            if self.shift {
                parts.push("⇧".into());
            }
            if self.platform {
                parts.push("⌘".into());
            }
        } else {
            if self.control {
                parts.push("Ctrl".into());
            }
            if self.alt {
                parts.push("Alt".into());
            }
            if self.shift {
                parts.push("Shift".into());
            }
            if self.platform {
                parts.push("Super".into());
            }
        }
        parts.push(display_key(&self.key));
        if mac {
            parts.join(" ")
        } else {
            parts.join(" + ")
        }
    }

    pub fn matches(
        &self,
        platform: bool,
        control: bool,
        alt: bool,
        shift: bool,
        key: &str,
    ) -> bool {
        self.platform == platform
            && self.control == control
            && self.alt == alt
            && self.shift == shift
            && self.key == normalize_key(key)
    }
}

fn display_key(key: &str) -> String {
    match key {
        "left" => "←".into(),
        "right" => "→".into(),
        "up" => "↑".into(),
        "down" => "↓".into(),
        "enter" => "Enter".into(),
        "escape" => "Esc".into(),
        "tab" => "Tab".into(),
        "space" => "Space".into(),
        "backspace" => "⌫".into(),
        "delete" => "⌦".into(),
        "pageup" => "PageUp".into(),
        "pagedown" => "PageDown".into(),
        "home" => "Home".into(),
        "end" => "End".into(),
        "insert" => "Insert".into(),
        other if other.len() > 1 => other.to_ascii_uppercase(),
        other => other.to_uppercase(),
    }
}

/// A customizable action with its default bindings.
#[derive(Debug, Clone, Copy)]
pub struct ActionSpec {
    pub id: &'static str,
    /// Group id: `tab`, `pane`, `search`, `shell`, `mode` or `view`.
    pub group: &'static str,
    pub mac: &'static [&'static str],
    pub other: &'static [&'static str],
}

impl ActionSpec {
    pub fn defaults(&self, mac: bool) -> Vec<Chord> {
        let list = if mac { self.mac } else { self.other };
        list.iter().filter_map(|c| Chord::parse(c).ok()).collect()
    }
}

macro_rules! action {
    ($id:literal, $group:expr, [$($mac:literal),*], [$($other:literal),*]) => {
        ActionSpec { id: $id, group: $group, mac: &[$($mac),*], other: &[$($other),*] }
    };
}

pub const GROUP_TAB: &str = "tab";
pub const GROUP_PANE: &str = "pane";
pub const GROUP_SEARCH: &str = "search";
pub const GROUP_SHELL: &str = "shell";
pub const GROUP_MODE: &str = "mode";
pub const GROUP_VIEW: &str = "view";

pub const ACTIONS: &[ActionSpec] = &[
    action!("tab.new", GROUP_TAB, ["cmd+t"], ["ctrl+shift+t"]),
    action!("tab.close", GROUP_TAB, ["cmd+w"], ["ctrl+shift+w"]),
    action!(
        "tab.reopen",
        GROUP_TAB,
        ["cmd+shift+t"],
        ["ctrl+alt+shift+t"]
    ),
    action!("tab.rename", GROUP_TAB, ["cmd+shift+r"], ["ctrl+shift+r"]),
    action!(
        "tab.next",
        GROUP_TAB,
        ["ctrl+tab", "cmd+shift+]"],
        ["ctrl+tab"]
    ),
    action!(
        "tab.previous",
        GROUP_TAB,
        ["ctrl+shift+tab", "cmd+shift+["],
        ["ctrl+shift+tab"]
    ),
    action!(
        "tab.move_left",
        GROUP_TAB,
        ["cmd+alt+shift+pageup"],
        ["ctrl+alt+shift+pageup"]
    ),
    action!(
        "tab.move_right",
        GROUP_TAB,
        ["cmd+alt+shift+pagedown"],
        ["ctrl+alt+shift+pagedown"]
    ),
    action!(
        "tab.to_pane_left",
        GROUP_TAB,
        ["cmd+alt+shift+j"],
        ["ctrl+alt+shift+j"]
    ),
    action!(
        "tab.to_pane_right",
        GROUP_TAB,
        ["cmd+alt+shift+k"],
        ["ctrl+alt+shift+k"]
    ),
    action!(
        "pane.split_horizontal",
        GROUP_PANE,
        ["cmd+d"],
        ["ctrl+shift+d"]
    ),
    action!(
        "pane.split_vertical",
        GROUP_PANE,
        ["cmd+shift+d"],
        ["ctrl+alt+shift+d"]
    ),
    action!(
        "pane.close",
        GROUP_PANE,
        ["cmd+shift+w"],
        ["ctrl+alt+shift+w"]
    ),
    action!(
        "pane.maximize",
        GROUP_PANE,
        ["cmd+shift+enter"],
        ["ctrl+shift+enter"]
    ),
    action!(
        "pane.to_new_tab",
        GROUP_PANE,
        ["cmd+shift+e"],
        ["ctrl+shift+e"]
    ),
    action!(
        "pane.next",
        GROUP_PANE,
        ["cmd+alt+right"],
        ["ctrl+alt+right"]
    ),
    action!(
        "pane.previous",
        GROUP_PANE,
        ["cmd+alt+left"],
        ["ctrl+alt+left"]
    ),
    action!(
        "pane.move_next",
        GROUP_PANE,
        ["cmd+alt+shift+right"],
        ["ctrl+alt+shift+right"]
    ),
    action!(
        "pane.move_previous",
        GROUP_PANE,
        ["cmd+alt+shift+left"],
        ["ctrl+alt+shift+left"]
    ),
    action!("pane.grow", GROUP_PANE, ["cmd+alt+up"], ["ctrl+alt+up"]),
    action!(
        "pane.shrink",
        GROUP_PANE,
        ["cmd+alt+down"],
        ["ctrl+alt+down"]
    ),
    action!("search.find", GROUP_SEARCH, ["cmd+f"], ["ctrl+shift+f"]),
    action!("terminal.clear", GROUP_SHELL, ["cmd+k"], ["ctrl+shift+k"]),
    action!(
        "prompt.previous",
        GROUP_SHELL,
        ["cmd+up"],
        ["ctrl+shift+up"]
    ),
    action!(
        "prompt.next",
        GROUP_SHELL,
        ["cmd+down"],
        ["ctrl+shift+down"]
    ),
    action!(
        "output.select",
        GROUP_SHELL,
        ["cmd+shift+a"],
        ["ctrl+shift+a"]
    ),
    action!("mode.tab", GROUP_MODE, ["alt+t"], ["alt+t"]),
    action!("mode.pane", GROUP_MODE, ["alt+p"], ["alt+p"]),
    action!("mode.resize", GROUP_MODE, ["alt+n"], ["alt+n"]),
    action!(
        "font.increase",
        GROUP_VIEW,
        ["cmd+=", "cmd+shift+="],
        ["ctrl+shift+="]
    ),
    action!(
        "font.decrease",
        GROUP_VIEW,
        ["cmd+-", "cmd+shift+-"],
        ["ctrl+shift+-"]
    ),
    action!("settings", GROUP_VIEW, ["cmd+,"], ["ctrl+shift+,"]),
    action!(
        "palette.open",
        GROUP_VIEW,
        ["cmd+shift+p"],
        ["ctrl+shift+p"]
    ),
];

pub fn action(id: &str) -> Option<&'static ActionSpec> {
    ACTIONS.iter().find(|a| a.id == id)
}

/// Fixed shortcuts shown for reference; they are not customizable.
/// `(id, macOS keys, other platforms keys)`; the label is the catalog key `fixed.<id>`.
pub const FIXED: &[(&str, &str, &str)] = &[
    ("copy", "⌘ C", "Ctrl + Shift + C"),
    ("paste", "⌘ V", "Ctrl + Shift + V"),
    ("scroll", "⇧ PageUp / PageDown", "Shift + PageUp / PageDown"),
    ("word", "⌥ ← / →", "Alt + ← / →"),
    ("search_step", "Enter / ⇧ Enter", "Enter / Shift + Enter"),
    ("exit_menu", "Esc / Enter", "Esc / Enter"),
];

/// Actions added after a first release. A configuration written before them may already use
/// their keys for something else, so their defaults give way to the user's choice instead of
/// making the file invalid.
const YIELDING: &[&str] = &["tab.reopen", "terminal.clear"];

/// Effective bindings of every action for a platform: the user override (a
/// single chord) replaces the defaults.
pub fn effective(
    overrides: &std::collections::BTreeMap<String, String>,
    mac: bool,
) -> Vec<(&'static ActionSpec, Vec<Chord>)> {
    ACTIONS
        .iter()
        .map(|spec| {
            let chords = match overrides.get(spec.id).and_then(|c| Chord::parse(c).ok()) {
                Some(chord) => vec![chord],
                None => {
                    let mut defaults = spec.defaults(mac);
                    if YIELDING.contains(&spec.id) {
                        defaults.retain(|chord| {
                            !overrides
                                .values()
                                .any(|text| Chord::parse(text).is_ok_and(|taken| taken == *chord))
                        });
                    }
                    defaults
                }
            };
            (spec, chords)
        })
        .collect()
}

/// The action that already uses `chord`, ignoring `except`.
pub fn conflict(
    overrides: &std::collections::BTreeMap<String, String>,
    mac: bool,
    except: &str,
    chord: &Chord,
) -> Option<&'static ActionSpec> {
    effective(overrides, mac)
        .into_iter()
        .find(|(spec, chords)| spec.id != except && chords.contains(chord))
        .map(|(spec, _)| spec)
}
