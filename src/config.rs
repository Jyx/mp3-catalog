use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Configuration that persists user preferences
#[derive(Debug, Serialize, Deserialize, Default)]
pub struct Config {
    /// Source directory containing audio files
    pub input: Option<PathBuf>,

    /// Output directory for generated files
    pub output: Option<PathBuf>,

    /// Traverse subdirectories recursively
    #[serde(default)]
    pub traverse: bool,

    /// Start HTTP server after generating catalog
    #[serde(default)]
    pub serve: bool,

    /// Port for HTTP server
    #[serde(default = "default_port")]
    pub port: u16,

    /// Extract and embed cover art
    #[serde(default)]
    pub extract_covers: bool,

    /// Generate M3U playlist
    #[serde(default)]
    pub generate_m3u: bool,
}

fn default_port() -> u16 {
    8080
}

impl Config {
    /// Get the path to the config file
    fn config_path() -> Result<PathBuf> {
        let config_dir = dirs::config_dir()
            .context("Could not determine config directory")?
            .join("mp3-catalog");
        std::fs::create_dir_all(&config_dir)?;
        Ok(config_dir.join("config.toml"))
    }

    /// Load config from file, or return default if not exists
    pub fn load() -> Result<Self> {
        let path = Self::config_path()?;

        if path.exists() {
            let content = std::fs::read_to_string(&path)
                .with_context(|| format!("Failed to read config from {}", path.display()))?;
            let config: Config = toml::from_str(&content)
                .with_context(|| format!("Failed to parse config from {}", path.display()))?;
            Ok(config)
        } else {
            Ok(Config::default())
        }
    }

    /// Save config to file
    pub fn save(&self) -> Result<()> {
        let path = Self::config_path()?;
        let content = toml::to_string_pretty(self).context("Failed to serialize config")?;
        std::fs::write(&path, content)
            .with_context(|| format!("Failed to write config to {}", path.display()))?;
        Ok(())
    }
}
