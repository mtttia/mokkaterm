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
