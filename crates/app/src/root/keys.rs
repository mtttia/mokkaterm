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
        if self.settings && self.capture_shortcut(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        if let Some((pane, name)) = &mut self.rename_pane {
            match event.keystroke.key.as_str() {
                "escape" => {
                    self.rename_pane = None;
                    self.focus_active(window, cx);
                }
                "enter" => {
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
                "backspace" => {
                    name.pop();
                }
                _ if !event.keystroke.modifiers.control
                    && !event.keystroke.modifiers.platform
                    && !event.keystroke.modifiers.alt =>
                {
                    let typed = with_capslock(&event.keystroke, window.capslock().on);
                    let text = typed
                        .key_char
                        .as_deref()
                        .or_else(|| (typed.key.chars().count() == 1).then_some(typed.key.as_str()));
                    if let Some(text) = text
                        && !text.chars().any(char::is_control)
                        && name.len() + text.len() <= 128
                    {
                        name.push_str(text);
                    }
                }
                _ => {}
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if let Some(name) = &mut self.rename_tab {
            match event.keystroke.key.as_str() {
                "escape" => {
                    self.rename_tab = None;
                    self.focus_active(window, cx);
                }
                "enter" => {
                    let name = name.trim().to_owned();
                    if !name.is_empty()
                        && let Some(tab) = self.tabs.get_mut(self.active)
                    {
                        tab.name = name;
                    }
                    self.rename_tab = None;
                    self.focus_active(window, cx);
                }
                "backspace" => {
                    name.pop();
                }
                _ if !event.keystroke.modifiers.control
                    && !event.keystroke.modifiers.platform
                    && !event.keystroke.modifiers.alt =>
                {
                    let typed = with_capslock(&event.keystroke, window.capslock().on);
                    let text = typed
                        .key_char
                        .as_deref()
                        .or_else(|| (typed.key.chars().count() == 1).then_some(typed.key.as_str()));
                    if let Some(text) = text
                        && !text.chars().any(char::is_control)
                        && name.len() + text.len() <= 128
                    {
                        name.push_str(text);
                    }
                }
                _ => {}
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if !self.settings {
            let selected_mode = match self.bindings.lookup(&event.keystroke) {
                Some(GlobalShortcut::ModeTab) => Some(CommandMode::Tab),
                Some(GlobalShortcut::ModePane) => Some(CommandMode::Pane),
                Some(GlobalShortcut::ModeResize) => Some(CommandMode::Resize),
                _ => None,
            };
            if let Some(mode) = selected_mode {
                self.enter_mode(mode, window, cx);
                cx.stop_propagation();
                return;
            }
            if self.mode != CommandMode::Normal {
                if let Some(action) = take_mode_action(&mut self.mode, &event.keystroke) {
                    self.focus_active(window, cx);
                    self.run_mode_action(action, window, cx);
                }
                cx.stop_propagation();
                return;
            }
        }
        if self.settings && event.keystroke.key == "escape" {
            if self.ui.theme_editor.is_some() {
                self.close_theme_editor(window, cx);
            } else {
                self.toggle_settings(window, cx);
            }
            cx.stop_propagation();
            return;
        }
        if self.settings
            && self.settings_page == SettingsPage::Appearance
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
                cx.stop_propagation();
                return;
            }
        }
        let Some(shortcut) = self.bindings.lookup(&event.keystroke) else {
            return;
        };
        if self.settings
            && matches!(
                shortcut,
                GlobalShortcut::SplitHorizontal
                    | GlobalShortcut::SplitVertical
                    | GlobalShortcut::ClosePane
                    | GlobalShortcut::NextPane
                    | GlobalShortcut::PreviousPane
                    | GlobalShortcut::MovePaneNext
                    | GlobalShortcut::MovePanePrevious
                    | GlobalShortcut::GrowPane
                    | GlobalShortcut::ShrinkPane
                    | GlobalShortcut::TogglePaneMaximize
                    | GlobalShortcut::PaneToNewTab
            )
        {
            cx.stop_propagation();
            return;
        }
        match shortcut {
            GlobalShortcut::NewTab => self.new_tab(window, cx),
            GlobalShortcut::CloseTab => self.close_tab(self.active, window, cx),
            GlobalShortcut::Settings => self.toggle_settings(window, cx),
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
            GlobalShortcut::RenameTab if !self.settings => {
                if let Some(tab) = self.tabs.get(self.active) {
                    self.rename_tab = Some(tab.name.clone());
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
        cx.stop_propagation();
    }
}
