use super::*;
use gpui::{AnyElement, Div, SharedString};
use gpui_component::input::Input;
use mokkaterm_config::shortcuts as keymap;

impl Root {
    pub(crate) fn rebuild_bindings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.bindings = std::rc::Rc::new(Bindings::new(&self.preferences));
        app_menu::install(cx, &self.bindings);
        self.sync_views(window, cx);
        self.save_preferences(window, cx);
    }

    pub(crate) fn start_capture(
        &mut self,
        id: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ui.capturing = Some(id);
        self.ui.message = None;
        self.focus.focus(window);
        cx.notify();
    }

    /// Record the next key press as the shortcut being edited. Returns whether
    /// the key press was consumed.
    pub(crate) fn capture_shortcut(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(id) = self.ui.capturing else {
            return false;
        };
        let key = &event.keystroke;
        if key.key == "escape" && !key.modifiers.modified() {
            self.ui.capturing = None;
            cx.notify();
            return true;
        }
        let mac = cfg!(target_os = "macos");
        let Some(chord) = bindings::chord_from_keystroke(key) else {
            self.ui.message = Some(t("shortcuts.error.unsupported_key").into());
            cx.notify();
            return true;
        };
        if !chord.is_valid_binding() {
            self.ui.message = Some(
                if mac {
                    t("shortcuts.error.needs_modifier.mac")
                } else {
                    t("shortcuts.error.needs_modifier.other")
                }
                .into(),
            );
            cx.notify();
            return true;
        }
        if let Some(other) = keymap::conflict(&self.preferences.shortcuts, mac, id, &chord) {
            self.ui.message = Some(tr(
                "shortcuts.error.conflict",
                &[
                    ("keys", &chord.display(mac)),
                    ("action", t(&format!("action.{}", other.id))),
                ],
            ));
            cx.notify();
            return true;
        }
        let spec = keymap::action(id);
        let is_default = spec.is_some_and(|s| s.defaults(mac) == vec![chord.clone()]);
        if is_default {
            self.preferences.shortcuts.remove(id);
        } else {
            self.preferences
                .shortcuts
                .insert(id.into(), chord.to_config());
        }
        self.ui.capturing = None;
        self.ui.message = None;
        self.rebuild_bindings(window, cx);
        true
    }

    pub(crate) fn reset_shortcut(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.preferences.shortcuts.remove(id).is_some() {
            self.ui.message = None;
            self.rebuild_bindings(window, cx);
        }
    }

    pub(crate) fn reset_all_shortcuts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.preferences.shortcuts.is_empty() {
            self.preferences.shortcuts.clear();
            self.ui.message = None;
            self.ui.capturing = None;
            self.rebuild_bindings(window, cx);
        }
    }

    pub(crate) fn render_shortcuts_page(&mut self, c: Chrome, cx: &mut Context<Self>) -> Div {
        let mac = cfg!(target_os = "macos");
        let query = self.ui.search.read(cx).value().trim().to_lowercase();
        let effective = keymap::effective(&self.preferences.shortcuts, mac);

        let mut page = div().flex().flex_col().gap_6();
        page = page.child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .w(px(320.))
                        .child(Input::new(&self.ui.search).cleanable(true)),
                )
                .child(
                    small_button("shortcuts-reset-all", t("shortcuts.reset_all"), c).on_click(
                        cx.listener(|root, _, window, cx| root.reset_all_shortcuts(window, cx)),
                    ),
                ),
        );
        if let Some(message) = &self.ui.message {
            page = page.child(error_note(message, c));
        }
        let mut shown = 0;
        let mut groups: Vec<&str> = Vec::new();
        for (spec, _) in &effective {
            if !groups.contains(&spec.group) {
                groups.push(spec.group);
            }
        }
        for group in groups {
            let mut list: Vec<AnyElement> = Vec::new();
            let mut count = 0;
            for (spec, chords) in effective.iter().filter(|(s, _)| s.group == group) {
                let display = chords
                    .iter()
                    .map(|chord| chord.display(mac))
                    .collect::<Vec<_>>()
                    .join("   ·   ");
                let label = t(&format!("action.{}", spec.id));
                let haystack = format!(
                    "{label} {} {display} {}",
                    t(&format!("group.{}", spec.group)),
                    spec.id
                )
                .to_lowercase();
                if !query.is_empty() && !haystack.contains(&query) {
                    continue;
                }
                count += 1;
                let id: &'static str = spec.id;
                let capturing = self.ui.capturing == Some(id);
                let overridden = self.preferences.shortcuts.contains_key(id);
                let pill = div()
                    .id(SharedString::from(format!("shortcut-{id}")))
                    .min_w(px(150.))
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .text_size(px(13.))
                    .flex()
                    .justify_center()
                    .bg(rgb(if capturing { c.selected } else { c.bar }))
                    .border_1()
                    .border_color(rgb(if capturing { c.accent } else { c.border }))
                    .text_color(rgb(if capturing { c.accent } else { c.text }))
                    .child(if capturing {
                        t("shortcuts.capturing").to_owned()
                    } else {
                        display
                    })
                    .on_click(
                        cx.listener(move |root, _, window, cx| root.start_capture(id, window, cx)),
                    );
                let mut row = div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .py_2()
                    .child(div().flex_1().text_size(px(13.)).child(label))
                    .child(pill);
                row = row.child(
                    div()
                        .w(px(84.))
                        .flex()
                        .justify_end()
                        .when(overridden, |slot| {
                            slot.child(
                                small_button(
                                    SharedString::from(format!("shortcut-reset-{id}")),
                                    t("shortcuts.reset"),
                                    c,
                                )
                                .on_click(cx.listener(
                                    move |root, _, window, cx| root.reset_shortcut(id, window, cx),
                                )),
                            )
                        }),
                );
                list.push(row.into_any_element());
            }
            if count > 0 {
                shown += count;
                page = page.child(self::group(t(&format!("group.{group}")), list, c));
            }
        }
        // Fixed shortcuts, for reference.
        let mut fixed: Vec<AnyElement> = Vec::new();
        let mut fixed_count = 0;
        for (id, mac_keys, other_keys) in keymap::FIXED {
            let keys = if mac { *mac_keys } else { *other_keys };
            let label = t(&format!("fixed.{id}"));
            let haystack = format!("{label} {keys} {}", t("shortcuts.fixed.title")).to_lowercase();
            if !query.is_empty() && !haystack.contains(&query) {
                continue;
            }
            fixed_count += 1;
            fixed.push(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .py_2()
                    .text_size(px(13.))
                    .child(div().flex_1().text_color(rgb(c.muted)).child(label))
                    .child(
                        div()
                            .min_w(px(150.))
                            .px_3()
                            .py_2()
                            .flex()
                            .justify_center()
                            .text_size(px(13.))
                            .text_color(rgb(c.muted))
                            .child(keys),
                    )
                    .child(div().w(px(84.)))
                    .into_any_element(),
            );
        }
        if fixed_count > 0 {
            shown += fixed_count;
            page = page.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self::group(t("shortcuts.fixed.title"), fixed, c))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(c.muted))
                            .child(t("shortcuts.fixed.help")),
                    ),
            );
        }
        if shown == 0 {
            page = page.child(
                div()
                    .py_4()
                    .text_color(rgb(c.muted))
                    .child(t("shortcuts.empty")),
            );
        }
        page
    }
}
