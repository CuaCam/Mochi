use std::path::PathBuf;

/// All user data is local. `MOCHI_HOME` overrides the location (used by tests and portable installs).
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
}

impl AppPaths {
    pub fn discover() -> Self {
        if let Some(home) = std::env::var_os("MOCHI_HOME") {
            let h = PathBuf::from(home);
            return Self { config_dir: h.join("config"), data_dir: h.join("data") };
        }
        match directories::ProjectDirs::from("", "", "mochi") {
            Some(d) => Self { config_dir: d.config_dir().to_path_buf(), data_dir: d.data_dir().to_path_buf() },
            None => Self { config_dir: PathBuf::from(".mochi/config"), data_dir: PathBuf::from(".mochi/data") },
        }
    }
    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }
    pub fn characters_dir(&self) -> PathBuf {
        self.data_dir.join("characters")
    }
    pub fn memory_file(&self) -> PathBuf {
        self.data_dir.join("memory.json")
    }
    pub fn reminders_file(&self) -> PathBuf {
        self.data_dir.join("reminders.json")
    }
    pub fn plugins_dir(&self) -> PathBuf {
        self.data_dir.join("plugins")
    }
    pub fn plugin_grants_file(&self) -> PathBuf {
        self.config_dir.join("plugin-grants.toml")
    }
    pub fn log_file(&self) -> PathBuf {
        self.data_dir.join("mochi.log")
    }
}
