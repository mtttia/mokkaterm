use crate::*;

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = resolved_theme(self.preferences.appearance.theme, window.appearance());
        let chrome = terminal_palette(theme, &self.preferences).chrome();
        let Chrome {
            bg,
            bar,
            text,
            muted,
            selected,
            accent,
            border,
        } = chrome;
        let mut tabs = div()
            .id("tab-scroll")
            .flex()
            .items_center()
            .h_full()
            .flex_1()
            .min_w_0()
            .overflow_x_scroll()
            .track_scroll(&self.tab_scroll);
        let reduce_motion = !self.busy_tabs.is_empty() && reduce_motion();
        for (index, tab) in self.tabs.iter().enumerate() {
            let selected_tab = !self.settings && index == self.active;
            let busy = self.busy_tabs.get(&tab.id).copied();
            tabs = tabs.child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .h_full()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_1()
                            .child(
                                div()
                                    .id(("tab", tab.id))
                                    .px_3()
                                    .cursor_pointer()
                                    .max_w(px(180.))
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_size(px(12.))
                                    .text_color(rgb(if selected_tab { text } else { muted }))
                                    .when_some(busy, |label, started| {
                                        label.child(busy_mark(
                                            tab.id,
                                            started,
                                            accent,
                                            reduce_motion,
                                        ))
                                    })
                                    .child(if index == self.active {
                                        self.rename_tab.clone().unwrap_or_else(|| tab.name.clone())
                                    } else {
                                        tab.name.clone()
                                    })
                                    .on_click(cx.listener(move |root, _, window, cx| {
                                        root.select_tab(index, window, cx)
                                    })),
                            )
                            .child(
                                div()
                                    .id(("close-tab", tab.id))
                                    .px_2()
                                    .cursor_pointer()
                                    .text_size(px(14.))
                                    .text_color(rgb(muted))
                                    .child("×")
                                    .on_click(cx.listener(move |root, _, window, cx| {
                                        root.close_tab(index, window, cx)
                                    })),
                            ),
                    )
                    .child(div().h(px(2.)).w_full().bg(rgb(if selected_tab {
                        accent
                    } else {
                        bar
                    }))),
            );
        }
        let header = div()
            .h(px(TAB_BAR_HEIGHT))
            .flex_none()
            .w_full()
            .flex()
            .items_center()
            .bg(rgb(bar))
            .when(
                cfg!(target_os = "macos") && !window.is_fullscreen(),
                |header| header.child(div().w(px(78.)).h_full().flex_none()),
            )
            .child(tabs)
            .when(
                cfg!(target_os = "macos") && !window.is_fullscreen(),
                |header| {
                    header.child(
                        div()
                            .id("window-drag")
                            .w(px(64.))
                            .h_full()
                            .flex_none()
                            .on_mouse_down(MouseButton::Left, |_, _, _| drag_native_window()),
                    )
                },
            )
            .child(
                div()
                    .id("new-tab")
                    .flex_none()
                    .px_3()
                    .h_full()
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .gap_1()
                    .text_color(rgb(muted))
                    .child(
                        div()
                            .text_size(px(11.))
                            .child(self.bindings.label(GlobalShortcut::NewTab)),
                    )
                    .child(
                        div()
                            .text_size(px(17.))
                            .child(if self.starting { "…" } else { "+" }),
                    )
                    .on_click(cx.listener(|root, _, window, cx| root.new_tab(window, cx))),
            );
        let mut root = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .when(self.settings, |root| root.bg(rgb(bg)))
            .text_color(rgb(text))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_action(cx.listener(|root, _: &Quit, window, cx| {
                if root.request_quit(window, cx) {
                    cx.quit();
                }
            }))
            .on_mouse_move(cx.listener(|root, event: &MouseMoveEvent, window, cx| {
                if root.opacity_drag.is_some() && event.pressed_button == Some(MouseButton::Left) {
                    root.opacity_from_pointer(event.position.x, window, cx);
                }
                if event.pressed_button == Some(MouseButton::Left) {
                    root.color_from_pointer(event.position.x, window, cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|root, _, _, _| root.end_drag()),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|root, _, _, _| root.end_drag()),
            )
            .when(
                tab_bar_visible(
                    self.tabs.len(),
                    cfg!(target_os = "macos"),
                    window.is_fullscreen(),
                ),
                |root| root.child(header),
            );
        if self.settings {
            root = root.child(self.render_settings(chrome, window, cx));
        } else if let Some(tab) = self.tabs.get(self.active) {
            let mut region = div().relative().flex_1().w_full().overflow_hidden();
            let header_height = tab_bar_height(self.tabs.len(), window.is_fullscreen());
            for (id, bounds) in tab.placements(window, header_height) {
                if let Some(view) = tab.panes.get(&id) {
                    region = region.child(
                        div()
                            .id(("pane", id.0))
                            .absolute()
                            .left(px(bounds.x))
                            .top(px(bounds.y - header_height))
                            .w(px(bounds.width))
                            .h(px(bounds.height))
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .border_1()
                            .border_color(rgb(if tab.focused == id && tab.panes.len() > 1 {
                                accent
                            } else {
                                border
                            }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |root, _, window, cx| {
                                    root.focus_pane(id, window, cx)
                                }),
                            )
                            .when(tab.panes.len() > 1, |pane| {
                                let name = self
                                    .rename_pane
                                    .as_ref()
                                    .filter(|(pane_id, _)| *pane_id == id)
                                    .map(|(_, name)| name.clone())
                                    .unwrap_or_else(|| tab.pane_label(id));
                                pane.child(
                                    div()
                                        .h(px(PANE_TITLE_HEIGHT))
                                        .flex_none()
                                        .px_3()
                                        .text_size(px(12.))
                                        .text_color(rgb(if tab.focused == id {
                                            accent
                                        } else {
                                            muted
                                        }))
                                        .bg(rgb(bar))
                                        .child(name),
                                )
                            })
                            .child(view.clone()),
                    );
                }
            }
            root = root.child(region);
            if let Some(error) = &self.error {
                root = root.child(div().text_color(rgb(0xd7786c)).child(error.clone()));
            }
        }
        let mut status = div()
            .id("status-commands")
            .h(px(STATUS_BAR_HEIGHT))
            .flex_none()
            .px_3()
            .w_full()
            .flex()
            .items_center()
            .gap_1()
            .overflow_x_scroll()
            .bg(rgb(bar))
            .text_size(px(11.));
        let mode_labels = [
            self.bindings.label(GlobalShortcut::ModeTab),
            self.bindings.label(GlobalShortcut::ModePane),
            self.bindings.label(GlobalShortcut::ModeResize),
        ];
        let mut controls: Vec<(&str, &str, Option<StatusAction>)> = Vec::new();
        if self.settings {
            controls.push(("Esc", t("status.back"), Some(StatusAction::Key("escape"))));
        } else if self.rename_tab.is_some() || self.rename_pane.is_some() {
            status = status.child(div().flex_none().text_color(rgb(accent)).child(
                if self.rename_pane.is_some() {
                    t("status.rename_pane")
                } else {
                    t("status.rename_tab")
                },
            ));
            let name = self
                .rename_pane
                .as_ref()
                .filter(|_| {
                    self.tabs
                        .get(self.active)
                        .is_some_and(|tab| tab.panes.len() == 1)
                })
                .map(|(_, name)| name.clone())
                .or_else(|| {
                    self.rename_tab
                        .as_ref()
                        .filter(|_| self.tabs.len() == 1)
                        .cloned()
                });
            if let Some(name) = name {
                status = status.child(
                    div()
                        .flex_none()
                        .max_w(px(220.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_color(rgb(text))
                        .child(name),
                );
            }
            controls.extend([
                (
                    "Enter",
                    t("status.confirm"),
                    Some(StatusAction::Key("enter")),
                ),
                ("Esc", t("status.cancel"), Some(StatusAction::Key("escape"))),
            ]);
        } else {
            use StatusAction::{Key, Mode};
            match self.mode {
                CommandMode::Normal => {
                    controls.extend([
                        (
                            mode_labels[0].as_str(),
                            t("status.tab"),
                            Some(Mode(CommandMode::Tab)),
                        ),
                        (
                            mode_labels[1].as_str(),
                            t("status.panes"),
                            Some(Mode(CommandMode::Pane)),
                        ),
                        (
                            mode_labels[2].as_str(),
                            t("status.resize"),
                            Some(Mode(CommandMode::Resize)),
                        ),
                    ]);
                }
                CommandMode::Tab => controls.extend([
                    ("", t("status.mode.tab"), None),
                    ("n", t("status.new"), Some(Key("n"))),
                    ("", t("status.switch"), None),
                    ("←", "", Some(Key("left"))),
                    ("→", "", Some(Key("right"))),
                    ("", t("status.move_tab"), None),
                    ("h←", "", Some(Key("h"))),
                    ("l→", "", Some(Key("l"))),
                    ("", t("status.tab_to_pane"), None),
                    ("j←", "", Some(Key("j"))),
                    ("k→", "", Some(Key("k"))),
                    ("x", t("status.close"), Some(Key("x"))),
                    ("r", t("status.rename"), Some(Key("r"))),
                    ("Esc / Enter", t("status.exit"), Some(Key("escape"))),
                ]),
                CommandMode::Pane => controls.extend([
                    ("", t("status.mode.pane"), None),
                    ("n", t("status.new"), Some(Key("n"))),
                    ("", t("status.move"), None),
                    ("←", "", Some(Key("left"))),
                    ("↑", "", Some(Key("up"))),
                    ("↓", "", Some(Key("down"))),
                    ("→", "", Some(Key("right"))),
                    ("", t("status.focus"), None),
                    ("h←", "", Some(Key("h"))),
                    ("j↓", "", Some(Key("j"))),
                    ("k↑", "", Some(Key("k"))),
                    ("l→", "", Some(Key("l"))),
                    ("x", t("status.close"), Some(Key("x"))),
                    ("c", t("status.rename"), Some(Key("c"))),
                    ("t", t("status.to_tab"), Some(Key("t"))),
                    ("Esc / Enter", t("status.exit"), Some(Key("escape"))),
                ]),
                CommandMode::Resize => controls.extend([
                    ("", t("status.mode.resize"), None),
                    ("", t("status.grow"), None),
                    ("←", "", Some(Key("left"))),
                    ("↑", "", Some(Key("up"))),
                    ("↓", "", Some(Key("down"))),
                    ("→", "", Some(Key("right"))),
                    ("", t("status.shrink"), None),
                    ("h←", "", Some(Key("h"))),
                    ("j↓", "", Some(Key("j"))),
                    ("k↑", "", Some(Key("k"))),
                    ("l→", "", Some(Key("l"))),
                    ("", t("status.font"), None),
                    ("+", "", Some(Key("+"))),
                    ("-", "", Some(Key("-"))),
                    ("Esc / Enter", t("status.exit"), Some(Key("escape"))),
                ]),
            }
        }
        for (index, (key, label, action)) in controls.into_iter().enumerate() {
            if let Some(action) = action {
                status = status.child(
                    div()
                        .id(("status-action", index))
                        .h_full()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap_1()
                        .px_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .child(div().text_color(rgb(accent)).child(key.to_owned()))
                        .when(!label.is_empty(), |item| {
                            item.child(div().text_color(rgb(text)).child(label.to_owned()))
                        })
                        .on_click(cx.listener(move |root, _, window, cx| {
                            root.status_action(action, window, cx)
                        })),
                );
            } else {
                status = status.child(
                    div()
                        .flex_none()
                        .px_1()
                        .text_color(rgb(muted))
                        .child(label.to_owned()),
                );
            }
        }
        root = root.child(
            div()
                .h(px(STATUS_BAR_HEIGHT))
                .flex_none()
                .w_full()
                .flex()
                .items_center()
                .bg(rgb(bar))
                .child(status.flex_1().min_w_0())
                .when_some(self.updates.available.clone(), |bar, (version, _)| {
                    let ready = self.updates.ready().is_some();
                    bar.child(
                        div()
                            .id("update-available")
                            .flex_none()
                            .px_2()
                            .h_full()
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .text_size(px(11.))
                            .text_color(rgb(accent))
                            .child(tr(
                                if ready {
                                    "status.update_ready"
                                } else {
                                    "status.update"
                                },
                                &[("version", &version)],
                            ))
                            .on_click(cx.listener(|root, _, window, cx| {
                                root.open_update_notice(window, cx)
                            })),
                    )
                })
                .child(
                    div()
                        .id("settings")
                        .flex_none()
                        .px_3()
                        .h_full()
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .gap_1()
                        .text_color(rgb(if self.settings { accent } else { muted }))
                        .child(
                            div()
                                .text_size(px(11.))
                                .child(self.bindings.label(GlobalShortcut::Settings)),
                        )
                        .child(div().text_size(px(17.)).child("⚙"))
                        .on_click(
                            cx.listener(|root, _, window, cx| root.toggle_settings(window, cx)),
                        ),
                ),
        );
        if let Some(dialog) = &self.paste_dialog {
            let source = dialog.source.read(cx);
            let palette = terminal_palette(source.system_theme, &source.preferences);
            let modal = div()
                .id("paste-overlay")
                .key_context("MokkaPaste")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .on_action(
                    cx.listener(|root, _: &Confirm, window, cx| root.confirm_paste(window, cx)),
                )
                .on_action(
                    cx.listener(|root, _: &gpui_component::input::Escape, window, cx| {
                        root.close_paste_dialog(window, cx)
                    }),
                )
                .bg(gpui::rgba(0x00000099))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .id("paste-dialog")
                        .w(px(640.))
                        .max_w(gpui::relative(0.9))
                        .max_h(gpui::relative(0.85))
                        .flex()
                        .flex_col()
                        .gap_3()
                        .p_5()
                        .rounded_lg()
                        .border_1()
                        .border_color(rgb(border))
                        .bg(rgb(bar))
                        .text_color(rgb(text))
                        .child(div().text_size(px(18.)).child(t("paste.title")))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(muted))
                                .child(t("paste.help")),
                        )
                        .child(
                            div()
                                .w_full()
                                .max_h(gpui::relative(0.55))
                                .bg(rgb(palette.background))
                                .border_1()
                                .border_color(rgb(border))
                                .child(
                                    gpui_component::input::Input::new(&dialog.editor)
                                        .appearance(false)
                                        .h(px(220.)),
                                ),
                        )
                        .when_some(dialog.error.clone(), |d, error| {
                            d.child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(0xd7786c))
                                    .child(error),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .items_center()
                                .gap_3()
                                .child(div().text_size(px(11.)).text_color(rgb(muted)).child(
                                    if cfg!(target_os = "macos") {
                                        t("paste.hint.mac")
                                    } else {
                                        t("paste.hint.other")
                                    },
                                ))
                                .child(
                                    div()
                                        .flex()
                                        .gap_2()
                                        .child(
                                            div()
                                                .id("paste-cancel")
                                                .px_4()
                                                .py_2()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .bg(rgb(selected))
                                                .child(t("paste.cancel"))
                                                .on_click(cx.listener(|root, _, window, cx| {
                                                    root.close_paste_dialog(window, cx)
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id("paste-confirm")
                                                .px_4()
                                                .py_2()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .bg(rgb(accent))
                                                .text_color(rgb(bg))
                                                .child(t("paste.confirm"))
                                                .on_click(cx.listener(|root, _, window, cx| {
                                                    root.confirm_paste(window, cx)
                                                })),
                                        ),
                                ),
                        ),
                );
            root = root.child(modal);
        }
        root
    }
}
