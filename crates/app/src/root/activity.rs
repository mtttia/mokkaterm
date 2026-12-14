use crate::*;

/// How often the tab bar re-checks which tabs have a running process.
pub(crate) const ACTIVITY_INTERVAL: std::time::Duration = std::time::Duration::from_millis(1500);

/// `Some(true)` when something runs, `Some(false)` when the shells are idle,
/// `None` when it could not be told.
pub(crate) fn running_state(activity: mokkaterm_pty::activity::Activity) -> Option<bool> {
    match activity {
        mokkaterm_pty::activity::Activity::Busy => Some(true),
        mokkaterm_pty::activity::Activity::Idle => Some(false),
        mokkaterm_pty::activity::Activity::Unknown => None,
    }
}

impl Root {
    /// Poll, off the UI thread, which tabs have a process running in any pane.
    pub(crate) fn start_activity_watch(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |root, cx| {
            loop {
                cx.background_executor().timer(ACTIVITY_INTERVAL).await;
                let Ok(tabs) = root.update(cx, |root, cx| {
                    root.tabs
                        .iter()
                        .map(|tab| {
                            let shells: Vec<_> = tab
                                .panes
                                .values()
                                .map(|view| view.read(cx).session.process_id())
                                .collect();
                            (tab.id, shells)
                        })
                        .collect::<Vec<_>>()
                }) else {
                    return;
                };
                let (ids, shells): (Vec<u64>, Vec<_>) = tabs.into_iter().unzip();
                let activity = cx
                    .background_executor()
                    .spawn(async move { mokkaterm_pty::activity::tabs_activity(&shells) })
                    .await;
                if root
                    .update(cx, |root, cx| root.apply_activity(&ids, &activity, cx))
                    .is_err()
                {
                    return;
                }
            }
        })
        .detach();
    }
    pub(crate) fn apply_activity(
        &mut self,
        ids: &[u64],
        activity: &[mokkaterm_pty::activity::Activity],
        cx: &mut Context<Self>,
    ) {
        self.activity_checks += 1;
        let check = self.activity_checks;
        let busy: std::collections::HashMap<u64, u64> = ids
            .iter()
            .zip(activity)
            .filter(|(_, activity)| **activity == mokkaterm_pty::activity::Activity::Busy)
            .map(|(id, _)| (*id, self.busy_tabs.get(id).copied().unwrap_or(check)))
            .collect();
        if busy != self.busy_tabs {
            self.busy_tabs = busy;
            cx.notify();
        }
    }
}
