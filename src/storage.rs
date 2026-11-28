use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use directories::ProjectDirs;

use crate::models::ScanEntry;

/// Persists the API key and the scan history in the user's config directory.
pub struct Storage {
    dir: PathBuf,
}

impl Storage {
    pub fn new() -> Result<Self> {
        let dir = ProjectDirs::from("com", "VirustotalDesktop", "virustotal-desktop-rs")
            .context("Could not determine the application data directory")?
            .config_dir()
            .to_path_buf();
        std::fs::create_dir_all(&dir)?;
        Ok(Self { dir })
    }

    pub fn app_dir(&self) -> &Path {
        &self.dir
    }

    fn key_path(&self) -> PathBuf {
        self.dir.join("api_key.txt")
    }

    fn history_path(&self) -> PathBuf {
        self.dir.join("history.json")
    }

    pub fn api_key(&self) -> String {
        std::fs::read_to_string(self.key_path())
            .unwrap_or_default()
            .trim()
            .to_owned()
    }

    pub fn save_api_key(&self, key: &str) -> Result<()> {
        std::fs::write(self.key_path(), key.trim())?;
        Ok(())
    }

    pub fn delete_api_key(&self) -> Result<()> {
        match std::fs::remove_file(self.key_path()) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn history(&self) -> Vec<ScanEntry> {
        let Ok(raw) = std::fs::read_to_string(self.history_path()) else {
            return Vec::new();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save_history(&self, entries: &[ScanEntry]) -> Result<()> {
        let raw = serde_json::to_string_pretty(entries)?;
        std::fs::write(self.history_path(), raw)?;
        Ok(())
    }
}
