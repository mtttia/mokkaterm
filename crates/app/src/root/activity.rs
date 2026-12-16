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
                let Ok((tabs, panes, watch_agents, places)) = root.update(cx, |root, cx| {
                    let tabs = root
                        .tabs
                        .iter()
                        .map(|tab| {
                            let shells: Vec<_> = tab
                                .panes
                                .values()
                                .map(|view| view.read(cx).session.process_id())
                                .collect();
                            (tab.id, shells)
                        })
                        .collect::<Vec<_>>();
                    let panes = root
                        .tabs
                        .iter()
                        .flat_map(|tab| tab.panes.iter())
                        .map(|(pane, view)| (*pane, view.read(cx).session.process_id()))
                        .collect::<Vec<_>>();
                    // What each shell reported, else its process is asked off the UI thread.
                    let places = root
                        .tabs
                        .iter()
                        .filter(|_| root.preferences.general.restore_session)
                        .flat_map(|tab| tab.panes.iter())
                        .map(|(pane, view)| {
                            let view = view.read(cx);
                            (*pane, view.current_directory(), view.session.process_id())
                        })
                        .collect::<Vec<_>>();
                    (
                        tabs,
                        panes,
                        root.preferences.general.agent_notifications,
                        places,
                    )
                }) else {
                    return;
                };
                let (ids, shells): (Vec<u64>, Vec<_>) = tabs.into_iter().unzip();
                let (activity, agents, directories) = cx
                    .background_executor()
                    .spawn(async move {
                        let activity = mokkaterm_pty::activity::tabs_activity(&shells);
                        // Looking for agents reads command lines: only when it is wanted.
                        let agents = if watch_agents {
                            let pids: Vec<_> = panes.iter().map(|(_, pid)| *pid).collect();
                            let found = mokkaterm_pty::activity::shells_agents(&pids);
                            panes
                                .iter()
                                .map(|(pane, _)| *pane)
                                .zip(found)
                                .collect::<Vec<_>>()
                        } else {
                            panes.iter().map(|(pane, _)| (*pane, None)).collect()
                        };
                        let directories: std::collections::HashMap<_, _> = places
                            .into_iter()
                            .filter_map(|(pane, reported, pid)| {
                                let directory = reported
                                    .or_else(|| mokkaterm_pty::activity::process_directory(pid?))?;
                                Some((pane, directory))
                            })
                            .collect();
                        (activity, agents, directories)
                    })
                    .await;
                if root
                    .update(cx, |root, cx| {
                        root.apply_activity(&ids, &activity, cx);
                        root.apply_agents(&agents, cx);
                        root.session.directories = directories;
                        root.save_session(cx);
                    })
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
