use super::*;

#[test]
fn every_dynamic_translation_key_exists() {
    // `t` asserts on a missing key in debug builds.
    for spec in mokkaterm_config::shortcuts::ACTIONS {
        assert!(!t(&format!("action.{}", spec.id)).is_empty());
        assert!(!t(&format!("group.{}", spec.group)).is_empty());
    }
    for (id, _, _) in mokkaterm_config::shortcuts::FIXED {
        assert!(!t(&format!("fixed.{id}")).is_empty());
    }
    for field in THEME_FIELDS {
        assert!(!t(&format!("theme_field.{field}")).is_empty());
        assert!(!t(&format!("theme_field.{field}.help")).is_empty());
    }
    assert_eq!(tr("pane.default_name", &[("number", "2")]), "Pane 2");
}
#[test]
fn every_shortcut_action_is_wired_and_defaults_do_not_conflict() {
    use mokkaterm_config::shortcuts::ACTIONS;
    for spec in ACTIONS {
        let action = GlobalShortcut::from_id(spec.id);
        assert!(action.is_some(), "{} is not wired", spec.id);
        assert_eq!(action.map(GlobalShortcut::id), Some(spec.id));
    }
    for mac in [true, false] {
        let bindings = Bindings::for_platform(&Preferences::default(), mac);
        for spec in ACTIONS {
            for chord in spec.defaults(mac) {
                let key = gpui::Keystroke {
                    key: chord.key.clone(),
                    modifiers: gpui::Modifiers {
                        platform: chord.platform,
                        control: chord.control,
                        alt: chord.alt,
                        shift: chord.shift,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                assert_eq!(
                    bindings.lookup(&key),
                    GlobalShortcut::from_id(spec.id),
                    "{} {mac}",
                    spec.id
                );
            }
        }
    }
}
#[test]
fn user_shortcuts_replace_defaults_and_are_captured_from_keystrokes() {
    let mut prefs = Preferences::default();
    prefs
        .shortcuts
        .insert("tab.new".into(), "cmd+shift+n".into());
    let bindings = Bindings::for_platform(&prefs, true);
    let press = |key: &str, platform: bool, shift: bool| gpui::Keystroke {
        key: key.into(),
        modifiers: gpui::Modifiers {
            platform,
            shift,
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(
        bindings.lookup(&press("n", true, true)),
        Some(GlobalShortcut::NewTab)
    );
    // The old default no longer opens a tab.
    assert_eq!(bindings.lookup(&press("t", true, false)), None);
    assert_eq!(bindings.label(GlobalShortcut::NewTab), "⇧ ⌘ N");
    // Shifted symbols match their base key.
    assert_eq!(
        bindings.lookup(&press("}", true, true)),
        Some(GlobalShortcut::NextTab)
    );
    let chord = bindings::chord_from_keystroke(&press("_", true, true)).unwrap();
    assert_eq!(chord.to_config(), "cmd+shift+-");
    assert!(
        bindings::chord_from_keystroke(&press("t", false, false))
            .is_some_and(|c| !c.is_valid_binding())
    );
}
#[test]
fn keyboard_shortcuts_do_not_conflict_with_regular_input() {
    let mut key = gpui::Keystroke {
        key: "t".into(),
        ..Default::default()
    };
    assert_eq!(global_shortcut(&key), None);
    if cfg!(target_os = "macos") {
        key.modifiers.platform = true;
    } else {
        key.modifiers.control = true;
        key.modifiers.shift = true;
    }
    assert_eq!(global_shortcut(&key), Some(GlobalShortcut::NewTab));
    key.key = "w".into();
    assert_eq!(global_shortcut(&key), Some(GlobalShortcut::CloseTab));
    key.key = ",".into();
    assert_eq!(global_shortcut(&key), Some(GlobalShortcut::Settings));
    key.modifiers = Default::default();
    key.modifiers.control = true;
    key.key = "tab".into();
    assert_eq!(global_shortcut(&key), Some(GlobalShortcut::NextTab));
    key.modifiers.shift = true;
    assert_eq!(global_shortcut(&key), Some(GlobalShortcut::PreviousTab));
}

#[test]
fn pane_commands_are_the_shortcuts_hidden_by_the_settings() {
    assert!(GlobalShortcut::SplitHorizontal.is_pane_command());
    assert!(GlobalShortcut::PaneToNewTab.is_pane_command());
    assert!(!GlobalShortcut::NewTab.is_pane_command());
    assert!(!GlobalShortcut::Settings.is_pane_command());
}
