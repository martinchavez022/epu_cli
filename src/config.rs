use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Default)]
pub struct Config {
    pub library_path: Option<String>,
}

fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("epub_cli").join("config.toml"))
}

impl Config {
    pub fn load() -> Self {
        config_path()
            .and_then(|p| fs::read_to_string(&p).ok())
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<()> {
        let path = config_path().context("no config directory available")?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).context("creating config directory")?;
        }
        let content = toml::to_string(self)?;
        fs::write(&path, content)?;
        Ok(())
    }

    pub fn set_library_path(&mut self, path: &Path) {
        self.library_path = Some(path.to_string_lossy().to_string());
    }

    pub fn resolved_library_path(&self) -> Option<PathBuf> {
        self.library_path.as_ref().map(|s| {
            if let Some(rest) = s.strip_prefix("~/") {
                if let Some(home) = dirs::home_dir() {
                    return home.join(rest);
                }
            }
            PathBuf::from(s)
        })
    }
}
