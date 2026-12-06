use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisplayMode {
    AlwaysVisible,
    /// Hidden until toggled (tray/menu/CLI).
    TemporarilyHidden,
    /// Visible, but ignores the pointer unless the user grabs it via the menu hotkey.
    InteractiveOnly,
    /// Becomes click-through and calm while a fullscreen app is active.
    ReducedInFullscreen,
    /// Stays still and quiet; no wandering, no bubbles.
    FocusFriendly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Backend {
    /// Prefer X11/XWayland on Linux because it supports window positioning.
    Auto,
    X11,
    Wayland,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// On-screen character height in logical pixels.
    pub character_height: f32,
    pub activity_level: f32,
    pub display_mode: DisplayMode,
    pub click_through: bool,
    pub always_on_top: bool,
    pub backend: Backend,
    pub use_24h_clock: bool,
    pub active_characters: Vec<String>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            character_height: 150.0,
            activity_level: 0.5,
            display_mode: DisplayMode::AlwaysVisible,
            click_through: false,
            always_on_top: true,
            backend: Backend::Auto,
            use_24h_clock: true,
            active_characters: vec!["mochi-default".into()],
        }
    }
}

/// Every sensitive capability is opt-in and individually switchable.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Privacy {
    /// Master switch for everything that looks at other windows.
    pub desktop_awareness: bool,
    pub window_metadata: bool,
    pub active_window: bool,
    pub behavioral_history: bool,
    pub personality_adaptation: bool,
    pub notifications: bool,
    pub plugins_enabled: bool,
}

impl Default for Privacy {
    fn default() -> Self {
        Self { desktop_awareness: false, window_metadata: false, active_window: false, behavioral_history: false, personality_adaptation: true, notifications: true, plugins_enabled: false }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quiet {
    pub enabled: bool,
    pub start_hour: f32,
    pub end_hour: f32,
}

impl Default for Quiet {
    fn default() -> Self {
        Self { enabled: true, start_hour: 22.0, end_hour: 7.0 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Performance {
    pub adaptive: bool,
    pub active_fps: f32,
    pub idle_fps: f32,
    pub sleeping_fps: f32,
}

impl Default for Performance {
    fn default() -> Self {
        Self { adaptive: true, active_fps: 60.0, idle_fps: 8.0, sleeping_fps: 4.0 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Productivity {
    pub pomodoro_work_min: f32,
    pub pomodoro_short_min: f32,
    pub pomodoro_long_min: f32,
    pub break_reminder_enabled: bool,
    pub break_interval_min: f32,
}

impl Default for Productivity {
    fn default() -> Self {
        Self { pomodoro_work_min: 25.0, pomodoro_short_min: 5.0, pomodoro_long_min: 15.0, break_reminder_enabled: false, break_interval_min: 50.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SavedPosition {
    pub x: i32,
    pub y: i32,
}

pub const CONFIG_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub general: General,
    pub privacy: Privacy,
    pub quiet: Quiet,
    pub performance: Performance,
    pub productivity: Productivity,
    /// Last position per character id (feet centre, virtual-screen pixels).
    pub positions: std::collections::BTreeMap<String, SavedPosition>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            general: General::default(),
            privacy: Privacy::default(),
            quiet: Quiet::default(),
            performance: Performance::default(),
            productivity: Productivity::default(),
            positions: Default::default(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid config: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("cannot serialize config: {0}")]
    Serialize(#[from] toml::ser::Error),
}

impl Config {
    /// Force values into safe ranges. Hand-edited files must never be able to crash the app.
    pub fn sanitize(&mut self) {
        let g = &mut self.general;
        g.character_height = g.character_height.clamp(60.0, 400.0);
        g.activity_level = g.activity_level.clamp(0.0, 1.0);
        g.active_characters.retain(|c| !c.is_empty());
        g.active_characters.dedup();
        g.active_characters.truncate(MAX_ACTIVE_CHARACTERS);
        let p = &mut self.performance;
        p.active_fps = p.active_fps.clamp(15.0, 120.0);
        p.idle_fps = p.idle_fps.clamp(1.0, 30.0);
        p.sleeping_fps = p.sleeping_fps.clamp(0.5, 15.0);
        let q = &mut self.quiet;
        q.start_hour = q.start_hour.rem_euclid(24.0);
        q.end_hour = q.end_hour.rem_euclid(24.0);
        let pr = &mut self.productivity;
        pr.break_interval_min = pr.break_interval_min.clamp(10.0, 240.0);
    }

    /// Desktop awareness sub-permissions only count while the master switch is on.
    pub fn window_metadata_allowed(&self) -> bool {
        self.privacy.desktop_awareness && self.privacy.window_metadata
    }

    pub fn active_window_allowed(&self) -> bool {
        self.window_metadata_allowed() && self.privacy.active_window
    }

    pub fn load(path: &Path) -> Result<Config, ConfigError> {
        let text = std::fs::read_to_string(path)?;
        let mut c: Config = toml::from_str(&text)?;
        c.sanitize();
        Ok(c)
    }

    /// Load or fall back to defaults. A corrupt file is moved aside, never silently overwritten.
    pub fn load_or_default(path: &Path) -> Config {
        match Config::load(path) {
            Ok(c) => c,
            Err(ConfigError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => Config::default(),
            Err(e) => {
                log::error!("{e}; using defaults and keeping a backup of the broken file");
                let _ = std::fs::rename(path, path.with_extension("toml.broken"));
                Config::default()
            }
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = toml::to_string_pretty(self)?;
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    /// Reset everything except which characters exist on disk.
    pub fn reset(&mut self) {
        *self = Config::default();
    }
}

/// Hard cap protecting low-end machines; see docs/PERFORMANCE.md.
pub const MAX_ACTIVE_CHARACTERS: usize = 4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_private() {
        let c = Config::default();
        assert!(!c.privacy.desktop_awareness && !c.privacy.window_metadata && !c.privacy.active_window);
        assert!(!c.privacy.behavioral_history && !c.privacy.plugins_enabled);
        assert!(!c.window_metadata_allowed());
    }

    #[test]
    fn master_switch_gates_sub_permissions() {
        let mut c = Config::default();
        c.privacy.window_metadata = true;
        c.privacy.active_window = true;
        assert!(!c.window_metadata_allowed() && !c.active_window_allowed());
        c.privacy.desktop_awareness = true;
        assert!(c.window_metadata_allowed() && c.active_window_allowed());
        c.privacy.window_metadata = false;
        assert!(!c.active_window_allowed());
    }

    #[test]
    fn roundtrip_and_partial_files() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("c/config.toml");
        let mut c = Config::default();
        c.general.activity_level = 0.9;
        c.positions.insert("a".into(), SavedPosition { x: 5, y: 6 });
        c.save(&p).unwrap();
        assert_eq!(Config::load(&p).unwrap(), c);
        std::fs::write(&p, "[general]\nactivity_level = 0.2\n").unwrap();
        let partial = Config::load(&p).unwrap();
        assert_eq!(partial.general.activity_level, 0.2);
        assert_eq!(partial.performance, Performance::default());
    }

    #[test]
    fn hostile_values_are_clamped() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.toml");
        std::fs::write(&p, "[general]\ncharacter_height = 100000.0\nactivity_level = -4.0\nactive_characters = ['a','b','c','d','e','f']\n[performance]\nactive_fps = 100000.0\nidle_fps = 0.0\n").unwrap();
        let c = Config::load(&p).unwrap();
        assert_eq!(c.general.character_height, 400.0);
        assert_eq!(c.general.activity_level, 0.0);
        assert_eq!(c.general.active_characters.len(), MAX_ACTIVE_CHARACTERS);
        assert_eq!(c.performance.active_fps, 120.0);
        assert_eq!(c.performance.idle_fps, 1.0);
    }

    #[test]
    fn corrupt_file_is_backed_up_not_lost() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.toml");
        std::fs::write(&p, "this is [not toml").unwrap();
        assert_eq!(Config::load_or_default(&p), Config::default());
        assert!(dir.path().join("config.toml.broken").exists());
        assert_eq!(Config::load_or_default(&dir.path().join("missing.toml")), Config::default());
    }
}
