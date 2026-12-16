use crate::*;

impl Root {
    pub(crate) fn observe_pane(
        view: &Entity<View>,
        pane: PaneId,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        cx.subscribe_in(
            view,
            window,
            |root, source, event: &PasteRequested, window, cx| {
                if root.paste_dialog.is_none() {
                    let text: String = event
                        .0
                        .replace("\r\n", "\n")
                        .replace('\r', "\n")
                        .chars()
                        .filter(|c| !c.is_control() || matches!(*c, '\t' | '\n'))
                        .collect();
                    if !root.preferences.general.reviews_paste(&text) {
                        let bracketed = source
                            .read(cx)
                            .terminal
                            .term()
                            .mode()
                            .contains(TermMode::BRACKETED_PASTE);
                        // Text that cannot be sent as typed is still reviewed.
                        if let Some(bytes) = paste_bytes(&text, bracketed) {
                            source.update(cx, |view, cx| {
                                if view.preferences.general.scroll_on_input {
                                    view.terminal.scroll_to_bottom();
                                }
                                view.write_input(bytes);
                                cx.notify();
                            });
                            return;
                        }
                    }
                    root.sync_component_theme(window, cx);
                    let editor = cx.new(|cx| {
                        gpui_component::input::InputState::new(window, cx)
                            .multi_line(true)
                            .rows(10)
                            .default_value(text)
                    });
                    let focus = editor.read(cx).focus_handle(cx);
                    root.paste_dialog = Some(PasteDialog {
                        source: source.clone(),
                        editor,
                        error: None,
                    });
                    focus.focus(window);
                    cx.notify();
                }
            },
        )
        .detach();
        cx.subscribe_in(
            view,
            window,
            move |root, _, event: &CommandFinished, window, cx| {
                root.command_finished(pane, event, window, cx);
            },
        )
        .detach();
        cx.subscribe_in(
            view,
            window,
            move |root, _, event: &AgentFinished, window, cx| {
                root.attention(pane, Attention::AgentDone(event.0), window, cx);
            },
        )
        .detach();
        cx.subscribe_in(
            view,
            window,
            move |root, _, event: &ProgramNotification, window, cx| {
                let what = Attention::Program {
                    title: event.title.clone(),
                    body: event.body.clone(),
                };
                root.attention(pane, what, window, cx);
            },
        )
        .detach();
        cx.subscribe_in(
            view,
            window,
            move |root, _, _: &SessionTerminated, window, cx| {
                root.session_terminated(pane, window, cx);
            },
        )
        .detach();
    }

    pub(crate) fn session_terminated(
        &mut self,
        pane: PaneId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self
            .tabs
            .iter()
            .position(|tab| tab.panes.contains_key(&pane))
        else {
            return;
        };
        if self
            .paste_dialog
            .as_ref()
            .is_some_and(|dialog| self.tabs[index].panes.get(&pane) == Some(&dialog.source))
        {
            self.paste_dialog = None;
        }
        if self
            .context_menu
            .as_ref()
            .is_some_and(|menu| menu.pane == pane)
        {
            self.context_menu = None;
        }
        let was_active = index == self.active;
        if self.tabs[index].panes.len() == 1 {
            self.tabs.remove(index);
            let Some(active) = active_index_after_removing_tab(self.active, index, self.tabs.len())
            else {
                self.forget_session();
                window.remove_window();
                return;
            };
            self.active = active;
            if was_active {
                self.rename_tab = None;
                self.rename_pane = None;
            }
        } else {
            let tab = &mut self.tabs[index];
            if let Err(error) = tab.layout.remove(pane) {
                self.error = Some(tr(
                    "error.remove_session",
                    &[("error", &format!("{error:#}"))],
                ));
                cx.notify();
                return;
            }
            tab.panes.remove(&pane);
            tab.pane_names.remove(&pane);
            tab.pane_numbers.remove(&pane);
            if self.rename_pane.as_ref().is_some_and(|(id, _)| *id == pane) {
                self.rename_pane = None;
            }
            if tab.focused == pane {
                tab.focused = tab.layout.first_pane();
                tab.maximized = false;
            }
        }
        self.resize_panes(window, cx);
        if was_active {
            self.focus_active(window, cx);
            if self.rename_tab.is_some() {
                self.focus.focus(window);
            }
        }
        cx.notify();
    }
    pub(crate) fn resize_panes(&mut self, window: &Window, cx: &mut Context<Self>) {
        let header_height = tab_bar_height(self.tabs.len(), window.is_fullscreen());
        for tab in &self.tabs {
            for (id, bounds) in tab.placements(window, header_height) {
                if let Some(view) = tab.panes.get(&id) {
                    // The wrapper's one-pixel border is outside the terminal content.
                    let title = if tab.panes.len() > 1 {
                        PANE_TITLE_HEIGHT
                    } else {
                        0.
                    };
                    let content = PaneBounds {
                        x: bounds.x + 1.,
                        y: bounds.y + 1. + title,
                        width: (bounds.width - 2.).max(1.),
                        height: (bounds.height - 2. - title).max(1.),
                    };
                    view.update(cx, |view, cx| view.resize(content, cx));
                }
            }
        }
    }
    pub(crate) fn focus_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.resize_panes(window, cx);
        for (index, tab) in self.tabs.iter().enumerate() {
            for (id, pane) in &tab.panes {
                let active = !self.settings && index == self.active && *id == tab.focused;
                pane.update(cx, |view, _| view.set_active(active, window));
            }
        }
        self.clear_finished_mark(window, cx);
        if !self.settings
            && self.mode == CommandMode::Normal
            && self.rename_tab.is_none()
            && self.rename_pane.is_none()
            && self.context_menu.is_none()
        {
            if let Some(tab) = self.tabs.get(self.active)
                && let Some(view) = tab.panes.get(&tab.focused)
            {
                view.read(cx).focus.focus(window);
            }
        } else {
            self.focus.focus(window);
        }
    }
    pub(crate) fn focus_pane(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(self.active)
            && tab.panes.contains_key(&pane)
        {
            tab.focused = pane;
            self.focus_active(window, cx);
            cx.notify();
        }
    }
    /// Files dropped on `pane`: it takes the focus and their paths are typed into it.
    pub(crate) fn drop_on_pane(
        &mut self,
        pane: PaneId,
        paths: &[std::path::PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.paste_dialog.is_some() || self.palette.is_some() {
            return;
        }
        self.context_menu = None;
        self.mode = CommandMode::Normal;
        self.focus_pane(pane, window, cx);
        if let Some(view) = self
            .tabs
            .get(self.active)
            .and_then(|tab| tab.panes.get(&pane))
        {
            view.update(cx, |view, cx| view.drop_paths(paths, cx));
        }
    }
    pub(crate) fn enter_mode(
        &mut self,
        mode: CommandMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.settings {
            return;
        }
        self.mode = mode;
        self.focus_active(window, cx);
        cx.notify();
    }
    pub(crate) fn run_mode_action(
        &mut self,
        action: ModeAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let header_height = tab_bar_height(self.tabs.len(), window.is_fullscreen());
        match action {
            ModeAction::Exit => self.enter_mode(CommandMode::Normal, window, cx),
            ModeAction::NewTab => self.new_tab(window, cx),
            ModeAction::PreviousTab if !self.tabs.is_empty() => self.select_tab(
                (self.active + self.tabs.len() - 1) % self.tabs.len(),
                window,
                cx,
            ),
            ModeAction::NextTab if !self.tabs.is_empty() => {
                self.select_tab((self.active + 1) % self.tabs.len(), window, cx)
            }
            ModeAction::PreviousTab | ModeAction::NextTab => {}
            ModeAction::MoveTab(side) => self.move_tab(side, window, cx),
            ModeAction::TabToPane(side) => self.tab_into_neighbor(side, window, cx),
            ModeAction::CloseTab => self.close_tab(self.active, window, cx),
            ModeAction::RenameTab => {
                if let Some(tab) = self.tabs.get(self.active) {
                    self.rename_tab = Some(tab.label(self.preferences.general.tab_names, cx));
                    self.focus.focus(window);
                    cx.notify();
                }
            }
            ModeAction::ResetTabName => {
                if let Some(tab) = self.tabs.get_mut(self.active) {
                    tab.name = None;
                    cx.notify();
                }
            }
            ModeAction::ResetPaneName => {
                if let Some(tab) = self.tabs.get_mut(self.active) {
                    tab.pane_names.remove(&tab.focused);
                    cx.notify();
                }
            }
            ModeAction::NewPane => {
                self.split_pane(Axis::Vertical, window, cx);
            }
            ModeAction::Focus(direction) => {
                if let Some(tab) = self.tabs.get(self.active)
                    && let Some(pane) = pane_in_direction(
                        &tab.tiled_placements(window, header_height),
                        tab.focused,
                        direction,
                    )
                {
                    self.focus_pane(pane, window, cx);
                }
            }
            ModeAction::Move(direction) => {
                if let Some(tab) = self.tabs.get_mut(self.active) {
                    let placements = tab.tiled_placements(window, header_height);
                    match move_pane_in_direction(
                        &mut tab.layout,
                        &placements,
                        tab.focused,
                        direction,
                    ) {
                        Ok(true) => {
                            self.focus_active(window, cx);
                            cx.notify();
                        }
                        Ok(false) => {}
                        Err(error) => {
                            self.error =
                                Some(tr("error.move_pane", &[("error", &format!("{error:#}"))]));
                            cx.notify();
                        }
                    }
                }
            }
            ModeAction::ClosePane => self.close_pane(window, cx),
            ModeAction::PaneToTab => self.pane_to_new_tab(window, cx),
            ModeAction::RenamePane => {
                if let Some(tab) = self.tabs.get(self.active) {
                    let pane = tab.focused;
                    self.rename_pane = Some((pane, tab.pane_label(pane)));
                    self.focus_active(window, cx);
                    cx.notify();
                }
            }
            ModeAction::FontIncrease => self.change_font_size(FONT_STEP, window, cx),
            ModeAction::FontDecrease => self.change_font_size(-FONT_STEP, window, cx),
            ModeAction::Resize(direction, grow) => {
                if let Some(tab) = self.tabs.get_mut(self.active)
                    && !tab.maximized
                    && tab
                        .layout
                        .resize_edge(tab.focused, direction, grow, 0.05)
                        .unwrap_or(false)
                {
                    self.resize_panes(window, cx);
                    cx.notify();
                }
            }
        }
    }
    pub(crate) fn split_pane(&mut self, axis: Axis, window: &mut Window, cx: &mut Context<Self>) {
        if self.starting || self.settings {
            return;
        }
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        let (tab_id, target) = (tab.id, tab.focused);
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
                if let Some(index) = root
                    .tabs
                    .iter()
                    .position(|t| t.id == tab_id && t.panes.contains_key(&target))
                {
                    let id = PaneId(root.next_id);
                    let mut layout = root.tabs[index].layout.clone();
                    let result = layout
                        .split(
                            target,
                            axis,
                            0.5,
                            id,
                            SessionId(id.0),
                            SessionDescriptor::default(),
                        )
                        .and_then(|()| {
                            create_view(
                                prepared?,
                                root.preferences.clone(),
                                &root.completions,
                                window,
                                cx,
                            )
                        });
                    match result {
                        Ok(view) => {
                            Self::observe_pane(&view, id, window, cx);
                            root.next_id += 1;
                            let tab = &mut root.tabs[index];
                            tab.layout = layout;
                            tab.panes.insert(id, view);
                            tab.assign_pane_number(id);
                            tab.focused = id;
                            tab.maximized = false;
                            root.focus_active(window, cx);
                        }
                        Err(error) => {
                            root.error =
                                Some(tr("error.create_pane", &[("error", &format!("{error:#}"))]))
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(crate) fn close_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        if tab.panes.len() == 1 {
            self.close_tab(self.active, window, cx);
            return;
        }
        let (tab_id, pane) = (tab.id, tab.focused);
        let Some(view) = tab.panes.get(&pane) else {
            return;
        };
        if !self.closing_panes.insert(pane) {
            return;
        }
        let process = view.read(cx).session.process_id();
        let check =
            cx.background_spawn(async move { mokkaterm_pty::activity::tab_activity(&[process]) });
        cx.spawn_in(window, async move |root, cx| {
            let activity = check.await;
            let _ = root.update_in(cx, |root, window, cx| {
                if !root
                    .tabs
                    .iter()
                    .any(|t| t.id == tab_id && t.panes.contains_key(&pane))
                {
                    root.closing_panes.remove(&pane);
                    return;
                }
                if !root
                    .preferences
                    .general
                    .confirms_close(running_state(activity))
                {
                    root.finish_close_pane(tab_id, pane, window, cx);
                    return;
                }
                let detail = match activity {
                    mokkaterm_pty::activity::Activity::Busy => t("dialog.close_pane.busy"),
                    mokkaterm_pty::activity::Activity::Idle => t("dialog.close_pane.idle"),
                    mokkaterm_pty::activity::Activity::Unknown => t("dialog.close_pane.unknown"),
                };
                let answer = window.prompt(
                    gpui::PromptLevel::Warning,
                    t("dialog.close_pane.title"),
                    Some(detail),
                    &[t("dialog.close"), t("dialog.cancel")],
                    cx,
                );
                cx.spawn_in(window, async move |root, cx| {
                    let confirmed = matches!(answer.await, Ok(0));
                    let _ = root.update_in(cx, |root, window, cx| {
                        if confirmed {
                            root.finish_close_pane(tab_id, pane, window, cx);
                        } else {
                            root.closing_panes.remove(&pane);
                        }
                    });
                })
                .detach();
            });
        })
        .detach();
    }
    pub(crate) fn finish_close_pane(
        &mut self,
        tab_id: u64,
        pane: PaneId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.closing_panes.remove(&pane);
        let Some(index) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return;
        };
        let tab = &mut self.tabs[index];
        if !tab.panes.contains_key(&pane) {
            return;
        }
        if tab.panes.len() == 1 {
            self.close_tab(index, window, cx);
            return;
        }
        if tab.layout.remove(pane).is_ok() {
            tab.panes.remove(&pane);
            tab.pane_names.remove(&pane);
            tab.pane_numbers.remove(&pane);
            tab.maximized = false;
            if tab.focused == pane {
                tab.focused = tab.layout.first_pane();
            }
            if self.rename_pane.as_ref().is_some_and(|(id, _)| *id == pane) {
                self.rename_pane = None;
            }
            self.resize_panes(window, cx);
            self.focus_active(window, cx);
            cx.notify();
        }
    }
    pub(crate) fn cycle_pane(
        &mut self,
        backwards: bool,
        swap: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        let panes = tab.pane_order();
        if panes.len() < 2 {
            return;
        }
        let Some(index) = panes.iter().position(|id| *id == tab.focused) else {
            return;
        };
        let next = if backwards {
            (index + panes.len() - 1) % panes.len()
        } else {
            (index + 1) % panes.len()
        };
        let target = panes[next];
        if swap {
            let _ = tab.layout.swap_panes(tab.focused, target);
        } else {
            tab.focused = target;
        }
        self.focus_active(window, cx);
        cx.notify();
    }
    pub(crate) fn resize_pane(&mut self, amount: f32, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(self.active)
            && tab.layout.resize_pane(tab.focused, amount).is_ok()
        {
            self.resize_panes(window, cx);
            cx.notify();
        }
    }
    pub(crate) fn pane_to_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        if tab.panes.len() < 2 || !tab.panes.contains_key(&tab.focused) {
            return;
        }
        let pane = tab.focused;
        if tab.layout.remove(pane).is_err() {
            return;
        }
        let Some(view) = tab.panes.remove(&pane) else {
            return;
        };
        let pane_name = tab.pane_names.remove(&pane);
        tab.pane_numbers.remove(&pane);
        tab.focused = tab.layout.first_pane();
        tab.maximized = false;
        let id = self.next_id;
        self.next_id += 1;
        let number = self.next_tab_number;
        self.next_tab_number += 1;
        self.tabs.push(Tab {
            id,
            name: None,
            number,
            layout: Layout::Pane {
                pane_id: pane,
                session_id: SessionId(pane.0),
                session: SessionDescriptor::default(),
            },
            focused: pane,
            maximized: false,
            panes: [(pane, view)].into(),
            pane_names: pane_name.map(|name| (pane, name)).into_iter().collect(),
            next_pane_number: 2,
            pane_numbers: [(pane, 1)].into(),
        });
        self.active = self.tabs.len() - 1;
        self.focus_active(window, cx);
        cx.notify();
    }
}
