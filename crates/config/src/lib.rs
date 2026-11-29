//! Local preferences. Loading never creates or modifies user files.
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

pub const VERSION: u32 = 1;
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    pub version: u32,
    pub appearance: Appearance,
    pub terminal: Terminal,
    pub shell: Shell,
    pub default_profile: Option<String>,
    pub profiles: std::collections::BTreeMap<String, Shell>,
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
        }
    }
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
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
        Self { scrollback: 10_000 }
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
        if ![
            "mokka",
            "midnight",
            "graphite",
            "deep-sea",
            "aubergine",
            "dusk",
            "ghostty",
        ]
        .contains(&self.appearance.dark_palette.as_str())
            || !["latte", "cloud", "paper", "mist", "sand", "frost"]
                .contains(&self.appearance.light_palette.as_str())
        {
            bail!("unknown terminal palette");
        }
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
