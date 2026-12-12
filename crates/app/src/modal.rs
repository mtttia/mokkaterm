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
        (CommandMode::Pane, "n") => Some(ModeAction::NewPane),
        (CommandMode::Pane, "x") => Some(ModeAction::ClosePane),
        (CommandMode::Pane, "c") => Some(ModeAction::RenamePane),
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
