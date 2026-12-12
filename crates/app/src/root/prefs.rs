use crate::*;

impl Root {
    pub(crate) fn toggle_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings = !self.settings;
        self.opacity_drag = None;
        self.opacity_focused = false;
        self.reset_settings_ui();
        if self.settings {
            self.sync_component_theme(window, cx);
        }
        self.mode = CommandMode::Normal;
        self.focus_active(window, cx);
        cx.notify();
    }
    pub(crate) fn change_font_size(
        &mut self,
        delta: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let size = stepped_font_size(self.preferences.appearance.font_size, delta);
        if (size - self.preferences.appearance.font_size).abs() < f32::EPSILON {
            return;
        }
        self.preferences.appearance.font_size = size;
        for tab in &self.tabs {
            for view in tab.panes.values() {
                view.update(cx, |view, cx| view.set_font_size(size, cx));
            }
        }
        self.save_preferences(window, cx);
    }
    pub(crate) fn set_opacity(
        &mut self,
        opacity: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let opacity = (opacity.clamp(0.5, 1.0) * 100.).round() / 100.;
        if (self.preferences.appearance.background_opacity - opacity).abs() < 0.0001 {
            return;
        }
        self.preferences.appearance.background_opacity = opacity;
        for tab in &self.tabs {
            for view in tab.panes.values() {
                view.update(cx, |view, cx| {
                    view.preferences.appearance.background_opacity = opacity;
                    cx.notify();
                });
            }
        }
        self.save_preferences(window, cx);
    }
    pub(crate) fn opacity_from_pointer(
        &mut self,
        x: gpui::Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(bounds) = self.opacity_drag {
            let width = f32::from(bounds.size.width);
            if width > 0. {
                let fraction = (f32::from(x - bounds.origin.x) / width).clamp(0., 1.);
                self.set_opacity(0.5 + fraction * 0.5, window, cx);
            }
        }
    }
    pub(crate) fn save_preferences(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.error = None;
        let generation = self
            .save_generation
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            + 1;
        let latest = self.save_generation.clone();
        let lock = self.save_lock.clone();
        let prefs = self.preferences.clone();
        let path = self.path.clone();
        let save = cx.background_spawn(async move {
            let _guard = lock
                .lock()
                .map_err(|_| anyhow::anyhow!("settings lock poisoned"))?;
            if latest.load(std::sync::atomic::Ordering::SeqCst) == generation {
                prefs.save(&path)?;
            }
            Ok::<(), anyhow::Error>(())
        });
        cx.spawn_in(window, async move |root, cx| {
            if let Err(e) = save.await {
                let _ = root.update_in(cx, |root, _, cx| {
                    root.error = Some(tr("error.save_settings", &[("error", &format!("{e:#}"))]));
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }
}
