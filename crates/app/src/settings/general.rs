use super::*;
use gpui::{AnyElement, Div};
use gpui_component::input::{Input, InputState};

impl Root {
    pub(crate) fn set_general(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut mokkaterm_config::General),
    ) {
        change(&mut self.preferences.general);
        self.sync_views(window, cx);
        self.save_preferences(window, cx);
    }

    pub(crate) fn apply_font_family(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.ui.font_input.read(cx).value().trim().to_owned();
        let family = if typed.is_empty() {
            "auto".to_owned()
        } else {
            typed.clone()
        };
        if typed.is_empty() {
            let input = self.ui.font_input.clone();
            input.update(cx, |state, cx| state.set_value("auto", window, cx));
        }
        if family == self.preferences.appearance.font_family {
            return;
        }
        self.preferences.appearance.font_family = family.clone();
        for tab in &self.tabs {
            for view in tab.panes.values() {
                view.update(cx, |view, cx| view.set_font_family(&family, cx));
            }
        }
        self.save_preferences(window, cx);
    }

    pub(crate) fn apply_shell(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let read = |input: &Entity<InputState>, cx: &Context<Self>| {
            input.read(cx).value().trim().to_owned()
        };
        let program = read(&self.ui.shell_program, cx);
        let args = read(&self.ui.shell_args, cx);
        let directory = read(&self.ui.shell_directory, cx);
        let expand = |text: &str| -> std::path::PathBuf {
            let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
            match (text.strip_prefix("~/"), text == "~", home) {
                (Some(rest), _, Some(home)) => home.join(rest),
                (_, true, Some(home)) => home,
                _ => text.into(),
            }
        };
        let mut shell = self.preferences.shell.clone();
        shell.program = (!program.is_empty()).then(|| expand(&program));
        shell.args = args.split_whitespace().map(str::to_owned).collect();
        shell.directory = (!directory.is_empty()).then(|| expand(&directory));
        if shell == self.preferences.shell {
            return;
        }
        let failure = if let Some(path) = shell
            .program
            .as_ref()
            .filter(|p| p.components().count() > 1 && !p.is_file())
        {
            Some(tr(
                "terminal.shell.error.program",
                &[("path", &path.display().to_string())],
            ))
        } else if let Some(path) = shell.directory.as_ref().filter(|p| !p.is_dir()) {
            Some(tr(
                "terminal.shell.error.directory",
                &[("path", &path.display().to_string())],
            ))
        } else {
            let backup = std::mem::replace(&mut self.preferences.shell, shell);
            match self.preferences.validate() {
                Ok(()) => None,
                Err(error) => {
                    self.preferences.shell = backup;
                    Some(format!("{error:#}"))
                }
            }
        };
        self.ui.shell_error = failure;
        if self.ui.shell_error.is_none() {
            self.save_preferences(window, cx);
        }
        cx.notify();
    }

    pub(crate) fn set_option_as_alt(
        &mut self,
        value: mokkaterm_config::OptionAsAlt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.preferences.terminal.option_as_alt != value {
            self.preferences.terminal.option_as_alt = value;
            self.sync_views(window, cx);
            self.save_preferences(window, cx);
        }
    }

    /// What the Option key does: type its characters, act as Meta, or decide per key.
    fn option_row(&self, c: Chrome, cx: &mut Context<Self>) -> AnyElement {
        use mokkaterm_config::OptionAsAlt;
        let mut options = segmented(c);
        for (id, label, value) in [
            ("option-auto", t("terminal.option.auto"), OptionAsAlt::Auto),
            (
                "option-always",
                t("terminal.option.always"),
                OptionAsAlt::Always,
            ),
            (
                "option-never",
                t("terminal.option.never"),
                OptionAsAlt::Never,
            ),
        ] {
            let active = self.preferences.terminal.option_as_alt == value;
            options = options.child(segment(id, label, active, c).on_click(
                cx.listener(move |root, _, window, cx| root.set_option_as_alt(value, window, cx)),
            ));
        }
        setting_row(
            t("terminal.option.title"),
            t("terminal.option.help"),
            options,
            false,
            c,
        )
        .into_any_element()
    }

    pub(crate) fn change_scrollback(
        &mut self,
        delta: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let lines = (self.preferences.terminal.scrollback as i64 + delta).clamp(0, 10_000) as usize;
        if lines != self.preferences.terminal.scrollback {
            self.preferences.terminal.scrollback = lines;
            self.save_preferences(window, cx);
        }
    }

    /// A row that switches a flag; the whole row is the click target. A
    /// `nested` row depends on the one above and is inert while `enabled` is off.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn flag_row(
        &self,
        id: &'static str,
        title: &str,
        help: &str,
        on: bool,
        enabled: bool,
        nested: bool,
        set: fn(&mut mokkaterm_config::General, bool),
        c: Chrome,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row = div()
            .id(id)
            .when(!enabled, |d| d.opacity(0.5))
            .when(enabled, |d| {
                d.cursor_pointer()
                    .hover(move |s| s.bg(rgb(mix(c.bar, c.text, 0.05))))
                    .on_click(cx.listener(move |root, _, window, cx| {
                        root.set_general(window, cx, |general| set(general, !on))
                    }))
            })
            .child(setting_row(title, help, switch(on, c), nested, c));
        row.into_any_element()
    }

    /// The choice of what tabs that were never renamed are called.
    fn tab_names_row(&self, c: Chrome, cx: &mut Context<Self>) -> AnyElement {
        use mokkaterm_config::TabNames;
        let mut options = segmented(c);
        for (id, label, value) in [
            (
                "tab-names-number",
                t("general.tab_names.by_number"),
                TabNames::Number,
            ),
            (
                "tab-names-directory",
                t("general.tab_names.by_directory"),
                TabNames::Directory,
            ),
            (
                "tab-names-title",
                t("general.tab_names.by_title"),
                TabNames::Title,
            ),
        ] {
            let active = self.preferences.general.tab_names == value;
            options = options.child(segment(id, label, active, c).on_click(cx.listener(
                move |root, _, window, cx| root.set_general(window, cx, |g| g.tab_names = value),
            )));
        }
        setting_row(
            t("general.tab_names.title"),
            t("general.tab_names.help"),
            options,
            false,
            c,
        )
        .into_any_element()
    }

    pub(crate) fn render_general_page(&mut self, c: Chrome, cx: &mut Context<Self>) -> Div {
        let g = self.preferences.general.clone();
        let closing = vec![
            self.flag_row(
                "flag-close-running",
                t("general.close_running.title"),
                t("general.close_running.help"),
                g.confirm_close_running,
                true,
                false,
                |g, v| g.confirm_close_running = v,
                c,
                cx,
            ),
            self.flag_row(
                "flag-close-always",
                t("general.close_always.title"),
                t("general.close_always.help"),
                g.confirm_close_always,
                g.confirm_close_running,
                true,
                |g, v| g.confirm_close_always = v,
                c,
                cx,
            ),
            self.flag_row(
                "flag-quit-running",
                t("general.quit_running.title"),
                t("general.quit_running.help"),
                g.confirm_quit_running,
                true,
                false,
                |g, v| g.confirm_quit_running = v,
                c,
                cx,
            ),
        ];
        let clipboard = vec![
            self.flag_row(
                "flag-review-paste",
                t("general.review_paste.title"),
                t("general.review_paste.help"),
                g.review_paste,
                true,
                false,
                |g, v| g.review_paste = v,
                c,
                cx,
            ),
            self.flag_row(
                "flag-review-paste-multiline",
                t("general.review_paste_multiline.title"),
                t("general.review_paste_multiline.help"),
                g.review_paste_multiline_only,
                g.review_paste,
                true,
                |g, v| g.review_paste_multiline_only = v,
                c,
                cx,
            ),
            self.flag_row(
                "flag-copy-on-select",
                t("general.copy_on_select.title"),
                t("general.copy_on_select.help"),
                g.copy_on_select,
                true,
                false,
                |g, v| g.copy_on_select = v,
                c,
                cx,
            ),
            self.flag_row(
                "flag-clipboard-write",
                t("general.clipboard_write.title"),
                t("general.clipboard_write.help"),
                g.allow_clipboard_write,
                true,
                false,
                |g, v| g.allow_clipboard_write = v,
                c,
                cx,
            ),
        ];
        let behavior = vec![
            self.flag_row(
                "flag-restore-session",
                t("general.restore_session.title"),
                t("general.restore_session.help"),
                g.restore_session,
                true,
                false,
                |g, v| g.restore_session = v,
                c,
                cx,
            ),
            self.flag_row(
                "flag-scroll-on-input",
                t("general.scroll_on_input.title"),
                t("general.scroll_on_input.help"),
                g.scroll_on_input,
                true,
                false,
                |g, v| g.scroll_on_input = v,
                c,
                cx,
            ),
            self.flag_row(
                "flag-bell",
                t("general.bell.title"),
                t("general.bell.help"),
                g.bell_attention,
                true,
                false,
                |g, v| g.bell_attention = v,
                c,
                cx,
            ),
            self.tab_names_row(c, cx),
            self.flag_row(
                "flag-new-tab-after",
                t("general.new_tab_after.title"),
                t("general.new_tab_after.help"),
                g.new_tab_after_current,
                true,
                false,
                |g, v| g.new_tab_after_current = v,
                c,
                cx,
            ),
        ];
        let shell = vec![
            self.flag_row(
                "flag-inherit-directory",
                t("general.inherit_directory.title"),
                t("general.inherit_directory.help"),
                g.inherit_directory,
                true,
                false,
                |g, v| g.inherit_directory = v,
                c,
                cx,
            ),
            self.flag_row(
                "flag-long-commands",
                t("general.long_commands.title"),
                t("general.long_commands.help"),
                g.mark_long_commands,
                true,
                false,
                |g, v| g.mark_long_commands = v,
                c,
                cx,
            ),
        ];
        let master = g.agent_notifications;
        let notifications = vec![
            self.flag_row(
                "flag-agent-notifications",
                t("general.notifications.title"),
                t("general.notifications.help"),
                g.agent_notifications,
                true,
                false,
                |g, v| g.agent_notifications = v,
                c,
                cx,
            ),
            self.flag_row(
                "flag-notify-tab",
                t("general.notify_tab.title"),
                t("general.notify_tab.help"),
                g.notify_tab,
                master,
                true,
                |g, v| g.notify_tab = v,
                c,
                cx,
            ),
            self.flag_row(
                "flag-notify-dock",
                t("general.notify_dock.title"),
                t("general.notify_dock.help"),
                g.notify_dock,
                master,
                true,
                |g, v| g.notify_dock = v,
                c,
                cx,
            ),
            self.flag_row(
                "flag-notify-system",
                t("general.notify_system.title"),
                t("general.notify_system.help"),
                g.notify_system,
                master,
                true,
                |g, v| g.notify_system = v,
                c,
                cx,
            ),
        ];
        let updates = div()
            .id("flag-updates")
            .cursor_pointer()
            .hover(move |s| s.bg(rgb(mix(c.bar, c.text, 0.05))))
            .on_click(cx.listener(|root, _, window, cx| {
                let enabled = !root.preferences.updates.check;
                root.set_update_checks(enabled, window, cx)
            }))
            .child(setting_row(
                t("general.updates.title"),
                t("updates.help"),
                switch(self.preferences.updates.check, c),
                false,
                c,
            ))
            .into_any_element();
        let checks = self.preferences.updates.check;
        let install_on_quit = div()
            .id("flag-install-on-quit")
            .when(!checks, |d| d.opacity(0.5))
            .when(checks, |d| {
                d.cursor_pointer()
                    .hover(move |s| s.bg(rgb(mix(c.bar, c.text, 0.05))))
                    .on_click(cx.listener(|root, _, window, cx| {
                        let enabled = !root.preferences.updates.install_on_quit;
                        root.set_install_on_quit(enabled, window, cx)
                    }))
            })
            .child(setting_row(
                t("general.install_on_quit.title"),
                t("general.install_on_quit.help"),
                switch(self.preferences.updates.install_on_quit, c),
                true,
                c,
            ))
            .into_any_element();
        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(group(t("general.group.closing"), closing, c))
            .child(group(t("general.group.clipboard"), clipboard, c))
            .child(group(t("general.group.behavior"), behavior, c))
            .child(group(t("general.group.shell"), shell, c))
            .child(group(t("general.group.notifications"), notifications, c))
            .child(group(
                t("general.group.updates"),
                vec![updates, install_on_quit],
                c,
            ))
    }

    pub(crate) fn render_terminal_page(&mut self, c: Chrome, cx: &mut Context<Self>) -> Div {
        let size = self.preferences.appearance.font_size;
        let available = cx.text_system().all_font_names();
        let using = choose_font(&self.preferences.appearance.font_family, &available);
        let family = block_row(
            t("terminal.font_family.title"),
            t("terminal.font_family.help"),
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(div().w(px(300.)).child(Input::new(&self.ui.font_input)))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(c.muted))
                        .child(tr("terminal.font_family.using", &[("font", &using)])),
                ),
            c,
        )
        .into_any_element();
        let font_size = setting_row(
            t("terminal.font_size.title"),
            t("terminal.font_size.help"),
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    stepper_button("font-size-down", "−", size > MIN_FONT_SIZE, c).on_click(
                        cx.listener(|root, _, window, cx| {
                            root.change_font_size(-FONT_STEP, window, cx)
                        }),
                    ),
                )
                .child(stepper_value(format!("{size:.0} pt"), 48.))
                .child(
                    stepper_button("font-size-up", "+", size < MAX_FONT_SIZE, c).on_click(
                        cx.listener(|root, _, window, cx| {
                            root.change_font_size(FONT_STEP, window, cx)
                        }),
                    ),
                ),
            false,
            c,
        )
        .into_any_element();

        let lines = self.preferences.terminal.scrollback;
        let scrollback = setting_row(
            t("terminal.scrollback.title"),
            t("terminal.scrollback.help"),
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    stepper_button("scrollback-down", "−", lines > 0, c).on_click(cx.listener(
                        |root, _, window, cx| root.change_scrollback(-1_000, window, cx),
                    )),
                )
                .child(stepper_value(
                    tr(
                        "terminal.scrollback.value",
                        &[("lines", &group_digits(lines))],
                    ),
                    104.,
                ))
                .child(
                    stepper_button("scrollback-up", "+", lines < 10_000, c).on_click(
                        cx.listener(|root, _, window, cx| {
                            root.change_scrollback(1_000, window, cx)
                        }),
                    ),
                ),
            false,
            c,
        )
        .into_any_element();

        let field = |input: &Entity<InputState>| div().w(px(300.)).child(Input::new(input));
        let shell_rows = vec![
            setting_row(
                t("terminal.shell.program.title"),
                t("terminal.shell.program.help"),
                field(&self.ui.shell_program),
                false,
                c,
            )
            .into_any_element(),
            setting_row(
                t("terminal.shell.args.title"),
                t("terminal.shell.args.help"),
                field(&self.ui.shell_args),
                false,
                c,
            )
            .into_any_element(),
            setting_row(
                t("terminal.shell.directory.title"),
                t("terminal.shell.directory.help"),
                field(&self.ui.shell_directory),
                false,
                c,
            )
            .into_any_element(),
        ];
        let note = if self.preferences.default_profile.is_some() {
            t("terminal.shell.profile_note")
        } else {
            t("terminal.shell.note")
        };
        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(group(t("terminal.group.font"), vec![family, font_size], c))
            .child(group(t("terminal.group.history"), vec![scrollback], c))
            .child(group(
                t("terminal.group.keyboard"),
                vec![self.option_row(c, cx)],
                c,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(group(t("terminal.group.shell"), shell_rows, c))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(c.muted))
                            .child(note),
                    )
                    .when_some(self.ui.shell_error.clone(), |d, message| {
                        d.child(error_note(&message, c))
                    }),
            )
    }
}
