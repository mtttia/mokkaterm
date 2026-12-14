use super::*;

#[test]
fn only_web_and_mail_addresses_are_followed() {
    for uri in [
        "https://example.com/a?b=c#d",
        "HTTP://EXAMPLE.COM",
        "mailto:me@example.com",
    ] {
        assert_eq!(followable_uri(uri), Some(uri), "{uri}");
    }
    for uri in [
        "file:///etc/passwd",
        "file://host/Applications/Some.app",
        "javascript:alert(1)",
        "ssh://host",
        "x-apple.systempreferences:com.apple.preference",
        "vscode://file/etc/hosts",
        "https:",
        "no scheme at all",
        "",
    ] {
        assert_eq!(followable_uri(uri), None, "{uri}");
    }
}

#[test]
fn addresses_with_control_characters_or_spaces_or_excess_length_are_refused() {
    assert_eq!(followable_uri("https://example.com/\u{7}"), None);
    assert_eq!(followable_uri("https://example.com/a\nb"), None);
    assert_eq!(followable_uri("https://example.com/a b"), None);
    let long = format!("https://example.com/{}", "a".repeat(5000));
    assert_eq!(followable_uri(&long), None);
}

#[test]
fn the_link_modifier_is_command_on_macos_and_control_elsewhere() {
    let none = gpui::Modifiers::default();
    assert!(!link_modifier(none));
    let command = gpui::Modifiers {
        platform: true,
        ..none
    };
    let control = gpui::Modifiers {
        control: true,
        ..none
    };
    assert_eq!(link_modifier(command), cfg!(target_os = "macos"));
    assert_eq!(link_modifier(control), !cfg!(target_os = "macos"));
}

#[test]
fn hovering_a_link_underlines_exactly_its_cells() {
    let mut terminal = Terminal::new(Size {
        columns: 30,
        lines: 3,
    })
    .unwrap();
    terminal.advance(b"go https://example.com now");
    let link = terminal.link_at(Point::new(Line(0), Column(8))).unwrap();
    terminal.set_link_highlight(Some((link.start, link.end)));
    let underlined: String = line_runs(&terminal, 0, 30, 0, 0xffffff, 0x00ff00, false)
        .into_iter()
        .filter(|run| run.style.underline)
        .map(|run| run.text)
        .collect();
    assert_eq!(underlined, "https://example.com");
}
