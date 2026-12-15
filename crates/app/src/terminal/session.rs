use crate::*;

pub(crate) type Completions = std::sync::Arc<std::sync::Mutex<Vec<std::sync::mpsc::Receiver<()>>>>;
pub(crate) struct PreparedSession {
    pub(crate) session: Session,
    pub(crate) output: std::sync::mpsc::Receiver<Output>,
    pub(crate) completion: std::sync::mpsc::Receiver<()>,
}
/// Start a shell. `directory`, when given, is where it starts instead of the configured one.
pub(crate) fn prepare_session(
    preferences: &Preferences,
    directory: Option<std::path::PathBuf>,
) -> anyhow::Result<PreparedSession> {
    let shell = preferences.selected_shell();
    let mut command = match &shell.program {
        Some(program) => CommandBuilder::new(program),
        None => CommandBuilder::new_default_prog(),
    };
    if shell.program.is_some() {
        command.args(&shell.args);
    }
    for (key, value) in &shell.env {
        command.env(key, value);
    }
    if let Some(directory) = &shell.directory {
        anyhow::ensure!(
            directory.is_dir(),
            "shell directory is not a directory: {}",
            directory.display()
        );
        command.cwd(directory);
    }
    if let Some(directory) = directory.filter(|directory| directory.is_dir()) {
        command.cwd(directory);
    }
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    command.env("TERM_PROGRAM", "MokkaTerm");
    let mut session = Session::spawn(command, PtySize::default())?;
    let output = session
        .take_output()
        .ok_or_else(|| anyhow::anyhow!("output unavailable"))?;
    let completion = session
        .take_completion()
        .ok_or_else(|| anyhow::anyhow!("completion unavailable"))?;
    Ok(PreparedSession {
        session,
        output,
        completion,
    })
}

/// The terminal font for a configured family, with Nerd Font fallbacks and
/// ligatures off so every cell keeps its width.
pub(crate) fn terminal_font(cx: &App, family: &str) -> gpui::Font {
    let available = cx.text_system().all_font_names();
    let chosen = choose_font(family, &available);
    let mut font = gpui::font(chosen.clone());
    font.features = gpui::FontFeatures(std::sync::Arc::new(vec![
        ("calt".into(), 0),
        ("liga".into(), 0),
        ("clig".into(), 0),
    ]));
    let auto_nerd = choose_font("auto", &available);
    let mut fallback = Vec::new();
    if let Some(symbols) = available
        .iter()
        .find(|name| name.eq_ignore_ascii_case("Symbols Nerd Font Mono"))
        && !symbols.eq_ignore_ascii_case(&chosen)
    {
        fallback.push(symbols.clone());
    }
    if auto_nerd.to_ascii_lowercase().contains("nerd font")
        && !auto_nerd.eq_ignore_ascii_case(&chosen)
        && !fallback
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&auto_nerd))
    {
        fallback.push(auto_nerd);
    }
    if !fallback.is_empty() {
        font.fallbacks = Some(gpui::FontFallbacks::from_fonts(fallback));
    }
    font
}

pub(crate) fn create_view(
    prepared: PreparedSession,
    preferences: Preferences,
    completions: &Completions,
    window: &mut Window,
    cx: &mut App,
) -> anyhow::Result<Entity<View>> {
    let terminal = Terminal::with_scrollback(
        Size {
            columns: 80,
            lines: 24,
        },
        preferences.terminal.scrollback,
    )
    .ok_or_else(|| anyhow::anyhow!("invalid initial terminal size"))?;
    completions
        .lock()
        .map_err(|_| anyhow::anyhow!("completion lock poisoned"))?
        .push(prepared.completion);
    let (tx, rx) = async_channel::bounded(8);
    std::thread::Builder::new()
        .name("pty-ui-bridge".into())
        .spawn(move || {
            while let Ok(event) = prepared.output.recv() {
                if tx.send_blocking(event).is_err() {
                    break;
                }
            }
        })?;
    Ok(cx.new(|cx| {
        let focus = cx.focus_handle();
        let font = terminal_font(cx, &preferences.appearance.font_family);
        let (cell_w, cell_h) = cell_metrics(cx, &font, preferences.appearance.font_size);
        let mut v = View {
            terminal,
            session: prepared.session,
            focus,
            status: None,
            cols: 80,
            rows: 24,
            system_theme: resolved_theme(preferences.appearance.theme, window.appearance()),
            bindings: std::rc::Rc::new(Bindings::new(&preferences)),
            preferences,
            font,
            cell_w,
            cell_h,
            selecting: false,
            selection_position: None,
            auto_scroll: 0,
            auto_scroll_running: false,
            wheel: WheelAccumulator::default(),
            view_active: false,
            pane_bounds: PaneBounds {
                x: 0.,
                y: 0.,
                width: f32::from(window.viewport_size().width),
                height: f32::from(window.viewport_size().height) - STATUS_BAR_HEIGHT,
            },
            search: None,
            last_search: String::new(),
            hover_link: None,
            link_modifier_held: false,
            last_mouse: None,
            notice: None,
            title: None,
            tracker: AgentTracker::default(),
        };
        v.resize(v.pane_bounds, cx);
        cx.observe_window_activation(window, |v, w, cx| v.focus_changed(w, cx))
            .detach();
        cx.observe_window_appearance(window, |v, w, cx| {
            v.system_theme = resolved_theme(v.preferences.appearance.theme, w.appearance());
            cx.notify();
        })
        .detach();
        cx.spawn(async move |view, cx| {
            while let Ok(event) = rx.recv().await {
                let mut batch = Vec::with_capacity(16);
                batch.push(event);
                while batch.len() < 16 {
                    match rx.try_recv() {
                        Ok(event) => batch.push(event),
                        Err(_) => break,
                    }
                }
                if view
                    .update(cx, |v, cx| {
                        for event in batch {
                            v.output(event, cx);
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        v
    }))
}
