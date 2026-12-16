use crate::*;

impl Root {
    /// Swap the active tab with its neighbour; the tab stays active.
    pub(crate) fn move_tab(&mut self, side: Side, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = neighbor_tab(self.active, self.tabs.len(), side) else {
            return;
        };
        self.tabs.swap(self.active, target);
        self.active = target;
        self.tab_scroll.scroll_to_item(target);
        self.focus_active(window, cx);
        cx.notify();
    }
    /// Turn the active tab into panes of the neighbouring tab: its whole
    /// layout is placed beside the neighbour's, on the side it came from, and
    /// the sessions keep running.
    pub(crate) fn tab_into_neighbor(
        &mut self,
        side: Side,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let source = self.active;
        let Some(target) = neighbor_tab(source, self.tabs.len(), side) else {
            return;
        };
        if self.settings
            || self.closing_tabs.contains(&self.tabs[source].id)
            || self.closing_tabs.contains(&self.tabs[target].id)
        {
            return;
        }
        // The merged tab comes after the left neighbour and before the right one.
        let moved_first = side == Side::Right;
        let moved = &self.tabs[source];
        let host = &self.tabs[target];
        let (moved_panes, host_panes) = (moved.layout.pane_count(), host.layout.pane_count());
        let mut layout = host.layout.clone();
        let ratio = if moved_first {
            merge_ratio(moved_panes, host_panes)
        } else {
            merge_ratio(host_panes, moved_panes)
        };
        if let Err(error) = layout.join(moved.layout.clone(), Axis::Horizontal, ratio, moved_first)
        {
            self.error = Some(tr("error.move_pane", &[("error", &format!("{error:#}"))]));
            cx.notify();
            return;
        }
        let moved = self.tabs.remove(source);
        self.tabs[if target > source { target - 1 } else { target }].absorb(moved, layout);
        self.active = active_index_after_merging_tab(source, target);
        self.rename_tab = None;
        self.rename_pane = None;
        self.mode = CommandMode::Normal;
        self.tab_scroll.scroll_to_item(self.active);
        self.focus_active(window, cx);
        cx.notify();
    }
    pub(crate) fn select_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index < self.tabs.len() {
            self.active = index;
            self.tab_scroll.scroll_to_item(index);
            self.settings = false;
            self.context_menu = None;
            self.focus_active(window, cx);
            cx.notify();
        }
    }
    pub(crate) fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.starting {
            return;
        }
        self.starting = true;
        self.error = None;
        cx.notify();
        let prefs = self.preferences.clone();
        let directory = self.inherited_directory(cx);
        let task = cx.background_spawn(async move { prepare_session(&prefs, directory) });
        cx.spawn_in(window, async move |root, cx| {
            let prepared = task.await;
            let _ = root.update_in(cx, |root, window, cx| {
                root.starting = false;
                match prepared.and_then(|p| {
                    create_view(p, root.preferences.clone(), &root.completions, window, cx)
                }) {
                    Ok(view) => {
                        let id = root.next_id;
                        root.next_id += 1;
                        Self::observe_pane(&view, PaneId(id), window, cx);
                        let number = root.next_tab_number;
                        root.next_tab_number += 1;
                        let at = if root.preferences.general.new_tab_after_current {
                            (root.active + 1).min(root.tabs.len())
                        } else {
                            root.tabs.len()
                        };
                        root.tabs.insert(at, Tab::new(id, number, view));
                        root.select_tab(at, window, cx);
                    }
                    Err(e) => {
                        root.error = Some(tr("error.open_tab", &[("error", &format!("{e:#}"))]))
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(crate) fn finish_close_tab(
        &mut self,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.closing_tabs.remove(&id);
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        if index == self.active {
            self.rename_tab = None;
            self.rename_pane = None;
        }
        self.remember_tab(index, cx);
        self.tabs.remove(index);
        let Some(active) = active_index_after_removing_tab(self.active, index, self.tabs.len())
        else {
            self.forget_session();
            window.remove_window();
            return;
        };
        self.active = active;
        self.tab_scroll.scroll_to_item(active);
        self.settings = false;
        self.focus_active(window, cx);
        cx.notify();
    }
    pub(crate) fn close_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(index) else {
            return;
        };
        let id = tab.id;
        if !self.closing_tabs.insert(id) {
            return;
        }
        let pane_ids: std::collections::HashSet<_> = tab.panes.keys().copied().collect();
        let processes: Vec<_> = tab
            .panes
            .values()
            .map(|view| view.read(cx).session.process_id())
            .collect();
        let check =
            cx.background_spawn(async move { mokkaterm_pty::activity::tab_activity(&processes) });
        cx.spawn_in(window, async move |root, cx| {
            let activity = check.await;
            let _ = root.update_in(cx, |root, window, cx| {
                let Some(index) = root.tabs.iter().position(|tab| tab.id == id) else {
                    root.closing_tabs.remove(&id);
                    return;
                };
                if root.tabs[index]
                    .panes
                    .keys()
                    .copied()
                    .collect::<std::collections::HashSet<_>>()
                    != pane_ids
                {
                    root.closing_tabs.remove(&id);
                    root.close_tab(index, window, cx);
                    return;
                }
                if !root
                    .preferences
                    .general
                    .confirms_close(running_state(activity))
                {
                    root.finish_close_tab(id, window, cx);
                    return;
                }
                let detail = match activity {
                    mokkaterm_pty::activity::Activity::Busy => t("dialog.close_tab.busy"),
                    mokkaterm_pty::activity::Activity::Idle => t("dialog.close_tab.idle"),
                    mokkaterm_pty::activity::Activity::Unknown => t("dialog.close_tab.unknown"),
                };
                let answer = window.prompt(
                    gpui::PromptLevel::Warning,
                    t("dialog.close_tab.title"),
                    Some(detail),
                    &[t("dialog.close"), t("dialog.cancel")],
                    cx,
                );
                cx.spawn_in(window, async move |root, cx| {
                    let confirmed = matches!(answer.await, Ok(0));
                    let _ = root.update_in(cx, |root, window, cx| {
                        if confirmed {
                            root.finish_close_tab(id, window, cx);
                        } else {
                            root.closing_tabs.remove(&id);
                        }
                    });
                })
                .detach();
            });
        })
        .detach();
    }
    /// Quit the application, asking first when a terminal is running something.
    /// Returns `true` when nothing needs to be asked and the caller may go on.
    pub(crate) fn request_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.preferences.general.confirm_quit_running || self.tabs.is_empty() {
            // Closing the window drops it before the quit hooks run: save here.
            self.save_session_now(cx);
            return true;
        }
        if self.quitting {
            return false;
        }
        self.quitting = true;
        let processes: Vec<_> = self
            .tabs
            .iter()
            .flat_map(|tab| tab.panes.values())
            .map(|view| view.read(cx).session.process_id())
            .collect();
        let check =
            cx.background_spawn(async move { mokkaterm_pty::activity::tab_activity(&processes) });
        cx.spawn_in(window, async move |root, cx| {
            let activity = check.await;
            let _ = root.update_in(cx, |root, window, cx| {
                if !root
                    .preferences
                    .general
                    .confirms_quit(running_state(activity))
                {
                    cx.quit();
                    return;
                }
                let detail = if activity == mokkaterm_pty::activity::Activity::Busy {
                    t("dialog.quit.busy")
                } else {
                    t("dialog.quit.unknown")
                };
                let answer = window.prompt(
                    gpui::PromptLevel::Warning,
                    t("dialog.quit.title"),
                    Some(detail),
                    &[t("dialog.quit"), t("dialog.cancel")],
                    cx,
                );
                cx.spawn_in(window, async move |root, cx| {
                    let confirmed = matches!(answer.await, Ok(0));
                    let _ = root.update_in(cx, |root, _, cx| {
                        if confirmed {
                            cx.quit();
                        } else {
                            root.quitting = false;
                        }
                    });
                })
                .detach();
            });
        })
        .detach();
        false
    }
}
