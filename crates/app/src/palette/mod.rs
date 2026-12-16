//! The command palette: every command of the window in one searchable list, with the
//! settings that switch on and off shown with their state.
//!
//! This file is the model: which entries there are, what each one does and how a typed query
//! ranks them. The window side (keys, drawing, running a choice) is in `root/palette.rs`.

use crate::*;
use mokkaterm_config::{General, OptionAsAlt, TabNames};

/// What choosing an entry does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Do {
    /// What a global shortcut does.
    Shortcut(GlobalShortcut),
    /// What a key of a TAB, PANE or RESIZE menu does.
    Mode(ModeAction),
    /// Flip a switch of the General page: an index into [`FLAGS`].
    Flag(usize),
    UpdateChecks,
    InstallOnQuit,
    TabNames(TabNames),
    ThemeMode(Theme),
    Option(OptionAsAlt),
    OpenSettings(SettingsPage),
    /// The clipboard, from the menu of a right click; not listed in the palette.
    Copy,
    Paste,
    Quit,
}

/// How an entry shows its state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    None,
    /// A switch: on or off.
    Switch(bool),
    /// One of several choices; shown when it is the current one.
    Choice(bool),
}

#[derive(Clone, Debug)]
pub(crate) struct Entry {
    pub(crate) group: &'static str,
    pub(crate) title: String,
    pub(crate) action: Do,
    /// The keys that do the same, when there are any.
    pub(crate) keys: String,
    pub(crate) state: State,
}

/// A switch of the General page: its title in the catalog, and how to read and set it.
pub(crate) struct Flag {
    pub(crate) title: &'static str,
    pub(crate) get: fn(&General) -> bool,
    pub(crate) set: fn(&mut General, bool),
}

macro_rules! flag {
    ($title:literal, $field:ident) => {
        Flag {
            title: $title,
            get: |g| g.$field,
            set: |g, v| g.$field = v,
        }
    };
}

pub(crate) const FLAGS: &[Flag] = &[
    flag!("general.close_running.title", confirm_close_running),
    flag!("general.close_always.title", confirm_close_always),
    flag!("general.quit_running.title", confirm_quit_running),
    flag!("general.review_paste.title", review_paste),
    flag!(
        "general.review_paste_multiline.title",
        review_paste_multiline_only
    ),
    flag!("general.copy_on_select.title", copy_on_select),
    flag!("general.clipboard_write.title", allow_clipboard_write),
    flag!("general.restore_session.title", restore_session),
    flag!("general.scroll_on_input.title", scroll_on_input),
    flag!("general.bell.title", bell_attention),
    flag!("general.new_tab_after.title", new_tab_after_current),
    flag!("general.inherit_directory.title", inherit_directory),
    flag!("general.long_commands.title", mark_long_commands),
    flag!("general.notifications.title", agent_notifications),
    flag!("general.notify_tab.title", notify_tab),
    flag!("general.notify_dock.title", notify_dock),
    flag!("general.notify_system.title", notify_system),
];

/// The key of the group a shortcut belongs to, as the settings list them.
fn group_name(group: &str) -> &'static str {
    match group {
        mokkaterm_config::shortcuts::GROUP_TAB => t("group.tab"),
        mokkaterm_config::shortcuts::GROUP_PANE => t("group.pane"),
        mokkaterm_config::shortcuts::GROUP_SEARCH => t("group.search"),
        mokkaterm_config::shortcuts::GROUP_SHELL => t("group.shell"),
        mokkaterm_config::shortcuts::GROUP_MODE => t("group.mode"),
        _ => t("palette.group.view"),
    }
}

/// Every entry, in the order they are listed when nothing is typed: the commands of the
/// tabs, the panes and the view first, then the settings.
pub(crate) fn entries(preferences: &Preferences, bindings: &Bindings) -> Vec<Entry> {
    use Direction::{Down, Left, Right, Up};
    let mut list = Vec::new();
    let mut add = |group: &'static str, title: String, action: Do, keys: String, state: State| {
        list.push(Entry {
            group,
            title,
            action,
            keys,
            state,
        });
    };
    let tab = t("palette.group.tab");
    let pane = t("palette.group.pane");
    let resize = t("palette.group.resize");
    for (shortcut, id, group) in GlobalShortcut::catalog() {
        if shortcut == GlobalShortcut::CommandPalette {
            continue;
        }
        add(
            group_name(group),
            t(&format!("action.{id}")).to_owned(),
            Do::Shortcut(shortcut),
            bindings.label(shortcut),
            State::None,
        );
    }
    let menu = |action: ModeAction| Do::Mode(action);
    for (group, title, action) in [
        (tab, t("palette.reset_tab_name"), ModeAction::ResetTabName),
        (pane, t("palette.new_pane"), ModeAction::NewPane),
        (pane, t("palette.rename_pane"), ModeAction::RenamePane),
        (
            pane,
            t("palette.reset_pane_name"),
            ModeAction::ResetPaneName,
        ),
        (pane, t("palette.focus_left"), ModeAction::Focus(Left)),
        (pane, t("palette.focus_right"), ModeAction::Focus(Right)),
        (pane, t("palette.focus_up"), ModeAction::Focus(Up)),
        (pane, t("palette.focus_down"), ModeAction::Focus(Down)),
        (pane, t("palette.move_left"), ModeAction::Move(Left)),
        (pane, t("palette.move_right"), ModeAction::Move(Right)),
        (pane, t("palette.move_up"), ModeAction::Move(Up)),
        (pane, t("palette.move_down"), ModeAction::Move(Down)),
        (
            resize,
            t("palette.grow_left"),
            ModeAction::Resize(Left, true),
        ),
        (
            resize,
            t("palette.grow_right"),
            ModeAction::Resize(Right, true),
        ),
        (resize, t("palette.grow_up"), ModeAction::Resize(Up, true)),
        (
            resize,
            t("palette.grow_down"),
            ModeAction::Resize(Down, true),
        ),
        (
            resize,
            t("palette.shrink_left"),
            ModeAction::Resize(Left, false),
        ),
        (
            resize,
            t("palette.shrink_right"),
            ModeAction::Resize(Right, false),
        ),
        (
            resize,
            t("palette.shrink_up"),
            ModeAction::Resize(Up, false),
        ),
        (
            resize,
            t("palette.shrink_down"),
            ModeAction::Resize(Down, false),
        ),
    ] {
        add(
            group,
            title.to_owned(),
            menu(action),
            String::new(),
            State::None,
        );
    }

    let settings = t("palette.group.settings");
    let general = &preferences.general;
    for (index, flag) in FLAGS.iter().enumerate() {
        add(
            settings,
            t(flag.title).to_owned(),
            Do::Flag(index),
            String::new(),
            State::Switch((flag.get)(general)),
        );
    }
    add(
        settings,
        t("general.updates.title").to_owned(),
        Do::UpdateChecks,
        String::new(),
        State::Switch(preferences.updates.check),
    );
    add(
        settings,
        t("general.install_on_quit.title").to_owned(),
        Do::InstallOnQuit,
        String::new(),
        State::Switch(preferences.updates.install_on_quit),
    );
    for (title, names) in [
        (t("palette.tab_names.directory"), TabNames::Directory),
        (t("palette.tab_names.title"), TabNames::Title),
        (t("palette.tab_names.number"), TabNames::Number),
    ] {
        add(
            settings,
            title.to_owned(),
            Do::TabNames(names),
            String::new(),
            State::Choice(general.tab_names == names),
        );
    }
    for (title, option) in [
        (t("palette.option.auto"), OptionAsAlt::Auto),
        (t("palette.option.always"), OptionAsAlt::Always),
        (t("palette.option.never"), OptionAsAlt::Never),
    ] {
        add(
            settings,
            title.to_owned(),
            Do::Option(option),
            String::new(),
            State::Choice(preferences.terminal.option_as_alt == option),
        );
    }
    let look = t("palette.group.appearance");
    for (title, theme) in [
        (t("palette.theme.system"), Theme::System),
        (t("palette.theme.light"), Theme::Light),
        (t("palette.theme.dark"), Theme::Dark),
    ] {
        add(
            look,
            title.to_owned(),
            Do::ThemeMode(theme),
            String::new(),
            State::Choice(preferences.appearance.theme == theme),
        );
    }
    for (title, page) in [
        (t("palette.open.general"), SettingsPage::General),
        (t("palette.open.appearance"), SettingsPage::Appearance),
        (t("palette.open.terminal"), SettingsPage::Terminal),
        (t("palette.open.shortcuts"), SettingsPage::Shortcuts),
        (t("palette.open.about"), SettingsPage::About),
    ] {
        add(
            settings,
            title.to_owned(),
            Do::OpenSettings(page),
            String::new(),
            State::None,
        );
    }
    add(
        t("palette.group.app"),
        t("menu.quit").to_owned(),
        Do::Quit,
        if cfg!(target_os = "macos") {
            "⌘ Q".into()
        } else {
            String::new()
        },
        State::None,
    );
    list
}

/// How well `query` matches `text`: `None` when it does not. Every word of the query must
/// be found, case ignored. A word counts most as a start of a word of the text, then as
/// any piece of it, and last as letters in order (`nt` finds "New tab").
pub(crate) fn score(query: &str, text: &str) -> Option<i32> {
    let text: Vec<char> = text.to_lowercase().chars().collect();
    let boundary = |i: usize| i == 0 || !text[i - 1].is_alphanumeric();
    let mut total = 0;
    for word in query.to_lowercase().split_whitespace() {
        let word: Vec<char> = word.chars().collect();
        let mut best: Option<i32> = None;
        // Contiguous piece.
        for start in 0..text.len().saturating_sub(word.len() - 1) {
            if text[start..start + word.len()] == word[..] {
                let value = if start == 0 {
                    60
                } else if boundary(start) {
                    40
                } else {
                    20
                };
                best = best.max(Some(value));
            }
        }
        // Initials: each letter starts a word of the text or continues the previous
        // letter's word (`nt` finds "New tab", `ntab` too, `cp` "Close pane").
        if best.is_none() {
            let mut last: Option<usize> = None;
            let mut value = 5;
            for letter in &word {
                let next = match last {
                    Some(k) if text.get(k + 1) == Some(letter) => k + 1,
                    _ => (last.map_or(0, |k| k + 1)..text.len())
                        .find(|&i| boundary(i) && text[i] == *letter)?,
                };
                value += 3;
                last = Some(next);
            }
            best = Some(value);
        }
        total += best?;
    }
    // Shorter titles first among equals.
    Some(total * 4 - (text.len() as i32).min(100) / 10)
}

/// The entries that match `query`, best first; all of them in their own order when nothing
/// is typed. The group counts as part of the text, so "pane close" and "close pane" agree.
pub(crate) fn filter(entries: &[Entry], query: &str) -> Vec<usize> {
    if query.trim().is_empty() {
        return (0..entries.len()).collect();
    }
    let mut found: Vec<(usize, i32)> = entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            let text = format!("{} {}", entry.title, entry.group);
            Some((index, score(query, &text)?))
        })
        .collect();
    found.sort_by_key(|(index, score)| (std::cmp::Reverse(*score), *index));
    found.into_iter().map(|(index, _)| index).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<Entry> {
        entries(
            &Preferences::default(),
            &Bindings::new(&Preferences::default()),
        )
    }

    fn titles(entries: &[Entry], found: &[usize]) -> Vec<String> {
        found.iter().map(|i| entries[*i].title.clone()).collect()
    }

    #[test]
    fn every_command_of_the_window_is_listed_once() {
        let list = all();
        for (shortcut, id, _) in GlobalShortcut::catalog() {
            let count = list
                .iter()
                .filter(|entry| entry.action == Do::Shortcut(shortcut))
                .count();
            let expected = usize::from(shortcut != GlobalShortcut::CommandPalette);
            assert_eq!(count, expected, "{id}");
        }
        for action in [
            ModeAction::NewPane,
            ModeAction::Focus(Direction::Left),
            ModeAction::Move(Direction::Down),
            ModeAction::Resize(Direction::Up, true),
            ModeAction::Resize(Direction::Right, false),
            ModeAction::ResetTabName,
            ModeAction::ResetPaneName,
            ModeAction::RenamePane,
        ] {
            assert!(
                list.iter().any(|e| e.action == Do::Mode(action)),
                "{action:?}"
            );
        }
        // No two entries do the same thing, and every one has a title.
        for (i, entry) in list.iter().enumerate() {
            assert!(!entry.title.is_empty() && !entry.group.is_empty());
            assert!(
                list.iter()
                    .skip(i + 1)
                    .all(|other| other.action != entry.action),
                "{:?} is listed twice",
                entry.action
            );
        }
    }

    #[test]
    fn every_switch_of_the_general_page_is_a_switch_here() {
        let list = all();
        assert_eq!(
            list.iter()
                .filter(|e| matches!(e.action, Do::Flag(_)))
                .count(),
            FLAGS.len()
        );
        let mut preferences = Preferences::default();
        preferences.general.copy_on_select = true;
        preferences.general.notify_dock = false;
        let list = entries(&preferences, &Bindings::new(&preferences));
        let state = |title: &str| {
            list.iter()
                .find(|e| e.title == title)
                .map(|e| e.state)
                .unwrap()
        };
        assert_eq!(
            state(t("general.copy_on_select.title")),
            State::Switch(true)
        );
        assert_eq!(state(t("general.notify_dock.title")), State::Switch(false));
        assert_eq!(state(t("general.updates.title")), State::Switch(true));
        // Of the choices only the current one is marked.
        let marked = |names: &[&str]| {
            names
                .iter()
                .filter(|n| state(t(n)) == State::Choice(true))
                .count()
        };
        assert_eq!(
            marked(&[
                "palette.tab_names.directory",
                "palette.tab_names.title",
                "palette.tab_names.number"
            ]),
            1
        );
        assert_eq!(
            marked(&[
                "palette.theme.system",
                "palette.theme.light",
                "palette.theme.dark"
            ]),
            1
        );
    }

    #[test]
    fn flags_read_and_write_the_setting_they_name() {
        let mut general = General::default();
        for flag in FLAGS {
            let before = (flag.get)(&general);
            (flag.set)(&mut general, !before);
            assert_eq!((flag.get)(&general), !before, "{}", flag.title);
            (flag.set)(&mut general, before);
        }
        assert_eq!(general, General::default());
    }

    #[test]
    fn entries_show_the_keys_of_their_shortcut() {
        let list = all();
        let new_tab = list
            .iter()
            .find(|e| e.action == Do::Shortcut(GlobalShortcut::NewTab))
            .unwrap();
        assert_eq!(new_tab.title, "New tab");
        assert_eq!(
            new_tab.keys,
            Bindings::new(&Preferences::default()).label(GlobalShortcut::NewTab)
        );
        assert!(!new_tab.keys.is_empty());
    }

    #[test]
    fn a_query_finds_commands_by_words_in_any_order() {
        let list = all();
        let found = filter(&list, "close pane");
        assert_eq!(titles(&list, &found)[0], "Close pane");
        let found = filter(&list, "pane close");
        assert_eq!(titles(&list, &found)[0], "Close pane");
        let found = filter(&list, "NEW TAB");
        assert_eq!(titles(&list, &found)[0], "New tab");
        assert!(filter(&list, "zzzzqq").is_empty());
    }

    #[test]
    fn letters_in_order_find_a_command_and_starts_of_words_count_most() {
        let list = all();
        let found = filter(&list, "nt");
        assert!(titles(&list, &found).contains(&"New tab".to_owned()));
        // "split" finds both splits, not the whole list.
        let found = filter(&list, "split");
        assert_eq!(found.len(), 2, "{:?}", titles(&list, &found));
        // A word at the start of a title outranks the same letters in the middle.
        assert!(score("tab", "Tab menu").unwrap() > score("tab", "Rename tab").unwrap());
        assert!(score("tab", "Rename tab").unwrap() > score("tab", "Stable").unwrap());
        assert_eq!(score("xyz", "New tab"), None);
    }

    #[test]
    fn an_empty_query_lists_everything_in_order() {
        let list = all();
        assert_eq!(filter(&list, "  "), (0..list.len()).collect::<Vec<_>>());
    }
}
