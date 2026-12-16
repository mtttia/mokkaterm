use crate::*;

impl Root {
    pub(crate) fn status_action(
        &mut self,
        action: StatusAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            StatusAction::Mode(mode) => self.enter_mode(mode, window, cx),
            StatusAction::Key(key) => self.on_key(
                &KeyDownEvent {
                    keystroke: gpui::Keystroke {
                        key: key.into(),
                        ..Default::default()
                    },
                    is_held: false,
                },
                window,
                cx,
            ),
        }
    }
    pub(crate) fn on_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.paste_dialog.is_some() {
            return;
        }
        if self.palette.is_some() {
            self.palette_key(event, window, cx);
            cx.stop_propagation();
            return;
        }
        if self.context_menu.is_some() && self.context_menu_key(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        if self.settings && self.capture_shortcut(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        if self.handle_rename_key(event, window, cx)
            || (!self.settings && self.handle_mode_key(event, window, cx))
            || (self.settings && self.handle_settings_key(event, window, cx))
        {
            cx.stop_propagation();
            return;
        }
        let Some(shortcut) = self.bindings.lookup(&event.keystroke) else {
            return;
        };
        // The panes are not on screen while the settings are open.
        if !(self.settings && shortcut.is_pane_command()) {
            self.run_shortcut(shortcut, window, cx);
        }
        cx.stop_propagation();
    }

    /// Typing into the pane or tab name being edited. Returns whether the key was consumed.
    fn handle_rename_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let capslock = window.capslock().on;
        if let Some((pane, name)) = &mut self.rename_pane {
            match edit_name(name, event, capslock) {
                NameEdit::Editing => {}
                NameEdit::Cancelled => {
                    self.rename_pane = None;
                    self.focus_active(window, cx);
                }
                NameEdit::Confirmed => {
                    let (pane, name) = (*pane, name.trim().to_owned());
                    if !name.is_empty()
                        && let Some(tab) = self
                            .tabs
                            .iter_mut()
                            .find(|tab| tab.panes.contains_key(&pane))
                    {
                        tab.pane_names.insert(pane, name);
                    }
                    self.rename_pane = None;
                    self.focus_active(window, cx);
                }
            }
            cx.notify();
            return true;
        }
        if let Some(name) = &mut self.rename_tab {
            match edit_name(name, event, capslock) {
                NameEdit::Editing => {}
                NameEdit::Cancelled => {
                    self.rename_tab = None;
                    self.focus_active(window, cx);
                }
                NameEdit::Confirmed => {
                    let name = name.trim().to_owned();
                    let names = self.preferences.general.tab_names;
                    if !name.is_empty()
                        && let Some(tab) = self.tabs.get(self.active)
                        && name != tab.label(names, cx)
                    {
                        self.tabs[self.active].name = Some(name);
                    }
                    self.rename_tab = None;
                    self.focus_active(window, cx);
                }
            }
            cx.notify();
            return true;
        }
        false
    }

    /// Entering a command mode, or acting inside one. Returns whether the key was consumed.
    fn handle_mode_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let selected_mode = match self.bindings.lookup(&event.keystroke) {
            Some(GlobalShortcut::ModeTab) => Some(CommandMode::Tab),
            Some(GlobalShortcut::ModePane) => Some(CommandMode::Pane),
            Some(GlobalShortcut::ModeResize) => Some(CommandMode::Resize),
            _ => None,
        };
        if let Some(mode) = selected_mode {
            self.enter_mode(mode, window, cx);
            return true;
        }
        if self.mode != CommandMode::Normal {
            if let Some(action) = take_mode_action(&mut self.mode, &event.keystroke) {
                self.focus_active(window, cx);
                self.run_mode_action(action, window, cx);
            }
            return true;
        }
        false
    }

    /// Escape and the opacity slider keys while the settings are open.
    /// Returns whether the key was consumed.
    fn handle_settings_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if event.keystroke.key == "escape" {
            if self.ui.theme_editor.is_some() {
                self.close_theme_editor(window, cx);
            } else {
                self.toggle_settings(window, cx);
            }
            return true;
        }
        if self.settings_page == SettingsPage::Appearance
            && self.ui.theme_editor.is_none()
            && self.opacity_focused
            && self.focus.is_focused(window)
            && !event.keystroke.modifiers.modified()
        {
            let opacity = self.preferences.appearance.background_opacity;
            let value = match event.keystroke.key.as_str() {
                "left" | "down" => Some(opacity - 0.01),
                "right" | "up" => Some(opacity + 0.01),
                "home" => Some(0.5),
                "end" => Some(1.0),
                _ => None,
            };
            if let Some(value) = value {
                self.set_opacity(value, window, cx);
                return true;
            }
        }
        false
    }

    /// Run a global shortcut. Tab-only shortcuts do nothing while the settings are open.
    pub(crate) fn run_shortcut(
        &mut self,
        shortcut: GlobalShortcut,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match shortcut {
            GlobalShortcut::NewTab => self.new_tab(window, cx),
            GlobalShortcut::CloseTab => self.close_tab(self.active, window, cx),
            GlobalShortcut::ReopenTab => self.reopen_tab(window, cx),
            GlobalShortcut::Settings => self.toggle_settings(window, cx),
            GlobalShortcut::CommandPalette => self.open_palette(window, cx),
            GlobalShortcut::SplitHorizontal => self.split_pane(Axis::Horizontal, window, cx),
            GlobalShortcut::SplitVertical => self.split_pane(Axis::Vertical, window, cx),
            GlobalShortcut::ClosePane => self.close_pane(window, cx),
            GlobalShortcut::NextPane => self.cycle_pane(false, false, window, cx),
            GlobalShortcut::PreviousPane => self.cycle_pane(true, false, window, cx),
            GlobalShortcut::MovePaneNext => self.cycle_pane(false, true, window, cx),
            GlobalShortcut::MovePanePrevious => self.cycle_pane(true, true, window, cx),
            GlobalShortcut::FontIncrease => self.change_font_size(FONT_STEP, window, cx),
            GlobalShortcut::FontDecrease => self.change_font_size(-FONT_STEP, window, cx),
            GlobalShortcut::GrowPane => self.resize_pane(0.05, window, cx),
            GlobalShortcut::ShrinkPane => self.resize_pane(-0.05, window, cx),
            GlobalShortcut::TogglePaneMaximize => {
                if let Some(tab) = self.tabs.get_mut(self.active)
                    && tab.panes.len() > 1
                {
                    tab.maximized = !tab.maximized;
                    self.focus_active(window, cx);
                    cx.notify();
                }
            }
            GlobalShortcut::PaneToNewTab => self.pane_to_new_tab(window, cx),
            GlobalShortcut::PromptPrevious | GlobalShortcut::PromptNext => {
                let previous = shortcut == GlobalShortcut::PromptPrevious;
                if let Some(tab) = self.tabs.get(self.active)
                    && let Some(view) = tab.panes.get(&tab.focused)
                {
                    view.update(cx, |view, cx| view.jump_to_prompt(previous, cx));
                }
            }
            GlobalShortcut::SelectOutput => {
                if let Some(tab) = self.tabs.get(self.active)
                    && let Some(view) = tab.panes.get(&tab.focused)
                {
                    view.update(cx, |view, cx| view.select_output(cx));
                }
            }
            GlobalShortcut::ClearTerminal => {
                if let Some(tab) = self.tabs.get(self.active)
                    && let Some(view) = tab.panes.get(&tab.focused)
                {
                    view.update(cx, |view, cx| view.clear(cx));
                }
            }
            GlobalShortcut::Find => {
                if let Some(tab) = self.tabs.get(self.active)
                    && let Some(view) = tab.panes.get(&tab.focused)
                {
                    view.update(cx, |view, cx| view.open_search(window, cx));
                }
            }
            GlobalShortcut::RenameTab if !self.settings => {
                if let Some(tab) = self.tabs.get(self.active) {
                    self.rename_tab = Some(tab.label(self.preferences.general.tab_names, cx));
                    self.focus.focus(window);
                    cx.notify();
                }
            }
            GlobalShortcut::MoveTabLeft if !self.settings => self.move_tab(Side::Left, window, cx),
            GlobalShortcut::MoveTabRight if !self.settings => {
                self.move_tab(Side::Right, window, cx)
            }
            GlobalShortcut::TabToPaneLeft if !self.settings => {
                self.tab_into_neighbor(Side::Left, window, cx)
            }
            GlobalShortcut::TabToPaneRight if !self.settings => {
                self.tab_into_neighbor(Side::Right, window, cx)
            }
            GlobalShortcut::RenameTab
            | GlobalShortcut::MoveTabLeft
            | GlobalShortcut::MoveTabRight
            | GlobalShortcut::TabToPaneLeft
            | GlobalShortcut::TabToPaneRight
            | GlobalShortcut::ModeTab
            | GlobalShortcut::ModePane
            | GlobalShortcut::ModeResize => {}
            GlobalShortcut::NextTab if !self.tabs.is_empty() => {
                self.select_tab((self.active + 1) % self.tabs.len(), window, cx)
            }
            GlobalShortcut::PreviousTab if !self.tabs.is_empty() => self.select_tab(
                (self.active + self.tabs.len() - 1) % self.tabs.len(),
                window,
                cx,
            ),
            GlobalShortcut::NextTab | GlobalShortcut::PreviousTab => {}
        }
    }
}

/// What a key press did to a name being edited.
enum NameEdit {
    Editing,
    Confirmed,
    Cancelled,
}

/// Longest tab or pane name, in bytes.
const MAX_NAME_BYTES: usize = 128;

/// Apply a key press to a name being edited: Enter confirms, Escape cancels and the other
/// keys edit the text.
fn edit_name(name: &mut String, event: &KeyDownEvent, capslock: bool) -> NameEdit {
    match event.keystroke.key.as_str() {
        "escape" => NameEdit::Cancelled,
        "enter" => NameEdit::Confirmed,
        _ => {
            type_into(name, event, capslock, MAX_NAME_BYTES);
            NameEdit::Editing
        }
    }
}
