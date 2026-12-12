use mokkaterm_i18n::{Locale, parse_catalog, t, tr};
use std::{collections::BTreeSet, fs, path::Path};

fn source_files(dir: &Path, out: &mut Vec<String>) {
    for entry in fs::read_dir(dir).expect("readable directory").flatten() {
        let path = entry.path();
        if path.is_dir() {
            // Unit tests live in `tests` modules and may use missing keys on purpose.
            if entry.file_name() != "tests" {
                source_files(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(fs::read_to_string(&path).expect("readable source"));
        }
    }
}

/// All Rust sources of the workspace except this crate.
fn workspace_sources() -> Vec<String> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut out = Vec::new();
    for entry in fs::read_dir(&crates).expect("crates directory").flatten() {
        if entry.file_name() == "i18n" {
            continue;
        }
        source_files(&entry.path().join("src"), &mut out);
    }
    out
}

/// String literals of a source file (no escape handling beyond `\"`).
fn literals(source: &str) -> Vec<String> {
    let bytes = source.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] != b'"' {
                if bytes[j] == b'\\' {
                    j += 1;
                }
                j += 1;
            }
            if j < bytes.len() {
                out.push(source[i + 1..j].to_owned());
            }
            i = j + 1;
        } else {
            i += 1;
        }
    }
    out
}

fn is_key(text: &str) -> bool {
    text.contains('.')
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_')
}

#[test]
fn english_catalog_is_well_formed() {
    let source = Locale::English.catalog_source();
    let parsed = parse_catalog(source);
    let lines = source
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .count();
    assert_eq!(parsed.len(), lines, "duplicate or malformed catalog lines");
    for (key, text) in &parsed {
        assert!(is_key(key), "bad key {key:?}");
        assert!(!text.is_empty(), "empty text for {key}");
    }
}

#[test]
fn every_locale_has_the_same_keys_and_placeholders() {
    let placeholders = |text: &str| -> BTreeSet<String> {
        text.split('{')
            .skip(1)
            .filter_map(|rest| rest.split_once('}').map(|(name, _)| name.to_owned()))
            .collect()
    };
    let english = parse_catalog(Locale::English.catalog_source());
    for locale in Locale::ALL {
        let other = parse_catalog(locale.catalog_source());
        let keys: BTreeSet<_> = other.keys().collect();
        let reference: BTreeSet<_> = english.keys().collect();
        assert_eq!(keys, reference, "{} differs from English", locale.code());
        for (key, text) in &english {
            assert_eq!(placeholders(text), placeholders(other[key]), "{key}");
        }
    }
}

#[test]
fn keys_used_in_code_exist_and_no_key_is_unused() {
    let catalog = parse_catalog(Locale::English.catalog_source());
    let mut used = BTreeSet::new();
    let mut patterns: Vec<(String, String)> = Vec::new();
    for source in workspace_sources() {
        // Tests may exercise missing keys on purpose: ignore everything after `#[cfg(test)]`.
        let body = source.split("#[cfg(test)]").next().unwrap_or_default();
        for literal in literals(body) {
            if is_key(&literal) {
                used.insert(literal);
            } else if let (Some(open), Some(close)) = (literal.find('{'), literal.rfind('}')) {
                // A key built at run time, e.g. `format!("action.{id}")`.
                let (prefix, suffix) = (&literal[..open], &literal[close + 1..]);
                if !prefix.is_empty() && is_key(&format!("{prefix}x{suffix}")) {
                    patterns.push((prefix.to_owned(), suffix.to_owned()));
                }
            }
        }
    }
    let mut missing = Vec::new();
    for source in workspace_sources() {
        let body = source.split("#[cfg(test)]").next().unwrap_or_default();
        for call in ["t(\"", "tr(\""] {
            for part in body.split(call).skip(1) {
                if body.contains(call)
                    && let Some((key, _)) = part.split_once('"')
                    && is_key(key)
                    && !catalog.contains_key(key)
                {
                    missing.push(key.to_owned());
                }
            }
        }
    }
    assert!(
        missing.is_empty(),
        "keys missing from the catalog: {missing:?}"
    );
    let unused: Vec<_> = catalog
        .keys()
        .filter(|key| {
            !used.contains(**key)
                && !patterns
                    .iter()
                    .any(|(prefix, suffix)| key.starts_with(prefix) && key.ends_with(suffix))
        })
        .collect();
    assert!(unused.is_empty(), "catalog keys never used: {unused:?}");
}

#[test]
fn placeholders_are_replaced() {
    assert_eq!(tr("tab.default_name", &[("number", "3")]), "Terminal 3");
    assert_eq!(t("dialog.cancel"), "Cancel");
    assert_eq!(
        tr(
            "shortcuts.error.conflict",
            &[("keys", "⌘ W"), ("action", "Close tab")]
        ),
        "⌘ W is already used by “Close tab”. Change that one first."
    );
}
