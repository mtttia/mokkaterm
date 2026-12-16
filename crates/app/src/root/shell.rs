//! What the window does with the shell integration: new tabs and panes start where the
//! focused one is, and a tab is marked when a long command finishes out of sight.

use crate::*;
use std::time::Duration;

impl Root {
    /// The directory a new tab or pane starts in: where the focused pane's shell is,
    /// when it reported it and the setting is on.
    pub(crate) fn inherited_directory(&self, cx: &App) -> Option<std::path::PathBuf> {
        if !self.preferences.general.inherit_directory {
            return None;
        }
        let tab = self.tabs.get(self.active)?;
        tab.panes.get(&tab.focused)?.read(cx).current_directory()
    }

    /// A command finished in `pane`. If it was a long one and the user is not looking at
    /// that pane, mark its tab, and ask for attention when the window is in the background.
    pub(crate) fn command_finished(
        &mut self,
        pane: PaneId,
        event: &CommandFinished,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let general = &self.preferences.general;
        let long = Duration::from_secs(u64::from(general.long_command_seconds));
        if !general.mark_long_commands || event.duration.is_none_or(|ran| ran < long) {
            return;
        }
        let Some(index) = self.tabs.iter().position(|t| t.panes.contains_key(&pane)) else {
            return;
        };
        let in_sight = window.is_window_active() && !self.settings && index == self.active;
        if in_sight {
            return;
        }
        self.finished_tabs
            .insert(self.tabs[index].id, event.exit.is_none_or(|code| code == 0));
        if !window.is_window_active() {
            request_bell_attention();
        }
        cx.notify();
    }

    /// The tab on screen was looked at: its mark has done its job.
    pub(crate) fn clear_finished_mark(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !window.is_window_active() || self.settings {
            return;
        }
        if let Some(tab) = self.tabs.get(self.active) {
            let id = tab.id;
            let marked = self.finished_tabs.remove(&id).is_some();
            if marked || self.notified_tabs.remove(&id) {
                cx.notify();
            }
        }
    }
}
