//! Updates: a background check against the signed release manifest, the
//! download and verification of a newer release, and its installation, either
//! right away (after a confirmation, then a restart) or when the app quits.
//! The status bar and the About settings page show where things stand.
use super::*;
use crate::settings::{button, card, setting_row};
use gpui::Div;
use mokkaterm_update::{
    Endpoints, PUBLIC_KEY, Update, check, current_version,
    install::{self, NotInstallable, Staged},
};

/// Gap between automatic checks while the app stays open.
const CHECK_INTERVAL: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CheckState {
    Idle,
    Checking,
    UpToDate,
    Failed(String),
}

/// What happens to a newer release once it is known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum InstallState {
    /// Nothing to install yet.
    Idle,
    /// This copy cannot replace itself; the release page is the way.
    Manual(NotInstallable),
    Downloading(String),
    /// Verified and unpacked, waiting for "Install now" or for quitting.
    Ready(Staged),
    Installing(String),
    DownloadFailed(String, String),
    InstallFailed(String),
}

pub(crate) struct UpdateState {
    /// `(version, release page)` of a newer release, once one was found.
    pub(crate) available: Option<(String, String)>,
    pub(crate) check: CheckState,
    pub(crate) install: InstallState,
    /// The newer release, kept to retry its download.
    pending: Option<Update>,
    /// The bundle this process runs from, when it can be replaced.
    bundle: Result<std::path::PathBuf, NotInstallable>,
}
impl UpdateState {
    pub(crate) fn new() -> Self {
        let bundle = if cfg!(target_os = "macos") {
            install::installed_bundle()
        } else {
            Err(NotInstallable::NoBundle)
        };
        Self {
            available: None,
            check: CheckState::Idle,
            install: InstallState::Idle,
            pending: None,
            bundle,
        }
    }
    /// A verified update waiting to be installed.
    pub(crate) fn ready(&self) -> Option<&Staged> {
        match &self.install {
            InstallState::Ready(staged) => Some(staged),
            _ => None,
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
                self.updates.available =
                    Some((update.version.to_string(), update.notes_url.clone()));
                self.start_update_download(update, cx);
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

    /// Download and verify `update` in the background, unless this copy
    /// cannot replace itself or that version is already downloaded or on its way.
    fn start_update_download(&mut self, update: Update, cx: &mut Context<Self>) {
        let version = update.version.to_string();
        match &self.updates.install {
            InstallState::Ready(staged) if staged.version == version => return,
            InstallState::Downloading(current) | InstallState::Installing(current)
                if *current == version =>
            {
                return;
            }
            _ => {}
        }
        if let Err(reason) = &self.updates.bundle {
            self.updates.install = InstallState::Manual(*reason);
            return;
        }
        self.updates.pending = Some(update.clone());
        self.updates.install = InstallState::Downloading(version.clone());
        cx.notify();
        cx.spawn(async move |root, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { install::stage(&update, &install::cache_dir()?) })
                .await;
            let _ = root.update(cx, |root, cx| {
                if root.updates.install != InstallState::Downloading(version.clone()) {
                    return;
                }
                root.updates.install = match result {
                    Ok(staged) => InstallState::Ready(staged),
                    Err(error) => InstallState::DownloadFailed(version, short_error(&error)),
                };
                cx.notify();
            });
        })
        .detach();
    }

    fn retry_update_download(&mut self, cx: &mut Context<Self>) {
        if let Some(update) = self.updates.pending.clone() {
            self.updates.install = InstallState::Idle;
            self.start_update_download(update, cx);
        }
    }

    /// "Install now": warn that everything will be closed, then install and restart.
    pub(crate) fn install_update_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(staged) = self.updates.ready().cloned() else {
            return;
        };
        let answer = window.prompt(
            gpui::PromptLevel::Warning,
            &tr(
                "dialog.install_update.title",
                &[("version", staged.version.as_str())],
            ),
            Some(t("dialog.install_update.detail")),
            &[t("dialog.install_update.confirm"), t("dialog.cancel")],
            cx,
        );
        cx.spawn(async move |root, cx| {
            if !matches!(answer.await, Ok(0)) {
                return;
            }
            let _ = root.update(cx, |root, cx| root.install_and_restart(cx));
        })
        .detach();
    }

    fn install_and_restart(&mut self, cx: &mut Context<Self>) {
        let (Some(staged), Ok(bundle)) =
            (self.updates.ready().cloned(), self.updates.bundle.clone())
        else {
            return;
        };
        self.updates.install = InstallState::Installing(staged.version.clone());
        cx.notify();
        cx.spawn(async move |root, cx| {
            let target = bundle.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    install::install(&staged, &target)?;
                    install::relaunch_after_exit(std::process::id(), &target)
                })
                .await;
            let _ = root.update(cx, |root, cx| match result {
                // The quit confirmation was the dialog just answered.
                Ok(()) => cx.quit(),
                Err(error) => {
                    root.updates.install = InstallState::InstallFailed(short_error(&error));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Called while the app quits: install a downloaded update if the
    /// preference allows it. Two renames, so it fits the quit deadline.
    pub(crate) fn install_update_on_quit(&mut self) {
        if !(self.preferences.updates.check && self.preferences.updates.install_on_quit) {
            return;
        }
        if let (Some(staged), Ok(bundle)) = (self.updates.ready(), &self.updates.bundle)
            && let Err(error) = install::install(staged, bundle)
        {
            eprintln!("update not installed: {error:#}");
        }
    }

    /// The status-bar notice: install when ready, otherwise the release page.
    pub(crate) fn open_update_notice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.updates.ready().is_some() {
            self.install_update_now(window, cx);
        } else if let Some((_, url)) = &self.updates.available {
            cx.open_url(url);
        }
    }

    pub(crate) fn set_install_on_quit(
        &mut self,
        enabled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.preferences.updates.install_on_quit = enabled;
        self.save_preferences(window, cx);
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
        const ERROR: u32 = 0xd7786c;
        let on_quit = self.preferences.updates.check && self.preferences.updates.install_on_quit;
        let (status, status_color) = match (&self.updates.check, &self.updates.install) {
            (CheckState::Checking, _) => (t("updates.checking").to_owned(), c.muted),
            (CheckState::Failed(error), _) => {
                (tr("updates.failed", &[("error", error.as_str())]), ERROR)
            }
            (_, InstallState::Downloading(version)) => (
                tr("updates.downloading", &[("version", version.as_str())]),
                c.muted,
            ),
            (_, InstallState::Ready(staged)) => (
                tr(
                    if on_quit {
                        "updates.ready_on_quit"
                    } else {
                        "updates.ready"
                    },
                    &[("version", staged.version.as_str())],
                ),
                c.accent,
            ),
            (_, InstallState::Installing(version)) => (
                tr("updates.installing", &[("version", version.as_str())]),
                c.muted,
            ),
            (_, InstallState::DownloadFailed(version, error)) => (
                tr(
                    "updates.download_failed",
                    &[("version", version.as_str()), ("error", error.as_str())],
                ),
                ERROR,
            ),
            (_, InstallState::InstallFailed(error)) => (
                tr("updates.install_failed", &[("error", error.as_str())]),
                ERROR,
            ),
            (_, InstallState::Manual(reason)) => {
                let version = self
                    .updates
                    .available
                    .as_ref()
                    .map(|(v, _)| v.as_str())
                    .unwrap_or_default();
                let why = match reason {
                    NotInstallable::NoBundle => t("updates.manual.no_bundle"),
                    NotInstallable::Translocated => t("updates.manual.translocated"),
                    NotInstallable::ReadOnly => t("updates.manual.read_only"),
                };
                (
                    format!("{} {why}", tr("updates.available", &[("version", version)])),
                    c.accent,
                )
            }
            (_, InstallState::Idle) => match &self.updates.available {
                Some((version, _)) => (
                    tr("updates.available", &[("version", version.as_str())]),
                    c.accent,
                ),
                None if self.updates.check == CheckState::UpToDate => {
                    (t("updates.up_to_date").to_owned(), c.muted)
                }
                None => (String::new(), c.muted),
            },
        };
        let mut actions = div().flex().items_center().gap_3().child(
            button("updates-check", t("updates.check_now"), false, c)
                .on_click(cx.listener(|root, _, _, cx| root.check_for_updates_now(cx))),
        );
        if let Some((_, url)) = self.updates.available.clone() {
            let installable = self.updates.ready().is_some();
            actions = actions.child(
                button("updates-open", t("updates.view_release"), !installable, c)
                    .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url))),
            );
        }
        if matches!(self.updates.install, InstallState::DownloadFailed(..)) {
            actions = actions.child(
                button("updates-retry", t("updates.retry_download"), false, c)
                    .on_click(cx.listener(|root, _, _, cx| root.retry_update_download(cx))),
            );
        }
        if self.updates.ready().is_some() {
            actions = actions.child(
                button("updates-install", t("updates.install_now"), true, c).on_click(
                    cx.listener(|root, _, window, cx| root.install_update_now(window, cx)),
                ),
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
