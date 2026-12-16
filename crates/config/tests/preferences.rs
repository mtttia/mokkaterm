use mokkaterm_config::{Preferences, Theme};

#[test]
fn defaults_and_partial_config_are_valid() -> anyhow::Result<()> {
    let prefs = Preferences::parse("[appearance]\ntheme = 'light'\nfont_size = 16.0\n")?;
    assert_eq!(prefs.appearance.theme, Theme::Light);
    assert_eq!(prefs.terminal.scrollback, 10_000);
    Ok(())
}

#[test]
fn invalid_and_future_versions_are_rejected() {
    for config in [
        "version = 2",
        "[appearance]\nfont_size = 0",
        "[terminal]\nscrollback = 10001",
        "[shell]\nprogram = ''",
        "unknown = true",
        "[bad",
    ] {
        assert!(Preferences::parse(config).is_err(), "{config}");
    }
}

#[test]
fn missing_file_uses_defaults_and_atomic_round_trip() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("prefs/config.toml");
    assert_eq!(Preferences::load(&path)?, Preferences::default());
    assert!(!path.exists());
    let mut prefs = Preferences::default();
    prefs.appearance.theme = Theme::Light;
    prefs.save(&path)?;
    assert_eq!(Preferences::load(&path)?, prefs);
    prefs.appearance.font_size = 0.0;
    assert!(prefs.save(&path).is_err());
    assert_eq!(Preferences::load(&path)?.appearance.theme, Theme::Light);
    Ok(())
}

#[test]
fn shell_arguments_and_environment_are_validated() -> anyhow::Result<()> {
    let prefs = Preferences::parse(
        "[shell]\nprogram = '/bin/sh'\nargs = ['-i']\ndirectory = '/tmp'\n[shell.env]\nEXAMPLE = 'value'\n",
    )?;
    assert_eq!(prefs.shell.args, ["-i"]);
    assert_eq!(
        prefs.shell.env.get("EXAMPLE").map(String::as_str),
        Some("value")
    );
    assert!(Preferences::parse("[shell]\nargs = ['-i']").is_err());
    assert!(Preferences::parse("[shell.env]\nTERM = 'xterm'").is_err());
    Ok(())
}

#[test]
fn named_profile_can_be_selected_and_invalid_reference_fails() -> anyhow::Result<()> {
    let prefs = Preferences::parse(
        "default_profile = 'work'\n[profiles.work]\nprogram = '/bin/sh'\nargs = ['-i']\n",
    )?;
    assert_eq!(
        prefs.selected_shell().program.as_deref(),
        Some(std::path::Path::new("/bin/sh"))
    );
    assert!(Preferences::parse("default_profile = 'missing'").is_err());
    Ok(())
}

#[test]
fn mokka_dark_theme_is_default_and_theme_choice_round_trips() -> anyhow::Result<()> {
    let defaults = Preferences::default();
    assert_eq!(defaults.appearance.theme, Theme::Dark);
    assert_eq!(defaults.appearance.dark_palette, "mokka");
    assert_eq!(defaults.appearance.light_palette, "latte");
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("config.toml");
    for theme in [Theme::Light, Theme::Dark, Theme::System] {
        let mut prefs = Preferences::default();
        prefs.appearance.theme = theme;
        prefs.save(&path)?;
        assert_eq!(Preferences::load(&path)?.appearance.theme, theme);
    }
    Ok(())
}

#[test]
fn light_and_dark_palettes_are_independent_and_validated() -> anyhow::Result<()> {
    let prefs =
        Preferences::parse("[appearance]\ndark_palette = 'dusk'\nlight_palette = 'paper'\n")?;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("config.toml");
    prefs.save(&path)?;
    assert_eq!(Preferences::load(&path)?.appearance, prefs.appearance);
    assert!(Preferences::parse("[appearance]\ndark_palette = 'paper'").is_err());
    assert!(Preferences::parse("[appearance]\nlight_palette = 'unknown'").is_err());
    Ok(())
}

#[test]
fn ghostty_is_a_valid_dark_palette() -> anyhow::Result<()> {
    let prefs = Preferences::parse("[appearance]\ndark_palette = 'ghostty'\n")?;
    assert_eq!(prefs.appearance.dark_palette, "ghostty");
    assert!(Preferences::parse("[appearance]\nlight_palette = 'ghostty'\n").is_err());
    Ok(())
}

#[test]
fn background_opacity_defaults_validates_and_round_trips() -> anyhow::Result<()> {
    assert_eq!(Preferences::parse("")?.appearance.background_opacity, 0.92);
    for value in [0.5, 0.78, 1.0] {
        let input = format!("[appearance]\nbackground_opacity = {value}");
        let prefs = Preferences::parse(&input)?;
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("config.toml");
        prefs.save(&path)?;
        assert_eq!(
            Preferences::load(&path)?.appearance.background_opacity,
            value
        );
    }
    for value in ["0.49", "1.01", "nan"] {
        assert!(
            Preferences::parse(&format!("[appearance]\nbackground_opacity = {value}")).is_err()
        );
    }
    Ok(())
}

#[test]
fn custom_themes_round_trip_and_are_selectable() -> anyhow::Result<()> {
    use mokkaterm_config::{CustomTheme, ThemeVariant};
    let mut prefs = Preferences::default();
    prefs.themes.insert(
        "my-theme".into(),
        CustomTheme {
            name: "My theme".into(),
            mode: ThemeVariant::Dark,
            background: "#101010".into(),
            foreground: "#eeeeee".into(),
            cursor: "#ff8800".into(),
            window: "#141414".into(),
            bar: "#1c1c1c".into(),
            muted: "#888888".into(),
            selected: "#332211".into(),
            accent: "#ff8800".into(),
            border: "#2a2a2a".into(),
        },
    );
    prefs.appearance.dark_palette = "my-theme".into();
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("config.toml");
    prefs.save(&path)?;
    assert_eq!(Preferences::load(&path)?, prefs);
    // A dark theme cannot be used as the preferred light theme.
    prefs.appearance.light_palette = "my-theme".into();
    assert!(prefs.validate().is_err());
    Ok(())
}

#[test]
fn custom_theme_validation_rejects_bad_data() {
    let theme = |extra: &str| {
        format!(
            "[themes.mine]\nname = 'Mine'\nmode = 'dark'\nbackground = '#000000'\nforeground = '#ffffff'\n\
             cursor = '#ffffff'\nwindow = '#000000'\nbar = '#111111'\nmuted = '#888888'\n\
             selected = '#222222'\naccent = '#ff0000'\nborder = '#333333'\n{extra}"
        )
    };
    assert!(Preferences::parse(&theme("")).is_ok());
    assert!(Preferences::parse(&theme("").replace("#ff0000", "red")).is_err());
    assert!(Preferences::parse(&theme("").replace("name = 'Mine'", "name = ''")).is_err());
    assert!(Preferences::parse(&theme("").replace("themes.mine", "themes.mokka")).is_err());
    assert!(Preferences::parse(&theme("").replace("themes.mine", "themes.Bad_Id")).is_err());
    assert!(Preferences::parse(&format!("{}\n[appearance]\ndark_palette = 'mine'", "")).is_err());
}

#[test]
fn theme_ids_are_derived_from_names() {
    use mokkaterm_config::theme_id;
    assert_eq!(
        theme_id("My  Cool Theme!").as_deref(),
        Some("my-cool-theme")
    );
    assert_eq!(theme_id("  ").as_deref(), None);
    assert_eq!(theme_id("Caffè").as_deref(), Some("caff"));
}

#[test]
fn shortcut_chords_parse_format_and_validate() -> anyhow::Result<()> {
    use mokkaterm_config::shortcuts::{ACTIONS, Chord};
    for spec in ACTIONS {
        for mac in [true, false] {
            let defaults = spec.defaults(mac);
            assert!(!defaults.is_empty(), "{} has no default", spec.id);
            for chord in defaults {
                assert!(chord.is_valid_binding(), "{}", spec.id);
                assert_eq!(Chord::parse(&chord.to_config())?, chord);
            }
        }
    }
    let chord = Chord::parse("Cmd + Shift + ]")?;
    assert!(chord.platform && chord.shift && chord.key == "]");
    assert!(chord.matches(true, false, false, true, "}"));
    // Shifted symbols are stored as their base key: `+` is `=` with Shift.
    assert_eq!(Chord::parse("ctrl+plus")?.to_config(), "ctrl+=");
    assert_eq!(chord.display(true), "⇧ ⌘ ]");
    assert!(Chord::parse("cmd+").is_err());
    assert!(Chord::parse("hyper+t").is_err());
    assert!(!Chord::parse("shift+t")?.is_valid_binding());
    Ok(())
}

#[test]
fn shortcut_overrides_are_validated() {
    assert!(Preferences::parse("[shortcuts]\n'tab.new' = 'cmd+shift+n'\n").is_ok());
    assert!(Preferences::parse("[shortcuts]\n'unknown.action' = 'cmd+n'\n").is_err());
    assert!(Preferences::parse("[shortcuts]\n'tab.new' = 'n'\n").is_err());
    assert!(Preferences::parse("[shortcuts]\n'tab.new' = 'cmd+bogus+n'\n").is_err());
    // Two actions on the same chord.
    assert!(
        Preferences::parse("[shortcuts]\n'tab.new' = 'cmd+j'\n'tab.close' = 'cmd+j'\n").is_err()
    );
}

#[test]
fn shortcut_overrides_round_trip_through_the_file() -> anyhow::Result<()> {
    let mut prefs = Preferences::default();
    prefs
        .shortcuts
        .insert("tab.new".into(), "cmd+shift+n".into());
    prefs
        .shortcuts
        .insert("font.increase".into(), "ctrl+alt+=".into());
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("config.toml");
    prefs.save(&path)?;
    let text = std::fs::read_to_string(&path)?;
    assert!(text.contains("[shortcuts]"), "{text}");
    assert_eq!(Preferences::load(&path)?, prefs);
    Ok(())
}

#[test]
fn interface_language_defaults_to_english_and_rejects_unsupported_codes() {
    assert_eq!(Preferences::default().appearance.language, "en");
    assert!(Preferences::parse("[appearance]\nlanguage = 'en'\n").is_ok());
    assert!(Preferences::parse("[appearance]\nlanguage = 'it'\n").is_err());
}

#[test]
fn update_checks_are_on_by_default_and_only_saved_when_changed() -> anyhow::Result<()> {
    assert!(Preferences::default().updates.check);
    // Default settings keep the file free of `[updates]`: older versions reject unknown sections.
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("config.toml");
    Preferences::default().save(&path)?;
    assert!(!std::fs::read_to_string(&path)?.contains("updates"));
    let mut prefs = Preferences::default();
    prefs.updates.check = false;
    prefs.save(&path)?;
    assert!(std::fs::read_to_string(&path)?.contains("[updates]"));
    assert!(!Preferences::load(&path)?.updates.check);
    assert!(
        Preferences::parse("[updates]\ncheck = true\n")?
            .updates
            .check
    );
    assert!(Preferences::parse("[updates]\nchannel = 'beta'\n").is_err());
    assert!(Preferences::default().updates.install_on_quit);
    let manual = Preferences::parse("[updates]\ninstall_on_quit = false\n")?;
    assert!(manual.updates.check && !manual.updates.install_on_quit);
    Ok(())
}

#[test]
fn general_flags_default_round_trip_and_stay_out_of_default_files() -> anyhow::Result<()> {
    use mokkaterm_config::General;
    let defaults = Preferences::default();
    assert_eq!(defaults.general, General::default());
    assert!(defaults.general.review_paste);
    assert!(!defaults.general.review_paste_multiline_only);
    assert!(defaults.general.confirm_close_running);
    assert!(!defaults.general.confirm_close_always);
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("config.toml");
    defaults.save(&path)?;
    assert!(!std::fs::read_to_string(&path)?.contains("[general]"));
    let prefs = Preferences::parse(
        "[general]\nreview_paste = false\nconfirm_close_always = true\ncopy_on_select = true\nnew_tab_after_current = true\n",
    )?;
    assert!(!prefs.general.review_paste);
    assert!(prefs.general.confirm_close_always && prefs.general.copy_on_select);
    assert!(
        prefs.general.confirm_close_running,
        "unset flags keep their default"
    );
    prefs.save(&path)?;
    assert_eq!(Preferences::load(&path)?, prefs);
    assert!(Preferences::parse("[general]\nunknown = true").is_err());
    Ok(())
}

#[test]
fn shell_integration_flags_default_on_and_the_long_command_time_is_checked() -> anyhow::Result<()> {
    let defaults = Preferences::default();
    assert!(defaults.general.inherit_directory);
    assert!(defaults.general.mark_long_commands);
    assert_eq!(defaults.general.long_command_seconds, 10);
    let prefs = Preferences::parse(
        "[general]\ninherit_directory = false\nmark_long_commands = false\nlong_command_seconds = 30\n",
    )?;
    assert!(!prefs.general.inherit_directory && !prefs.general.mark_long_commands);
    assert_eq!(prefs.general.long_command_seconds, 30);
    assert!(Preferences::parse("[general]\nlong_command_seconds = 0").is_err());
    assert!(Preferences::parse("[general]\nlong_command_seconds = 86401").is_err());
    Ok(())
}

#[test]
fn paste_review_can_be_limited_to_multiline_text() -> anyhow::Result<()> {
    use mokkaterm_config::General;
    let always = General::default();
    assert!(always.reviews_paste("ls -la"));
    assert!(always.reviews_paste("a\nb"));
    let multiline = General {
        review_paste_multiline_only: true,
        ..General::default()
    };
    assert!(!multiline.reviews_paste("ls -la"));
    assert!(multiline.reviews_paste("a\nb"));
    assert!(
        multiline.reviews_paste("rm -rf build\n"),
        "a trailing break runs the line"
    );
    let off = General {
        review_paste: false,
        review_paste_multiline_only: true,
        ..General::default()
    };
    assert!(
        !off.reviews_paste("a\nb"),
        "the nested option needs review on"
    );
    let prefs = Preferences::parse("[general]\nreview_paste_multiline_only = true\n")?;
    assert!(prefs.general.review_paste && prefs.general.review_paste_multiline_only);
    Ok(())
}

#[test]
fn close_and_quit_confirmation_follow_the_flags() {
    use mokkaterm_config::General;
    let mut general = General::default();
    // Default: ask only when a process runs or cannot be inspected.
    assert!(general.confirms_close(Some(true)));
    assert!(general.confirms_close(None));
    assert!(!general.confirms_close(Some(false)));
    // The child flag asks every time.
    general.confirm_close_always = true;
    assert!(general.confirms_close(Some(false)));
    // The child does nothing once its parent is off.
    general.confirm_close_running = false;
    assert!(!general.confirms_close(Some(true)));
    assert!(!general.confirms_close(Some(false)));
    let mut general = General::default();
    assert!(general.confirms_quit(Some(true)) && general.confirms_quit(None));
    assert!(!general.confirms_quit(Some(false)));
    general.confirm_quit_running = false;
    assert!(!general.confirms_quit(Some(true)));
}

#[test]
fn tab_names_default_to_the_directory_and_round_trip() -> anyhow::Result<()> {
    use mokkaterm_config::TabNames;
    assert_eq!(
        Preferences::default().general.tab_names,
        TabNames::Directory
    );
    let prefs = Preferences::parse("[general]\ntab_names = \"title\"\n")?;
    assert_eq!(prefs.general.tab_names, TabNames::Title);
    let path =
        std::env::temp_dir().join(format!("mokkaterm-tab-names-{}.toml", std::process::id()));
    prefs.save(&path)?;
    assert_eq!(Preferences::load(&path)?.general.tab_names, TabNames::Title);
    let _ = std::fs::remove_file(&path);
    Ok(())
}

#[test]
fn a_corrupt_file_is_put_aside_and_the_defaults_come_back() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("config.toml");
    // Nothing to put aside.
    assert_eq!(Preferences::reset_file(&path)?, None);
    for (round, broken) in ["[appearance\nfont_size =", "version = 99\n"]
        .into_iter()
        .enumerate()
    {
        std::fs::write(&path, broken)?;
        assert!(Preferences::load(&path).is_err());
        let aside = Preferences::reset_file(&path)?.expect("the file was moved");
        // The old text is kept, under a name that never overwrites an earlier copy.
        assert_eq!(std::fs::read_to_string(&aside)?, broken);
        assert!(
            aside
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("config.toml.broken")),
            "{aside:?}"
        );
        assert!(!path.exists(), "round {round}");
        assert_eq!(Preferences::load(&path)?, Preferences::default());
    }
    Ok(())
}

#[test]
fn option_as_alt_and_notification_flags_round_trip() -> anyhow::Result<()> {
    use mokkaterm_config::OptionAsAlt;
    let defaults = Preferences::default();
    assert_eq!(defaults.terminal.option_as_alt, OptionAsAlt::Auto);
    assert!(defaults.general.agent_notifications);
    assert!(defaults.general.notify_dock && defaults.general.notify_system);
    assert!(defaults.general.notify_tab);
    // The default is not written, so older versions still read the file.
    assert!(!toml::to_string_pretty(&defaults)?.contains("option_as_alt"));
    let prefs = Preferences::parse(
        "[terminal]\noption_as_alt = \"never\"\n[general]\nagent_notifications = false\nnotify_dock = false\n",
    )?;
    assert_eq!(prefs.terminal.option_as_alt, OptionAsAlt::Never);
    assert!(!prefs.general.agent_notifications && !prefs.general.notify_dock);
    assert!(Preferences::parse("[terminal]\noption_as_alt = \"left\"\n").is_err());
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("config.toml");
    prefs.save(&path)?;
    assert_eq!(Preferences::load(&path)?, prefs);
    Ok(())
}

#[test]
fn keys_of_the_newer_actions_give_way_to_a_shortcut_already_using_them() -> anyhow::Result<()> {
    use mokkaterm_config::shortcuts::{Chord, conflict, effective};
    let mac = cfg!(target_os = "macos");
    for (id, keys) in [
        ("terminal.clear", if mac { "cmd+k" } else { "ctrl+shift+k" }),
        (
            "tab.reopen",
            if mac {
                "cmd+shift+t"
            } else {
                "ctrl+alt+shift+t"
            },
        ),
    ] {
        // A file that already gave these keys to another action stays valid.
        let preferences = Preferences::parse(&format!("[shortcuts]\n'mode.tab' = '{keys}'\n"))?;
        let bindings = effective(&preferences.shortcuts, mac);
        let of = |wanted: &str| {
            bindings
                .iter()
                .find(|(spec, _)| spec.id == wanted)
                .map(|(_, chords)| chords.clone())
                .unwrap_or_default()
        };
        assert_eq!(of("mode.tab"), [Chord::parse(keys)?]);
        assert!(of(id).is_empty(), "{id}");
        // With the keys free, the settings still refuse to give them away twice.
        let taken = conflict(&Default::default(), mac, "mode.tab", &Chord::parse(keys)?);
        assert_eq!(taken.map(|spec| spec.id), Some(id));
    }
    Ok(())
}

#[test]
fn restoring_the_session_is_on_unless_turned_off() -> anyhow::Result<()> {
    assert!(Preferences::default().general.restore_session);
    let mut prefs = Preferences::parse("[general]\ncopy_on_select = true\n")?;
    assert!(prefs.general.restore_session);
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("config.toml");
    prefs.save(&path)?;
    assert!(!std::fs::read_to_string(&path)?.contains("restore_session"));
    prefs.general.restore_session = false;
    prefs.save(&path)?;
    assert!(!Preferences::load(&path)?.general.restore_session);
    Ok(())
}
