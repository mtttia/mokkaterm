use super::*;

#[test]
fn terminal_palette_changes_affect_rendered_runs() {
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 2,
    })
    .unwrap();
    terminal.advance(b"\x1b]4;1;rgb:12/34/56\x07\x1b[31mX");
    let runs = line_runs(&terminal, 0, 20, 0, 0xffffff, 0x00ff00, false);
    assert!(
        runs.iter()
            .any(|run| run.text == "X" && run.style.foreground == 0x123456)
    );
}
#[test]
fn ghostty_palette_renders_ansi_and_respects_dynamic_overrides() {
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 2,
    })
    .unwrap();
    terminal.advance(b"\x1b[31mred\x1b[38;5;12mblue");
    let runs = line_runs(&terminal, 0, 20, 0x282c34, 0xffffff, 0xffffff, true);
    assert!(
        runs.iter()
            .any(|r| r.text == "red" && r.style.foreground == 0xcc6666)
    );
    assert!(
        runs.iter()
            .any(|r| r.text == "blue" && r.style.foreground == 0x7aa6da)
    );
    terminal.advance(b"\x1b]4;1;rgb:12/34/56\x07");
    let runs = line_runs(&terminal, 0, 20, 0x282c34, 0xffffff, 0xffffff, true);
    assert!(
        runs.iter()
            .any(|r| r.text == "red" && r.style.foreground == 0x123456)
    );
    assert_eq!(
        palette_color(Color::Indexed(200), 0, true),
        color(Color::Indexed(200), 0)
    );
}
#[test]
fn theme_follows_system_and_respects_explicit_choice() {
    assert_eq!(
        resolved_theme(Theme::System, gpui::WindowAppearance::Light),
        Theme::Light
    );
    assert_eq!(
        resolved_theme(Theme::System, gpui::WindowAppearance::VibrantDark),
        Theme::Dark
    );
    assert_eq!(
        resolved_theme(Theme::Dark, gpui::WindowAppearance::Light),
        Theme::Dark
    );
    assert_eq!(
        resolved_theme(Theme::Light, gpui::WindowAppearance::Dark),
        Theme::Light
    );
}
#[test]
fn selected_terminal_palettes_follow_the_resolved_mode() {
    let mut prefs = Preferences::default();
    prefs.appearance.dark_palette = "dusk".into();
    prefs.appearance.light_palette = "paper".into();
    assert_eq!(terminal_palette(Theme::Dark, &prefs).background, 0x252321);
    assert_eq!(terminal_palette(Theme::Light, &prefs).background, 0xfaf6ef);
    assert_eq!(terminal_palette(Theme::Dark, &prefs).cursor, 0xa8c6a0);
}
#[test]
fn mokka_is_the_default_global_theme_and_drives_the_chrome() {
    let prefs = Preferences::default();
    let palette = terminal_palette(Theme::Dark, &prefs);
    assert_eq!(palette, DARK_PALETTES[0].palette());
    assert_eq!(DARK_PALETTES[0].id, "mokka");
    let chrome = palette.chrome();
    assert_eq!(chrome.accent, 0xe39b45);
    assert_eq!(chrome.text, palette.foreground);
    assert_ne!(chrome.bar, chrome.bg);
    // Every theme yields a distinct chrome so a theme change repaints the whole window.
    let dusk = DARK_PALETTES
        .iter()
        .find(|p| p.id == "dusk")
        .unwrap()
        .palette()
        .chrome();
    assert_ne!(dusk.bar, chrome.bar);
    assert_eq!(
        terminal_palette(Theme::Light, &prefs),
        LIGHT_PALETTES[0].palette()
    );
    assert_eq!(LIGHT_PALETTES[0].id, "latte");
    assert_eq!(mix(0x000000, 0xffffff, 0.5), 0x808080);
    assert_eq!(mix(0x102030, 0x102030, 0.7), 0x102030);
}
fn sample_theme(name: &str, mode: ThemeVariant) -> mokkaterm_config::CustomTheme {
    mokkaterm_config::CustomTheme {
        name: name.into(),
        mode,
        background: "#010203".into(),
        foreground: "#fafbfc".into(),
        cursor: "#ff0000".into(),
        window: "#111111".into(),
        bar: "#222222".into(),
        muted: "#777777".into(),
        selected: "#333333".into(),
        accent: "#00ff00".into(),
        border: "#444444".into(),
    }
}
#[test]
fn custom_themes_override_every_colour_and_appear_in_the_lists() {
    let mut prefs = Preferences::default();
    prefs
        .themes
        .insert("mine".into(), sample_theme("Mine", ThemeVariant::Dark));
    prefs.appearance.dark_palette = "mine".into();
    let palette = terminal_palette(Theme::Dark, &prefs);
    assert_eq!(
        palette.fields(),
        [
            0x010203, 0xfafbfc, 0xff0000, 0x111111, 0x222222, 0x777777, 0x333333, 0x00ff00,
            0x444444
        ]
    );
    assert!(!palette.ghostty);
    let chrome = palette.chrome();
    assert_eq!(
        (chrome.bg, chrome.bar, chrome.accent, chrome.border),
        (0x111111, 0x222222, 0x00ff00, 0x444444)
    );
    let dark = theme_entries(&prefs, ThemeVariant::Dark);
    assert_eq!(dark.len(), DARK_PALETTES.len() + 1);
    assert!(dark.last().is_some_and(|e| e.id == "mine" && !e.builtin));
    assert_eq!(
        theme_entries(&prefs, ThemeVariant::Light).len(),
        LIGHT_PALETTES.len()
    );
    // A missing theme falls back to the first built-in one.
    prefs.themes.clear();
    assert_eq!(
        terminal_palette(Theme::Dark, &prefs),
        DARK_PALETTES[0].palette()
    );
}
#[test]
fn hsl_conversion_round_trips_and_handles_extremes() {
    for color in [
        0x000000, 0xffffff, 0xe39b45, 0x1f130d, 0x71d7ce, 0x808080, 0xff0000,
    ] {
        let (h, s, l) = settings::rgb_to_hsl(color);
        let back = settings::hsl_to_rgb(h, s, l);
        for shift in [16, 8, 0] {
            let a = ((color >> shift) & 0xff) as i32;
            let b = ((back >> shift) & 0xff) as i32;
            assert!((a - b).abs() <= 1, "{color:06x} -> {back:06x}");
        }
    }
    assert_eq!(settings::hsl_to_rgb(0., 1., 0.5), 0xff0000);
    assert_eq!(settings::hsl_to_rgb(120., 1., 0.5), 0x00ff00);
    assert_eq!(settings::hsl_to_rgb(240., 1., 0.5), 0x0000ff);
    assert_eq!(settings::hsl_to_rgb(50., 0.4, 0.), 0x000000);
    assert_eq!(settings::hsl_to_rgb(50., 0.4, 1.), 0xffffff);
}
