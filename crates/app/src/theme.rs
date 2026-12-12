use crate::*;

pub(crate) fn resolved_theme(theme: Theme, appearance: gpui::WindowAppearance) -> Theme {
    match theme {
        Theme::System => match appearance {
            gpui::WindowAppearance::Light | gpui::WindowAppearance::VibrantLight => Theme::Light,
            gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark => Theme::Dark,
        },
        explicit => explicit,
    }
}

/// Every colour of a theme: terminal (`background`, `foreground`, `cursor`) and
/// application chrome (the rest).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Palette {
    pub(crate) background: u32,
    pub(crate) foreground: u32,
    pub(crate) cursor: u32,
    pub(crate) window: u32,
    pub(crate) bar: u32,
    pub(crate) muted: u32,
    pub(crate) selected: u32,
    pub(crate) accent: u32,
    pub(crate) border: u32,
    /// Uses Ghostty's ANSI colours.
    pub(crate) ghostty: bool,
}
/// A built-in theme: three base colours, the chrome is derived from them.
#[derive(Clone, Copy)]
pub(crate) struct BuiltinTheme {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) background: u32,
    pub(crate) foreground: u32,
    pub(crate) cursor: u32,
}
impl BuiltinTheme {
    pub(crate) fn palette(&self) -> Palette {
        Palette {
            background: self.background,
            foreground: self.foreground,
            cursor: self.cursor,
            window: mix(self.background, self.foreground, 0.03),
            bar: mix(self.background, self.foreground, 0.08),
            muted: mix(self.foreground, self.background, 0.42),
            selected: mix(self.background, self.cursor, 0.24),
            accent: self.cursor,
            border: mix(self.background, self.foreground, 0.16),
            ghostty: self.id == "ghostty",
        }
    }
}
/// The colours of a theme in editing order; labels are the catalog keys
/// `theme_field.<id>` and `theme_field.<id>.help`.
pub(crate) const THEME_FIELDS: [&str; 9] = [
    "background",
    "foreground",
    "cursor",
    "window",
    "bar",
    "muted",
    "selected",
    "accent",
    "border",
];
impl Palette {
    pub(crate) fn fields(&self) -> [u32; 9] {
        [
            self.background,
            self.foreground,
            self.cursor,
            self.window,
            self.bar,
            self.muted,
            self.selected,
            self.accent,
            self.border,
        ]
    }
    pub(crate) fn from_fields(f: [u32; 9]) -> Self {
        Self {
            background: f[0],
            foreground: f[1],
            cursor: f[2],
            window: f[3],
            bar: f[4],
            muted: f[5],
            selected: f[6],
            accent: f[7],
            border: f[8],
            ghostty: false,
        }
    }
    pub(crate) fn custom(theme: &mokkaterm_config::CustomTheme) -> Self {
        let mut fields = [0u32; 9];
        for (slot, text) in fields.iter_mut().zip(theme.colors()) {
            *slot = mokkaterm_config::parse_hex_color(text).unwrap_or(0);
        }
        Self::from_fields(fields)
    }
}
/// Colours of the application chrome (tab bar, status bar, settings, dialogs),
/// derived from the selected theme so the whole window follows it.
#[derive(Clone, Copy)]
pub(crate) struct Chrome {
    pub(crate) bg: u32,
    pub(crate) bar: u32,
    pub(crate) text: u32,
    pub(crate) muted: u32,
    pub(crate) selected: u32,
    pub(crate) accent: u32,
    pub(crate) border: u32,
}
pub(crate) fn mix(from: u32, to: u32, amount: f32) -> u32 {
    let channel = |shift: u32| {
        let a = ((from >> shift) & 0xff) as f32;
        let b = ((to >> shift) & 0xff) as f32;
        (a + (b - a) * amount).round().clamp(0., 255.) as u32
    };
    channel(16) << 16 | channel(8) << 8 | channel(0)
}
impl Palette {
    pub(crate) fn chrome(&self) -> Chrome {
        Chrome {
            bg: self.window,
            bar: self.bar,
            text: self.foreground,
            muted: self.muted,
            selected: self.selected,
            accent: self.accent,
            border: self.border,
        }
    }
}
pub(crate) const DARK_PALETTES: [BuiltinTheme; 7] = [
    BuiltinTheme {
        id: "mokka",
        name: "Mokka",
        background: 0x1f130d,
        foreground: 0xf0e2cf,
        cursor: 0xe39b45,
    },
    BuiltinTheme {
        id: "midnight",
        name: "Midnight",
        background: 0x111722,
        foreground: 0xd6e1ee,
        cursor: 0x71d7ce,
    },
    BuiltinTheme {
        id: "graphite",
        name: "Graphite",
        background: 0x24262c,
        foreground: 0xe8e8e8,
        cursor: 0x7fc4bb,
    },
    BuiltinTheme {
        id: "deep-sea",
        name: "Deep sea",
        background: 0x12252c,
        foreground: 0xcce9e8,
        cursor: 0x78d4d0,
    },
    BuiltinTheme {
        id: "aubergine",
        name: "Aubergine",
        background: 0x241c2a,
        foreground: 0xeadff0,
        cursor: 0xd4a6df,
    },
    BuiltinTheme {
        id: "dusk",
        name: "Dusk",
        background: 0x252321,
        foreground: 0xece4d7,
        cursor: 0xa8c6a0,
    },
    BuiltinTheme {
        id: "ghostty",
        name: "Ghostty",
        background: 0x282c34,
        foreground: 0xffffff,
        cursor: 0xffffff,
    },
];
pub(crate) const LIGHT_PALETTES: [BuiltinTheme; 6] = [
    BuiltinTheme {
        id: "latte",
        name: "Latte",
        background: 0xf6ede1,
        foreground: 0x2b1a12,
        cursor: 0xb8691d,
    },
    BuiltinTheme {
        id: "cloud",
        name: "Cloud",
        background: 0xf3f7f7,
        foreground: 0x26383e,
        cursor: 0x368e84,
    },
    BuiltinTheme {
        id: "paper",
        name: "Paper",
        background: 0xfaf6ef,
        foreground: 0x3e3936,
        cursor: 0x518780,
    },
    BuiltinTheme {
        id: "mist",
        name: "Mist",
        background: 0xedf3f8,
        foreground: 0x2c3c4b,
        cursor: 0x458c92,
    },
    BuiltinTheme {
        id: "sand",
        name: "Sand",
        background: 0xf5f0e5,
        foreground: 0x433d35,
        cursor: 0x728e6e,
    },
    BuiltinTheme {
        id: "frost",
        name: "Frost",
        background: 0xf7f8fa,
        foreground: 0x353c4a,
        cursor: 0x51999c,
    },
];
pub(crate) fn variant_of(theme: Theme) -> ThemeVariant {
    if theme == Theme::Light {
        ThemeVariant::Light
    } else {
        ThemeVariant::Dark
    }
}
pub(crate) fn selected_theme_id(prefs: &Preferences, variant: ThemeVariant) -> &str {
    match variant {
        ThemeVariant::Light => &prefs.appearance.light_palette,
        ThemeVariant::Dark => &prefs.appearance.dark_palette,
    }
}
/// A theme available for selection: built-in or defined by the user.
pub(crate) struct ThemeEntry {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) palette: Palette,
    pub(crate) builtin: bool,
}
pub(crate) fn theme_entries(prefs: &Preferences, variant: ThemeVariant) -> Vec<ThemeEntry> {
    let builtins = match variant {
        ThemeVariant::Light => &LIGHT_PALETTES[..],
        ThemeVariant::Dark => &DARK_PALETTES[..],
    };
    let mut entries: Vec<ThemeEntry> = builtins
        .iter()
        .map(|b| ThemeEntry {
            id: b.id.into(),
            name: b.name.into(),
            palette: b.palette(),
            builtin: true,
        })
        .collect();
    entries.extend(
        prefs
            .themes
            .iter()
            .filter(|(_, t)| t.mode == variant)
            .map(|(id, t)| ThemeEntry {
                id: id.clone(),
                name: t.name.clone(),
                palette: Palette::custom(t),
                builtin: false,
            }),
    );
    entries
}
pub(crate) fn terminal_palette(theme: Theme, prefs: &Preferences) -> Palette {
    let variant = variant_of(theme);
    let id = selected_theme_id(prefs, variant);
    theme_entries(prefs, variant)
        .into_iter()
        .find(|entry| entry.id == id)
        .map(|entry| entry.palette)
        .unwrap_or_else(|| {
            let fallback = match variant {
                ThemeVariant::Light => &LIGHT_PALETTES[0],
                ThemeVariant::Dark => &DARK_PALETTES[0],
            };
            fallback.palette()
        })
}

/// Colour conversion used by the theme editor.
pub(crate) fn rgb_to_hsl(color: u32) -> (f32, f32, f32) {
    let r = ((color >> 16) & 0xff) as f32 / 255.;
    let g = ((color >> 8) & 0xff) as f32 / 255.;
    let b = (color & 0xff) as f32 / 255.;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.;
    let d = max - min;
    if d < 1e-6 {
        return (0., 0., l);
    }
    let s = d / (1. - (2. * l - 1.).abs());
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.)
    } else if max == g {
        (b - r) / d + 2.
    } else {
        (r - g) / d + 4.
    } * 60.;
    (h, s.clamp(0., 1.), l)
}

pub(crate) fn hsl_to_rgb(h: f32, s: f32, l: f32) -> u32 {
    let (s, l) = (s.clamp(0., 1.), l.clamp(0., 1.));
    let c = (1. - (2. * l - 1.).abs()) * s;
    let h6 = (h.rem_euclid(360.)) / 60.;
    let x = c * (1. - (h6 % 2. - 1.).abs());
    let (r, g, b) = match h6 as u32 {
        0 => (c, x, 0.),
        1 => (x, c, 0.),
        2 => (0., c, x),
        3 => (0., x, c),
        4 => (x, 0., c),
        _ => (c, 0., x),
    };
    let m = l - c / 2.;
    let to = |v: f32| ((v + m) * 255.).round().clamp(0., 255.) as u32;
    to(r) << 16 | to(g) << 8 | to(b)
}
