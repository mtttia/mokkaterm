//! User-interface strings.
//!
//! Every visible string lives in a catalog under `locales/<code>.txt`, one
//! `key = text` per line (`#` starts a comment, blank lines are ignored). Code
//! refers to a string by key with [`t`], or [`tr`] when it has `{name}`
//! placeholders. Only English is available for now; to add a language, create
//! `locales/<code>.txt` with the same keys and register it in [`Locale`].
use std::{
    collections::HashMap,
    sync::{
        OnceLock,
        atomic::{AtomicU8, Ordering},
    },
};

/// A supported interface language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Locale {
    #[default]
    English,
}

/// Language codes accepted in the configuration.
pub const SUPPORTED: &[&str] = &["en"];

impl Locale {
    pub const ALL: &'static [Locale] = &[Locale::English];

    /// The locale for a language code such as `en`; `None` if unsupported.
    pub fn from_code(code: &str) -> Option<Self> {
        match code.trim().to_ascii_lowercase().as_str() {
            "en" => Some(Locale::English),
            _ => None,
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Locale::English => "en",
        }
    }
    fn index(self) -> u8 {
        match self {
            Locale::English => 0,
        }
    }
    fn from_index(_index: u8) -> Self {
        // One language for now: a table lookup once more are added.
        Locale::English
    }
    /// The raw catalog text of this language.
    pub fn catalog_source(self) -> &'static str {
        match self {
            Locale::English => include_str!("../locales/en.txt"),
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

/// Select the language used by [`t`] and [`tr`].
pub fn set_locale(locale: Locale) {
    CURRENT.store(locale.index(), Ordering::Relaxed);
}

pub fn locale() -> Locale {
    Locale::from_index(CURRENT.load(Ordering::Relaxed))
}

/// Parse a catalog into key → text. Later duplicates replace earlier ones.
pub fn parse_catalog(source: &'static str) -> HashMap<&'static str, &'static str> {
    source
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let (key, text) = line.split_once(" = ")?;
            Some((key.trim(), text.trim()))
        })
        .collect()
}

fn catalog(locale: Locale) -> &'static HashMap<&'static str, &'static str> {
    static ENGLISH: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    match locale {
        Locale::English => ENGLISH.get_or_init(|| parse_catalog(Locale::English.catalog_source())),
    }
}

/// Text for `key` in the current language, falling back to English.
/// A missing key is a bug: it asserts in debug builds and shows a marker in release.
pub fn t(key: &str) -> &'static str {
    match catalog(locale())
        .get(key)
        .or_else(|| catalog(Locale::English).get(key))
    {
        Some(text) => text,
        None => {
            debug_assert!(false, "missing translation key: {key}");
            "[missing text]"
        }
    }
}

/// Like [`t`], replacing each `{name}` with the matching value.
pub fn tr(key: &str, args: &[(&str, &str)]) -> String {
    let mut text = t(key).to_owned();
    for (name, value) in args {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}
