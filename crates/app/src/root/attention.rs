//! Telling the user that something needs them: a coding agent finished a task, or a program
//! asked for a notification. What happens depends on where the user is looking:
//!
//! - looking at that pane (window in front, that tab shown): nothing;
//! - in the window, on another tab (or in the settings): the tab is highlighted;
//! - in another application: the Dock icon jumps and a system notification is posted, as the
//!   settings say, and the tab is highlighted for when the user comes back.

use crate::*;
use mokkaterm_pty::activity::Agent;
use std::time::{Duration, Instant};

/// Alerts closer together than this are one: a program that notifies in a loop is heard once.
const ALERT_SPACING: Duration = Duration::from_millis(1500);

/// What asks for attention.
pub(crate) enum Attention {
    AgentDone(Agent),
    Program { title: Option<String>, body: String },
}

impl Root {
    pub(crate) fn attention(
        &mut self,
        pane: PaneId,
        what: Attention,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let general = &self.preferences.general;
        if !general.agent_notifications {
            return;
        }
        let Some(index) = self.tabs.iter().position(|t| t.panes.contains_key(&pane)) else {
            return;
        };
        let away = !window.is_window_active();
        let in_sight = !away && !self.settings && index == self.active;
        if in_sight {
            return;
        }
        let tab_id = self.tabs[index].id;
        if general.notify_tab && self.notified_tabs.insert(tab_id) {
            cx.notify();
        }
        let now = Instant::now();
        if self
            .last_alert
            .is_some_and(|last| now.duration_since(last) < ALERT_SPACING)
        {
            return;
        }
        self.last_alert = Some(now);
        if !away {
            return;
        }
        if general.notify_dock {
            request_attention(true);
        }
        if general.notify_system {
            let tab = self.tabs[index].label(general.tab_names, cx);
            let (title, body) = notification_text(&what, &tab);
            send_notification(&title, &body);
        }
    }

    /// Poll the agents of every pane once the process snapshot is in.
    pub(crate) fn apply_agents(
        &mut self,
        panes: &[(PaneId, Option<Agent>)],
        cx: &mut Context<Self>,
    ) {
        for (pane, agent) in panes {
            if let Some(view) = self
                .tabs
                .iter()
                .find_map(|tab| tab.panes.get(pane))
                .cloned()
            {
                view.update(cx, |view, cx| view.agent_seen(*agent, cx));
            }
        }
    }
}

/// The title and body of the system notification. They never carry terminal output.
pub(crate) fn notification_text(what: &Attention, tab: &str) -> (String, String) {
    match what {
        Attention::AgentDone(agent) => (
            tr("notify.agent_done", &[("agent", agent.name())]),
            tr("notify.in_tab", &[("tab", tab)]),
        ),
        Attention::Program { title, body } => (
            title.clone().unwrap_or_else(|| tab.to_owned()),
            body.clone(),
        ),
    }
}
