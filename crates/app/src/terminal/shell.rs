//! Shell integration in a pane: the directory the shell reports (OSC 7), going from prompt
//! to prompt and selecting the output of a command (OSC 133).

use crate::*;
use mokkaterm_terminal::{ShellEvent, WorkingDirectory};
use std::{path::PathBuf, time::Duration};

/// A command finished in the pane: its exit status and how long it ran, when known.
pub(crate) struct CommandFinished {
    pub(crate) exit: Option<i32>,
    pub(crate) duration: Option<Duration>,
}
impl gpui::EventEmitter<CommandFinished> for View {}

/// How long a notice stays in the corner of the pane.
const NOTICE_TIME: Duration = Duration::from_secs(4);

/// The name of this machine, as shells report it in OSC 7.
fn local_hostname() -> &'static str {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        std::process::Command::new("hostname")
            .output()
            .ok()
            .and_then(|output| String::from_utf8(output.stdout).ok())
            .map(|name| name.trim().to_owned())
            .or_else(|| std::env::var("HOSTNAME").ok())
            .unwrap_or_default()
    })
}

/// Whether `host`, from an OSC 7 report, is this machine. A shell that is logged in to
/// another machine reports that machine's name, and its directories mean nothing here.
pub(crate) fn is_local_host(host: &str, local: &str) -> bool {
    let short = |name: &str| {
        name.split('.')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
    };
    host.is_empty()
        || host.eq_ignore_ascii_case("localhost")
        || (!local.is_empty() && short(host) == short(local))
}

/// The directory a shell reported, if it is on this machine and exists.
pub(crate) fn local_directory(reported: &WorkingDirectory, local_host: &str) -> Option<PathBuf> {
    if !is_local_host(&reported.host, local_host) {
        return None;
    }
    let path = PathBuf::from(&reported.path);
    (path.is_absolute() && path.is_dir()).then_some(path)
}

impl View {
    /// The directory this pane's shell is in, when it said so and it can be opened here.
    pub(crate) fn current_directory(&self) -> Option<PathBuf> {
        local_directory(self.terminal.working_directory()?, local_hostname())
    }

    /// Tell the pane's owner what the shell reported while processing output.
    pub(crate) fn emit_shell_events(&mut self, cx: &mut Context<Self>) {
        for event in self.terminal.take_shell_events() {
            match event {
                ShellEvent::CommandFinished { exit, duration } => {
                    cx.emit(CommandFinished { exit, duration })
                }
                ShellEvent::Notification { title, body } => {
                    cx.emit(ProgramNotification { title, body })
                }
            }
        }
    }

    /// Show `text` in the corner of the pane for a few seconds.
    pub(crate) fn show_notice(&mut self, text: &str, cx: &mut Context<Self>) {
        let notice = text.to_owned();
        self.notice = Some(notice.clone());
        let executor = cx.background_executor().clone();
        cx.spawn(async move |view, cx| {
            executor.timer(NOTICE_TIME).await;
            view.update(cx, |view, cx| {
                if view.notice.as_deref() == Some(&notice) {
                    view.notice = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn jump_to_prompt(&mut self, previous: bool, cx: &mut Context<Self>) {
        if !self.terminal.has_prompt_marks() {
            self.show_notice(t("shell.not_integrated"), cx);
        } else if self.terminal.jump_to_prompt(previous) {
            self.refresh_hover_link(cx);
            cx.notify();
        }
    }

    pub(crate) fn select_output(&mut self, cx: &mut Context<Self>) {
        if !self.terminal.has_prompt_marks() {
            self.show_notice(t("shell.not_integrated"), cx);
        } else if self.terminal.select_last_output() {
            if self.preferences.general.copy_on_select
                && let Some(text) = self.terminal.selected_text()
            {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
            }
            cx.notify();
        } else {
            self.show_notice(t("shell.no_output"), cx);
        }
    }

    /// A short message in the corner of the pane, such as the hint that the shell does
    /// not mark its prompts.
    pub(crate) fn render_notice(&self) -> Option<gpui::AnyElement> {
        let notice = self.notice.as_ref()?;
        let Chrome {
            bar, text, border, ..
        } = terminal_palette(self.system_theme, &self.preferences).chrome();
        Some(
            div()
                .absolute()
                .bottom(px(6.))
                .left(px(8.))
                .max_w(gpui::relative(0.8))
                .px_2()
                .py_1()
                .rounded_md()
                .border_1()
                .border_color(rgb(border))
                .bg(rgb(bar))
                .text_color(rgb(text))
                .text_size(px(12.))
                .child(notice.clone())
                .into_any_element(),
        )
    }
}

/// A session title as it can be shown in a tab: control characters dropped, no more than
/// `MAX_TITLE_CHARS` characters, `None` when nothing is left.
pub(crate) fn clean_title(title: &str) -> Option<String> {
    let cleaned: String = title.chars().filter(|c| !c.is_control()).collect();
    let cleaned: String = cleaned.trim().chars().take(MAX_TITLE_CHARS).collect();
    (!cleaned.is_empty()).then_some(cleaned)
}
const MAX_TITLE_CHARS: usize = 128;

/// The last component of `path`, `~` for the home directory and `/` for the root.
pub(crate) fn directory_label(path: &str, home: Option<&str>) -> Option<String> {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() {
        return path.starts_with('/').then(|| "/".to_owned());
    }
    if home.is_some_and(|home| home.trim_end_matches('/') == trimmed) {
        return Some("~".to_owned());
    }
    trimmed.rsplit('/').next().map(str::to_owned)
}

impl View {
    /// The name of the directory the shell reported (OSC 7), whatever machine it is on.
    pub(crate) fn directory_name(&self) -> Option<String> {
        let reported = self.terminal.working_directory()?;
        directory_label(&reported.path, std::env::var("HOME").ok().as_deref())
    }
}
