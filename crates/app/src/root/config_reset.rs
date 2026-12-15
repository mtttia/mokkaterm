//! A configuration file that cannot be read, found at start-up: the app opens with the
//! factory settings and no shell, and asks whether to reset the file or to quit. Nothing
//! is deleted: resetting moves the file aside (see `Preferences::reset_file`).

use crate::*;

impl Root {
    /// Ask what to do about the unreadable configuration, if there is one.
    pub(crate) fn prompt_config_reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(problem) = self.config_problem.clone() else {
            return;
        };
        let detail = format!(
            "{}\n\n{problem}\n\n{}",
            tr(
                "config.corrupt.intro",
                &[("path", &self.path.display().to_string())]
            ),
            t("config.corrupt.outro"),
        );
        let answer = window.prompt(
            gpui::PromptLevel::Critical,
            t("config.corrupt.title"),
            Some(&detail),
            &[t("config.corrupt.reset"), t("config.corrupt.quit")],
            cx,
        );
        cx.spawn_in(window, async move |root, cx| {
            // Closing the alert any other way than the reset button leaves the app.
            let reset = matches!(answer.await, Ok(0));
            let _ = root.update_in(cx, |root, window, cx| {
                if reset {
                    root.reset_config(window, cx);
                } else {
                    cx.quit();
                }
            });
        })
        .detach();
    }

    /// Put the unreadable file aside, go on with the factory settings and open the first tab.
    fn reset_config(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match Preferences::reset_file(&self.path) {
            Ok(_) => {
                self.config_problem = None;
                self.new_tab(window, cx);
            }
            Err(error) => {
                // Say why it did not work and ask again: the app has nothing to show yet.
                self.config_problem = Some(format!("{error:#}"));
                self.prompt_config_reset(window, cx);
            }
        }
    }
}
