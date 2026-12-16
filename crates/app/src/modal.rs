use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CommandMode {
    Normal,
    Tab,
    Pane,
    Resize,
}

/// Which neighbour a tab command acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Left,
    Right,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ModeAction {
    Exit,
    NewTab,
    PreviousTab,
    NextTab,
    MoveTab(Side),
    TabToPane(Side),
    CloseTab,
    RenameTab,
    /// Forget the name given to the tab: it goes back to its default one.
    ResetTabName,
    ResetPaneName,
    NewPane,
    Focus(Direction),
    Move(Direction),
    ClosePane,
    RenamePane,
    PaneToTab,
    Resize(Direction, bool),
    FontIncrease,
    FontDecrease,
}
pub(crate) fn mode_action(mode: CommandMode, key: &gpui::Keystroke) -> Option<ModeAction> {
    if key.modifiers.control || key.modifiers.alt || key.modifiers.platform {
        return None;
    }
    if matches!(key.key.as_str(), "escape" | "enter") {
        return Some(ModeAction::Exit);
    }
    match (mode, key.key.to_ascii_lowercase().as_str()) {
        (CommandMode::Tab, "n") => Some(ModeAction::NewTab),
        (CommandMode::Tab, "left") => Some(ModeAction::PreviousTab),
        (CommandMode::Tab, "right") => Some(ModeAction::NextTab),
        (CommandMode::Tab, "h") => Some(ModeAction::MoveTab(Side::Left)),
        (CommandMode::Tab, "l") => Some(ModeAction::MoveTab(Side::Right)),
        (CommandMode::Tab, "j") => Some(ModeAction::TabToPane(Side::Left)),
        (CommandMode::Tab, "k") => Some(ModeAction::TabToPane(Side::Right)),
        (CommandMode::Tab, "x") => Some(ModeAction::CloseTab),
        (CommandMode::Tab, "r") => Some(ModeAction::RenameTab),
        (CommandMode::Tab, "e") => Some(ModeAction::ResetTabName),
        (CommandMode::Pane, "n") => Some(ModeAction::NewPane),
        (CommandMode::Pane, "x") => Some(ModeAction::ClosePane),
        (CommandMode::Pane, "c") => Some(ModeAction::RenamePane),
        (CommandMode::Pane, "e") => Some(ModeAction::ResetPaneName),
        (CommandMode::Pane, "t") => Some(ModeAction::PaneToTab),
        (CommandMode::Pane, "left") => Some(ModeAction::Move(Direction::Left)),
        (CommandMode::Pane, "right") => Some(ModeAction::Move(Direction::Right)),
        (CommandMode::Pane, "up") => Some(ModeAction::Move(Direction::Up)),
        (CommandMode::Pane, "down") => Some(ModeAction::Move(Direction::Down)),
        (CommandMode::Pane, "h") => Some(ModeAction::Focus(Direction::Left)),
        (CommandMode::Pane, "l") => Some(ModeAction::Focus(Direction::Right)),
        (CommandMode::Pane, "k") => Some(ModeAction::Focus(Direction::Up)),
        (CommandMode::Pane, "j") => Some(ModeAction::Focus(Direction::Down)),
        (CommandMode::Resize, "left") => Some(ModeAction::Resize(Direction::Left, true)),
        (CommandMode::Resize, "right") => Some(ModeAction::Resize(Direction::Right, true)),
        (CommandMode::Resize, "up") => Some(ModeAction::Resize(Direction::Up, true)),
        (CommandMode::Resize, "down") => Some(ModeAction::Resize(Direction::Down, true)),
        (CommandMode::Resize, "h") => Some(ModeAction::Resize(Direction::Left, false)),
        (CommandMode::Resize, "l") => Some(ModeAction::Resize(Direction::Right, false)),
        (CommandMode::Resize, "k") => Some(ModeAction::Resize(Direction::Up, false)),
        (CommandMode::Resize, "j") => Some(ModeAction::Resize(Direction::Down, false)),
        (CommandMode::Resize, "+" | "=" | "plus") => Some(ModeAction::FontIncrease),
        (CommandMode::Resize, "-" | "_" | "minus") => Some(ModeAction::FontDecrease),
        _ => None,
    }
}

pub(crate) fn take_mode_action(
    mode: &mut CommandMode,
    key: &gpui::Keystroke,
) -> Option<ModeAction> {
    let action = mode_action(*mode, key)?;
    // Tab navigation and directional pane/resize operations can be repeated until Escape.
    if !matches!(
        action,
        ModeAction::PreviousTab
            | ModeAction::NextTab
            | ModeAction::MoveTab(_)
            | ModeAction::Move(_)
            | ModeAction::Focus(_)
            | ModeAction::Resize(_, _)
            | ModeAction::FontIncrease
            | ModeAction::FontDecrease
    ) {
        *mode = CommandMode::Normal;
    }
    Some(action)
}

#[derive(Clone, Copy)]
pub(crate) enum StatusAction {
    Mode(CommandMode),
    Key(&'static str),
}

/// A control shown in the status bar: key, label and what a click does.
pub(crate) type StatusControl<'a> = (&'a str, &'a str, Option<StatusAction>);

/// The status-bar hints of a command mode; `labels` are the shortcuts that enter the modes.
pub(crate) fn mode_controls(mode: CommandMode, labels: &[String; 3]) -> Vec<StatusControl<'_>> {
    use StatusAction::{Key, Mode};
    match mode {
        CommandMode::Normal => vec![
            (
                labels[0].as_str(),
                t("status.tab"),
                Some(Mode(CommandMode::Tab)),
            ),
            (
                labels[1].as_str(),
                t("status.panes"),
                Some(Mode(CommandMode::Pane)),
            ),
            (
                labels[2].as_str(),
                t("status.resize"),
                Some(Mode(CommandMode::Resize)),
            ),
        ],
        CommandMode::Tab => vec![
            ("", t("status.mode.tab"), None),
            ("n", t("status.new"), Some(Key("n"))),
            ("", t("status.switch"), None),
            ("←", "", Some(Key("left"))),
            ("→", "", Some(Key("right"))),
            ("", t("status.move_tab"), None),
            ("h←", "", Some(Key("h"))),
            ("l→", "", Some(Key("l"))),
            ("", t("status.tab_to_pane"), None),
            ("j←", "", Some(Key("j"))),
            ("k→", "", Some(Key("k"))),
            ("x", t("status.close"), Some(Key("x"))),
            ("r", t("status.rename"), Some(Key("r"))),
            ("e", t("status.reset_name"), Some(Key("e"))),
            ("Esc / Enter", t("status.exit"), Some(Key("escape"))),
        ],
        CommandMode::Pane => vec![
            ("", t("status.mode.pane"), None),
            ("n", t("status.new"), Some(Key("n"))),
            ("", t("status.move"), None),
            ("←", "", Some(Key("left"))),
            ("↑", "", Some(Key("up"))),
            ("↓", "", Some(Key("down"))),
            ("→", "", Some(Key("right"))),
            ("", t("status.focus"), None),
            ("h←", "", Some(Key("h"))),
            ("j↓", "", Some(Key("j"))),
            ("k↑", "", Some(Key("k"))),
            ("l→", "", Some(Key("l"))),
            ("x", t("status.close"), Some(Key("x"))),
            ("c", t("status.rename"), Some(Key("c"))),
            ("e", t("status.reset_name"), Some(Key("e"))),
            ("t", t("status.to_tab"), Some(Key("t"))),
            ("Esc / Enter", t("status.exit"), Some(Key("escape"))),
        ],
        CommandMode::Resize => vec![
            ("", t("status.mode.resize"), None),
            ("", t("status.grow"), None),
            ("←", "", Some(Key("left"))),
            ("↑", "", Some(Key("up"))),
            ("↓", "", Some(Key("down"))),
            ("→", "", Some(Key("right"))),
            ("", t("status.shrink"), None),
            ("h←", "", Some(Key("h"))),
            ("j↓", "", Some(Key("j"))),
            ("k↑", "", Some(Key("k"))),
            ("l→", "", Some(Key("l"))),
            ("", t("status.font"), None),
            ("+", "", Some(Key("+"))),
            ("-", "", Some(Key("-"))),
            ("Esc / Enter", t("status.exit"), Some(Key("escape"))),
        ],
    }
}
