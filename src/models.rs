use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub path: PathBuf,
    pub filename: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub year: Option<u32>,
    pub genre: Option<String>,
    pub duration: Option<Duration>,
    pub has_cover: bool,
    pub track_number: Option<u32>,
    pub mtime: Option<u64>,
}

impl Track {
    pub fn display_title(&self) -> String {
        self.title
            .clone()
            .or_else(|| Some(self.filename.clone()))
            .unwrap_or_else(|| "Unknown Title".to_string())
    }

    pub fn display_artist(&self) -> String {
        self.artist
            .clone()
            .unwrap_or_else(|| "Unknown Artist".to_string())
    }

    pub fn display_album(&self) -> String {
        self.album
            .clone()
            .unwrap_or_else(|| "Unknown Album".to_string())
    }

    pub fn display_duration(&self) -> String {
        match self.duration {
            Some(d) => {
                let secs = d.as_secs();
                let mins = secs / 60;
                let secs = secs % 60;
                format!("{:02}:{:02}", mins, secs)
            }
            None => "--:--".to_string(),
        }
    }

    pub fn relative_path(&self, base: &std::path::Path) -> String {
        self.path
            .strip_prefix(base)
            .unwrap_or(&self.path)
            .to_string_lossy()
            .to_string()
    }
}
