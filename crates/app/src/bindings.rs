//! Global shortcuts: the actions the window handles itself, and the bindings
//! (defaults plus user overrides) that trigger them.
use mokkaterm_config::{
    Preferences,
    shortcuts::{self, Chord},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlobalShortcut {
    NewTab,
    CloseTab,
    ReopenTab,
    NextTab,
    PreviousTab,
    Settings,
    SplitHorizontal,
    SplitVertical,
    ClosePane,
    NextPane,
    PreviousPane,
    MovePaneNext,
    MovePanePrevious,
    GrowPane,
    ShrinkPane,
    RenameTab,
    MoveTabLeft,
    MoveTabRight,
    TabToPaneLeft,
    TabToPaneRight,
    TogglePaneMaximize,
    PaneToNewTab,
    ModeTab,
    ModePane,
    ModeResize,
    FontIncrease,
    FontDecrease,
    Find,
    PromptPrevious,
    PromptNext,
    SelectOutput,
    CommandPalette,
    ClearTerminal,
}

/// Every action with its configuration id.
const IDS: [(GlobalShortcut, &str); 33] = [
    (GlobalShortcut::NewTab, "tab.new"),
    (GlobalShortcut::CloseTab, "tab.close"),
    (GlobalShortcut::ReopenTab, "tab.reopen"),
    (GlobalShortcut::RenameTab, "tab.rename"),
    (GlobalShortcut::NextTab, "tab.next"),
    (GlobalShortcut::PreviousTab, "tab.previous"),
    (GlobalShortcut::MoveTabLeft, "tab.move_left"),
    (GlobalShortcut::MoveTabRight, "tab.move_right"),
    (GlobalShortcut::TabToPaneLeft, "tab.to_pane_left"),
    (GlobalShortcut::TabToPaneRight, "tab.to_pane_right"),
    (GlobalShortcut::SplitHorizontal, "pane.split_horizontal"),
    (GlobalShortcut::SplitVertical, "pane.split_vertical"),
    (GlobalShortcut::ClosePane, "pane.close"),
    (GlobalShortcut::TogglePaneMaximize, "pane.maximize"),
    (GlobalShortcut::PaneToNewTab, "pane.to_new_tab"),
    (GlobalShortcut::NextPane, "pane.next"),
    (GlobalShortcut::PreviousPane, "pane.previous"),
    (GlobalShortcut::MovePaneNext, "pane.move_next"),
    (GlobalShortcut::MovePanePrevious, "pane.move_previous"),
    (GlobalShortcut::GrowPane, "pane.grow"),
    (GlobalShortcut::ShrinkPane, "pane.shrink"),
    (GlobalShortcut::ModeTab, "mode.tab"),
    (GlobalShortcut::ModePane, "mode.pane"),
    (GlobalShortcut::ModeResize, "mode.resize"),
    (GlobalShortcut::FontIncrease, "font.increase"),
    (GlobalShortcut::FontDecrease, "font.decrease"),
    (GlobalShortcut::Find, "search.find"),
    (GlobalShortcut::ClearTerminal, "terminal.clear"),
    (GlobalShortcut::PromptPrevious, "prompt.previous"),
    (GlobalShortcut::PromptNext, "prompt.next"),
    (GlobalShortcut::SelectOutput, "output.select"),
    (GlobalShortcut::Settings, "settings"),
    (GlobalShortcut::CommandPalette, "palette.open"),
];

impl GlobalShortcut {
    /// Shortcuts that act on the panes of the active tab, which are hidden while the
    /// settings are open.
    pub fn is_pane_command(self) -> bool {
        matches!(
            self,
            Self::SplitHorizontal
                | Self::SplitVertical
                | Self::ClosePane
                | Self::NextPane
                | Self::PreviousPane
                | Self::MovePaneNext
                | Self::MovePanePrevious
                | Self::GrowPane
                | Self::ShrinkPane
                | Self::TogglePaneMaximize
                | Self::PaneToNewTab
                | Self::Find
                | Self::PromptPrevious
                | Self::PromptNext
                | Self::SelectOutput
                | Self::ClearTerminal
        )
    }
    #[cfg(test)]
    pub fn id(self) -> &'static str {
        IDS.iter()
            .find(|(action, _)| *action == self)
            .map(|(_, id)| *id)
            .unwrap_or_default()
    }
    /// Every shortcut with its configuration id and the group it is listed under.
    pub fn catalog() -> impl Iterator<Item = (GlobalShortcut, &'static str, &'static str)> {
        IDS.iter().filter_map(|(shortcut, id)| {
            shortcuts::action(id).map(|spec| (*shortcut, *id, spec.group))
        })
    }
    pub fn from_id(id: &str) -> Option<Self> {
        IDS.iter()
            .find(|(_, known)| *known == id)
            .map(|(action, _)| *action)
    }
}

/// The active bindings for the current platform.
#[derive(Clone, Debug)]
pub struct Bindings {
    mac: bool,
    entries: Vec<(GlobalShortcut, Vec<Chord>)>,
}

impl Bindings {
    pub fn new(preferences: &Preferences) -> Self {
        Self::for_platform(preferences, cfg!(target_os = "macos"))
    }
    pub fn for_platform(preferences: &Preferences, mac: bool) -> Self {
        let entries = shortcuts::effective(&preferences.shortcuts, mac)
            .into_iter()
            .filter_map(|(spec, chords)| GlobalShortcut::from_id(spec.id).map(|a| (a, chords)))
            .collect();
        Self { mac, entries }
    }
    pub fn lookup(&self, k: &gpui::Keystroke) -> Option<GlobalShortcut> {
        let m = k.modifiers;
        self.entries
            .iter()
            .find(|(_, chords)| {
                chords
                    .iter()
                    .any(|c| c.matches(m.platform, m.control, m.alt, m.shift, &k.key))
            })
            .map(|(action, _)| *action)
    }
    /// The first binding of an action.
    pub fn chord(&self, action: GlobalShortcut) -> Option<&Chord> {
        self.entries
            .iter()
            .find(|(a, _)| *a == action)
            .and_then(|(_, chords)| chords.first())
    }
    /// The first binding of an action, formatted for display.
    pub fn label(&self, action: GlobalShortcut) -> String {
        self.chord(action)
            .map(|chord| chord.display(self.mac))
            .unwrap_or_default()
    }
}

/// Chord for a key press, `None` for keys that cannot be part of a shortcut.
pub fn chord_from_keystroke(k: &gpui::Keystroke) -> Option<Chord> {
    let key = mokkaterm_config::shortcuts::normalize_key(&k.key);
    let text = Chord {
        platform: k.modifiers.platform,
        control: k.modifiers.control,
        alt: k.modifiers.alt,
        shift: k.modifiers.shift,
        key,
    };
    // Round-trip through the parser to reject keys the configuration cannot store.
    Chord::parse(&text.to_config()).ok().filter(|c| *c == text)
}
