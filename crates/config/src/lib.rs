//! Local preferences. Loading never creates or modifies user files.
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

pub mod shortcuts;

pub const VERSION: u32 = 1;
/// Built-in theme ids, selectable as `dark_palette` / `light_palette`.
pub const DARK_THEMES: [&str; 7] = [
    "mokka",
    "midnight",
    "graphite",
    "deep-sea",
    "aubergine",
    "dusk",
    "ghostty",
];
pub const LIGHT_THEMES: [&str; 6] = ["latte", "cloud", "paper", "mist", "sand", "frost"];
const MAX_CUSTOM_THEMES: usize = 64;
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    pub version: u32,
    pub appearance: Appearance,
    pub terminal: Terminal,
    pub shell: Shell,
    pub default_profile: Option<String>,
    pub profiles: std::collections::BTreeMap<String, Shell>,
    /// User themes, keyed by id (lowercase letters, digits and `-`).
    pub themes: std::collections::BTreeMap<String, CustomTheme>,
    /// Shortcut overrides: action id → chord such as `cmd+shift+t`.
    pub shortcuts: std::collections::BTreeMap<String, String>,
    /// Behaviour of the application. Only written when it differs from the
    /// default, so files saved by this version stay readable by older ones.
    #[serde(skip_serializing_if = "General::is_default")]
    pub general: General,
    /// Only written to the file when it differs from the default, so files
    /// saved by this version stay readable by older ones.
    #[serde(skip_serializing_if = "Updates::is_default")]
    pub updates: Updates,
}
/// Behaviour flags: what the application asks, forwards and reacts to.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct General {
    /// Show the paste review window before text reaches the shell. When off,
    /// text that is unsafe to send as typed (several lines without bracketed
    /// paste, or longer than the limit) is still reviewed.
    pub review_paste: bool,
    /// Only review text that contains a line break: a single line is pasted
    /// directly. Only applies while `review_paste` is on.
    pub review_paste_multiline_only: bool,
    /// Ask before closing a terminal that is running a process.
    pub confirm_close_running: bool,
    /// Ask before closing any terminal, even an idle one. Only applies while
    /// `confirm_close_running` is on.
    pub confirm_close_always: bool,
    /// Ask before quitting while a terminal is running a process.
    pub confirm_quit_running: bool,
    /// Copy the selection to the clipboard as soon as it is made.
    pub copy_on_select: bool,
    /// Let programs write to the clipboard (OSC 52).
    pub allow_clipboard_write: bool,
    /// Ask the system for attention when a program rings the bell.
    pub bell_attention: bool,
    /// Jump back to the prompt when typing or pasting while scrolled up.
    pub scroll_on_input: bool,
    /// Open new tabs right after the current one instead of at the end.
    pub new_tab_after_current: bool,
    /// Open the tabs and panes of the last session at launch, with new shells in the
    /// same directories. Written only when off, so that older versions can still read
    /// a file that changes other settings.
    #[serde(skip_serializing_if = "is_true")]
    pub restore_session: bool,
    /// Open new tabs and panes in the directory the focused pane reports (OSC 7).
    pub inherit_directory: bool,
    /// What a tab shows until it is renamed.
    pub tab_names: TabNames,
    /// Mark a tab (and ask the system for attention when the window is in the
    /// background) when a command that ran for a while finishes (OSC 133).
    pub mark_long_commands: bool,
    /// How long a command must run to count as long, in seconds.
    pub long_command_seconds: u32,
    /// Notice when Claude Code or Codex finishes a task, and when a program asks
    /// for a desktop notification (OSC 9 / OSC 777). Off: nothing below applies.
    pub agent_notifications: bool,
    /// Make the Dock icon jump (macOS) while the window is in the background.
    pub notify_dock: bool,
    /// Send a system notification while the window is in the background.
    pub notify_system: bool,
    /// Highlight a tab that has a notification while another tab is shown.
    pub notify_tab: bool,
}
/// What a tab that was never renamed is called.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum TabNames {
    /// "Terminal 3": the tab's number.
    Number,
    /// The name of the directory the focused pane is in.
    #[default]
    Directory,
    /// The title the program in the focused pane set (OSC 0 / 2).
    Title,
}
impl Default for General {
    fn default() -> Self {
        Self {
            review_paste: true,
            review_paste_multiline_only: false,
            confirm_close_running: true,
            confirm_close_always: false,
            confirm_quit_running: true,
            copy_on_select: false,
            allow_clipboard_write: true,
            bell_attention: true,
            scroll_on_input: true,
            new_tab_after_current: false,
            restore_session: true,
            inherit_directory: true,
            tab_names: TabNames::Directory,
            mark_long_commands: true,
            long_command_seconds: 10,
            agent_notifications: true,
            notify_dock: true,
            notify_system: true,
            notify_tab: true,
        }
    }
}
fn is_true(value: &bool) -> bool {
    *value
}
impl General {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
    /// Whether closing a terminal needs a confirmation, given whether it is
    /// running a process (`None` when that could not be determined).
    pub fn confirms_close(&self, running: Option<bool>) -> bool {
        self.confirm_close_running && (self.confirm_close_always || running != Some(false))
    }
    /// Whether `text` (already normalised to `\n` line breaks) opens the
    /// paste review window. A trailing line break counts: it would run the
    /// line as soon as it is pasted.
    pub fn reviews_paste(&self, text: &str) -> bool {
        self.review_paste && (!self.review_paste_multiline_only || text.contains('\n'))
    }
    /// Whether quitting needs a confirmation, given whether any terminal is
    /// running a process (`None` when that could not be determined).
    pub fn confirms_quit(&self, running: Option<bool>) -> bool {
        self.confirm_quit_running && running != Some(false)
    }
}
/// Update checks.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Updates {
    /// Look for a newer release at startup and once a day.
    pub check: bool,
    /// Install a downloaded update when the app quits, so the next launch
    /// opens the new version. Only applies while `check` is on.
    pub install_on_quit: bool,
}
impl Default for Updates {
    fn default() -> Self {
        Self {
            check: true,
            install_on_quit: true,
        }
    }
}
impl Updates {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
/// Whether a custom theme belongs to the dark or the light family.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeVariant {
    #[default]
    Dark,
    Light,
}
/// A user theme: every colour as `#rrggbb`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CustomTheme {
    pub name: String,
    pub mode: ThemeVariant,
    /// Terminal background.
    pub background: String,
    /// Terminal text.
    pub foreground: String,
    pub cursor: String,
    /// Window background (settings and dialogs).
    pub window: String,
    /// Tab bar, status bar and cards.
    pub bar: String,
    /// Secondary text.
    pub muted: String,
    /// Selected items.
    pub selected: String,
    /// Primary colour.
    pub accent: String,
    pub border: String,
}
impl CustomTheme {
    pub fn colors(&self) -> [&str; 9] {
        [
            &self.background,
            &self.foreground,
            &self.cursor,
            &self.window,
            &self.bar,
            &self.muted,
            &self.selected,
            &self.accent,
            &self.border,
        ]
    }
    fn validate(&self, id: &str) -> Result<()> {
        if self.name.trim().is_empty() || self.name.chars().count() > 40 {
            bail!("theme {id}: name must be 1 to 40 characters");
        }
        for color in self.colors() {
            if parse_hex_color(color).is_none() {
                bail!("theme {id}: invalid colour {color:?}, expected #rrggbb");
            }
        }
        Ok(())
    }
}
/// Parse `#rrggbb` into `0xrrggbb`.
pub fn parse_hex_color(input: &str) -> Option<u32> {
    let hex = input.strip_prefix('#')?;
    (hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| u32::from_str_radix(hex, 16).ok())
        .flatten()
}
pub fn format_hex_color(value: u32) -> String {
    format!("#{:06x}", value & 0xffffff)
}
/// Turn a theme name into a configuration id, `None` when nothing usable is left.
pub fn theme_id(name: &str) -> Option<String> {
    let mut id = String::new();
    for c in name.trim().chars() {
        if c.is_ascii_alphanumeric() {
            id.push(c.to_ascii_lowercase());
        } else if !id.ends_with('-') && !id.is_empty() {
            id.push('-');
        }
    }
    let id = id.trim_end_matches('-').to_owned();
    (!id.is_empty() && id.len() <= 40).then_some(id)
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    System,
    #[default]
    Dark,
    Light,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Appearance {
    /// Interface language code, see `mokkaterm_i18n::SUPPORTED`.
    pub language: String,
    pub theme: Theme,
    pub dark_palette: String,
    pub light_palette: String,
    pub font_family: String,
    pub font_size: f32,
    /// Opacity of the default terminal background (0.5 to 1.0).
    pub background_opacity: f32,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Terminal {
    pub scrollback: usize,
    /// What the Option (Alt) key does when it is held with another key.
    #[serde(skip_serializing_if = "OptionAsAlt::is_default")]
    pub option_as_alt: OptionAsAlt,
}
/// What Option (Alt) does with a key. Keyboard layouts such as the Italian one
/// type `@`, `#`, `[` and `{` with Option; programs such as shells and editors
/// read Option plus a letter as Meta (`ESC` then the letter).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum OptionAsAlt {
    /// Option types the ASCII character the layout gives it (`@`, `#`, `[`, `{`, `~`…)
    /// and acts as Meta otherwise (Option-b, Option-f, Option-.).
    #[default]
    Auto,
    /// Option is always Meta: the layout's Option characters are never typed.
    Always,
    /// Option always types what the layout gives it (`∫`, `ß`, `€`…): no Meta key.
    Never,
}
impl OptionAsAlt {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Shell {
    pub program: Option<PathBuf>,
    pub args: Vec<String>,
    pub directory: Option<PathBuf>,
    pub env: std::collections::BTreeMap<String, String>,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            version: VERSION,
            appearance: Appearance::default(),
            terminal: Terminal::default(),
            shell: Shell::default(),
            default_profile: None,
            profiles: Default::default(),
            themes: Default::default(),
            shortcuts: Default::default(),
            general: General::default(),
            updates: Updates::default(),
        }
    }
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            language: "en".into(),
            theme: Theme::Dark,
            dark_palette: "mokka".into(),
            light_palette: "latte".into(),
            font_family: "auto".into(),
            font_size: 14.0,
            background_opacity: 0.92,
        }
    }
}
impl Default for Terminal {
    fn default() -> Self {
        Self {
            scrollback: 10_000,
            option_as_alt: OptionAsAlt::default(),
        }
    }
}
impl Preferences {
    pub fn validate(&self) -> Result<()> {
        if self.version != VERSION {
            bail!(
                "unsupported configuration version {} (expected {VERSION})",
                self.version
            );
        }
        if self.appearance.font_family.trim().is_empty() {
            bail!("font_family must not be empty");
        }
        if mokkaterm_i18n::Locale::from_code(&self.appearance.language).is_none() {
            bail!(
                "unsupported language {:?} (available: {})",
                self.appearance.language,
                mokkaterm_i18n::SUPPORTED.join(", ")
            );
        }
        self.validate_themes()?;
        self.validate_shortcuts()?;
        if !self.appearance.font_size.is_finite()
            || !(8.0..=36.0).contains(&self.appearance.font_size)
        {
            bail!("font_size must be between 8 and 36");
        }
        if !self.appearance.background_opacity.is_finite()
            || !(0.5..=1.0).contains(&self.appearance.background_opacity)
        {
            bail!("background_opacity must be between 0.5 and 1.0");
        }
        if !(1..=86_400).contains(&self.general.long_command_seconds) {
            bail!("long_command_seconds must be between 1 and 86400");
        }
        if self.terminal.scrollback > 10_000 {
            bail!("scrollback exceeds 10000 lines");
        }
        self.shell.validate()?;
        for (name, profile) in &self.profiles {
            if name.trim().is_empty() {
                bail!("profile name must not be empty");
            }
            profile
                .validate()
                .with_context(|| format!("invalid profile {name}"))?;
        }
        if let Some(name) = &self.default_profile
            && !self.profiles.contains_key(name)
        {
            bail!("default profile {name} does not exist");
        }
        Ok(())
    }
    fn validate_themes(&self) -> Result<()> {
        if self.themes.len() > MAX_CUSTOM_THEMES {
            bail!("too many custom themes (maximum {MAX_CUSTOM_THEMES})");
        }
        for (id, theme) in &self.themes {
            let valid_id = !id.is_empty()
                && id.len() <= 40
                && id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
            if !valid_id {
                bail!("invalid theme id {id:?}: use lowercase letters, digits and '-'");
            }
            if DARK_THEMES.contains(&id.as_str()) || LIGHT_THEMES.contains(&id.as_str()) {
                bail!("theme id {id:?} is a built-in theme");
            }
            theme.validate(id)?;
        }
        let dark = &self.appearance.dark_palette;
        let light = &self.appearance.light_palette;
        let dark_ok = DARK_THEMES.contains(&dark.as_str())
            || self
                .themes
                .get(dark)
                .is_some_and(|t| t.mode == ThemeVariant::Dark);
        let light_ok = LIGHT_THEMES.contains(&light.as_str())
            || self
                .themes
                .get(light)
                .is_some_and(|t| t.mode == ThemeVariant::Light);
        if !dark_ok || !light_ok {
            bail!("unknown terminal theme");
        }
        Ok(())
    }
    fn validate_shortcuts(&self) -> Result<()> {
        let mut chords = Vec::new();
        for (id, text) in &self.shortcuts {
            if shortcuts::action(id).is_none() {
                bail!("unknown shortcut action {id:?}");
            }
            let chord = shortcuts::Chord::parse(text)
                .with_context(|| format!("invalid shortcut for {id}"))?;
            if !chord.is_valid_binding() {
                bail!("shortcut for {id} needs a Command, Control or Alt modifier");
            }
            chords.push((id, chord));
        }
        let mac = cfg!(target_os = "macos");
        for (id, chord) in chords {
            if let Some(other) = shortcuts::conflict(&self.shortcuts, mac, id, &chord) {
                bail!("shortcut for {id} is already used by {}", other.id);
            }
        }
        Ok(())
    }
    pub fn parse(input: &str) -> Result<Self> {
        let result: Self = toml::from_str(input).context("parsing preferences TOML")?;
        result.validate()?;
        Ok(result)
    }
    pub fn load(path: &Path) -> Result<Self> {
        match fs::read_to_string(path) {
            Ok(s) => Self::parse(&s).with_context(|| format!("loading {}", path.display())),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }
    /// Write a validated configuration atomically in the same directory.
    pub fn save(&self, path: &Path) -> Result<()> {
        self.validate()?;
        let parent = path.parent().context("configuration path has no parent")?;
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
        let mut temporary =
            tempfile::NamedTempFile::new_in(parent).context("creating temporary configuration")?;
        temporary
            .write_all(
                toml::to_string_pretty(self)
                    .context("serializing preferences")?
                    .as_bytes(),
            )
            .context("writing preferences")?;
        temporary
            .as_file()
            .sync_all()
            .context("syncing preferences")?;
        temporary
            .persist(path)
            .map_err(|e| e.error)
            .with_context(|| format!("replacing {}", path.display()))?;
        Ok(())
    }
}
/// Where a configuration file that cannot be used is put aside: next to it, with a
/// `.broken` suffix (`.broken-2`, `.broken-3`… when that name is taken).
fn aside_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "config.toml".into());
    let mut candidate = path.with_file_name(format!("{name}.broken"));
    let mut number = 2;
    while candidate.exists() {
        candidate = path.with_file_name(format!("{name}.broken-{number}"));
        number += 1;
    }
    candidate
}
impl Preferences {
    /// Restore the factory settings when the file at `path` cannot be loaded: the file is
    /// moved aside (never deleted), so the next load finds no file and uses the defaults.
    /// Returns where the old file went, `None` when there was none.
    pub fn reset_file(path: &Path) -> Result<Option<PathBuf>> {
        if !path.exists() {
            return Ok(None);
        }
        let aside = aside_path(path);
        fs::rename(path, &aside)
            .with_context(|| format!("moving {} to {}", path.display(), aside.display()))?;
        Ok(Some(aside))
    }
}
impl Shell {
    fn validate(&self) -> Result<()> {
        if self
            .program
            .as_ref()
            .is_some_and(|p| p.as_os_str().is_empty())
        {
            bail!("shell program must not be empty");
        }
        if self
            .directory
            .as_ref()
            .is_some_and(|p| p.as_os_str().is_empty())
        {
            bail!("shell directory must not be empty");
        }
        if self.program.is_none() && !self.args.is_empty() {
            bail!("shell args require an explicit program");
        }
        for (key, value) in &self.env {
            if key.is_empty() || key.contains(['=', '\0']) || value.contains('\0') {
                bail!("invalid shell environment entry");
            }
            if key == "TERM" || key == "COLORTERM" {
                bail!("TERM and COLORTERM are controlled by the terminal");
            }
        }
        Ok(())
    }
}
impl Preferences {
    pub fn selected_shell(&self) -> &Shell {
        self.default_profile
            .as_ref()
            .and_then(|name| self.profiles.get(name))
            .unwrap_or(&self.shell)
    }
}
/// Platform config directory; no directory is created by this function.
pub fn default_path() -> Result<PathBuf> {
    Ok(dirs::config_dir()
        .context("could not determine configuration directory")?
        .join("mokkaterm")
        .join("config.toml"))
}
