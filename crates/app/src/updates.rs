//! Update notices: a background check against the signed release manifest, a
//! status-bar link when a newer release exists and the About settings page.
use super::*;
use crate::settings::{button, card, setting_row};
use gpui::Div;
use mokkaterm_update::{Endpoints, PUBLIC_KEY, Update, check, current_version};

/// Gap between automatic checks while the app stays open.
const CHECK_INTERVAL: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CheckState {
    Idle,
    Checking,
    UpToDate,
    Failed(String),
}

pub(crate) struct UpdateState {
    /// `(version, release page)` of a newer release, once one was found.
    pub(crate) available: Option<(String, String)>,
    pub(crate) check: CheckState,
}
impl UpdateState {
    pub(crate) fn new() -> Self {
        Self {
            available: None,
            check: CheckState::Idle,
        }
    }
}

/// Short, single-line text for an error shown in the settings page.
fn short_error(error: &anyhow::Error) -> String {
    let text = format!("{error:#}").replace('\n', " ");
    match text.char_indices().nth(160) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

fn run_check() -> anyhow::Result<Option<Update>> {
    check(current_version(), Endpoints::GITHUB, PUBLIC_KEY)
}

impl Root {
    /// Check at startup and then every day while the app is open, as long as
    /// the preference is on. Development builds never check by themselves.
    pub(crate) fn start_update_checks(&mut self, cx: &mut Context<Self>) {
        if cfg!(debug_assertions) {
            return;
        }
        cx.spawn(async move |root, cx| {
            loop {
                let Ok(enabled) = root.update(cx, |root, _| {
                    root.preferences.updates.check && root.updates.check != CheckState::Checking
                }) else {
                    return;
                };
                if enabled {
                    let result = cx.background_executor().spawn(async { run_check() }).await;
                    if root
                        .update(cx, |root, cx| root.finish_update_check(result, false, cx))
                        .is_err()
                    {
                        return;
                    }
                }
                cx.background_executor().timer(CHECK_INTERVAL).await;
            }
        })
        .detach();
    }

    /// The "Check now" button.
    pub(crate) fn check_for_updates_now(&mut self, cx: &mut Context<Self>) {
        if self.updates.check == CheckState::Checking {
            return;
        }
        self.updates.check = CheckState::Checking;
        cx.notify();
        cx.spawn(async move |root, cx| {
            let result = cx.background_executor().spawn(async { run_check() }).await;
            let _ = root.update(cx, |root, cx| root.finish_update_check(result, true, cx));
        })
        .detach();
    }

    fn finish_update_check(
        &mut self,
        result: anyhow::Result<Option<Update>>,
        manual: bool,
        cx: &mut Context<Self>,
    ) {
        self.updates.check = match result {
            Ok(Some(update)) => {
                self.updates.available = Some((update.version.to_string(), update.notes_url));
                CheckState::Idle
            }
            Ok(None) => {
                self.updates.available = None;
                CheckState::UpToDate
            }
            // A failed background check stays silent; only "Check now" reports it.
            Err(error) if manual => CheckState::Failed(short_error(&error)),
            Err(_) => CheckState::Idle,
        };
        cx.notify();
    }

    pub(crate) fn set_update_checks(
        &mut self,
        enabled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.preferences.updates.check = enabled;
        self.save_preferences(window, cx);
    }

    pub(crate) fn render_about_page(&mut self, c: Chrome, cx: &mut Context<Self>) -> Div {
        let (status, status_color) = match (&self.updates.check, &self.updates.available) {
            (CheckState::Checking, _) => (t("updates.checking").to_owned(), c.muted),
            (CheckState::Failed(error), _) => {
                (tr("updates.failed", &[("error", error.as_str())]), 0xd7786c)
            }
            (_, Some((version, _))) => (
                tr("updates.available", &[("version", version.as_str())]),
                c.accent,
            ),
            (CheckState::UpToDate, None) => (t("updates.up_to_date").to_owned(), c.muted),
            (CheckState::Idle, None) => (String::new(), c.muted),
        };
        let mut actions = div().flex().items_center().gap_3().child(
            button("updates-check", t("updates.check_now"), false, c)
                .on_click(cx.listener(|root, _, _, cx| root.check_for_updates_now(cx))),
        );
        if let Some((_, url)) = self.updates.available.clone() {
            actions = actions.child(
                button("updates-open", t("updates.view_release"), true, c)
                    .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url))),
            );
        }
        let path = self.path.clone();
        let location = path.display().to_string();
        let rows = vec![
            setting_row(
                &tr("about.version", &[("version", current_version())]),
                t("about.help"),
                actions,
                false,
                c,
            )
            .into_any_element(),
            setting_row(
                t("about.config.title"),
                &location,
                button("config-reveal", t("about.config.reveal"), false, c)
                    .on_click(cx.listener(move |_, _, _, cx| cx.reveal_path(&path))),
                false,
                c,
            )
            .into_any_element(),
        ];
        div().flex().flex_col().gap_3().child(card(rows, c)).child(
            div()
                .text_size(px(13.))
                .text_color(rgb(status_color))
                .child(status),
        )
    }
}
