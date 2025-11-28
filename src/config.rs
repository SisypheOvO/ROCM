use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Serialize, Deserialize)]
pub struct Config {
    pub osu_path: PathBuf,
    pub proxy: Option<String>,
    pub osu_api_token: Option<String>,
    #[serde(default = "default_workers")]
    pub workers: usize,
    #[serde(default = "default_delay_ms")]
    pub delay_ms: u64,
    pub download_dir: Option<PathBuf>,
}

fn default_workers() -> usize {
    5
}
fn default_delay_ms() -> u64 {
    1000
}

impl Config {
    pub fn load() -> Result<Self> {
        let config_paths = [
            PathBuf::from("config.toml"),
            dirs::config_dir()
                .map(|d| d.join("ROCM/config.toml"))
                .unwrap_or_default(),
        ];

        for path in &config_paths {
            if path.exists() {
                let content = std::fs::read_to_string(path)?;
                return toml::from_str(&content).context("Failed to parse config.toml");
            }
        }

        // Auto-detect if no config file found
        Self::auto_detect()
    }

    fn auto_detect() -> Result<Self> {
        let osu_path = Self::find_osu_path().context("Failed to find osu! installation path")?;

        Ok(Self {
            osu_path,
            proxy: None,
            osu_api_token: None,
            workers: default_workers(),
            delay_ms: default_delay_ms(),
            download_dir: None,
        })
    }

    fn find_osu_path() -> Option<PathBuf> {
        let candidates = vec![
            std::env::var("LOCALAPPDATA")
                .ok()
                .map(|p| PathBuf::from(p).join("osu!")),
            Some(PathBuf::from("C:/osu!")),
            Some(PathBuf::from("D:/osu!")),
        ];

        candidates
            .into_iter()
            .flatten()
            .find(|p| p.join("osu!.exe").exists())
    }

    pub fn osu_db_path(&self) -> PathBuf {
        self.osu_path.join("osu!.db")
    }

    pub fn collection_db_path(&self) -> PathBuf {
        self.osu_path.join("collection.db")
    }

    pub fn songs_path(&self) -> PathBuf {
        self.osu_path.join("Songs")
    }

    pub fn download_path(&self) -> PathBuf {
        self.download_dir
            .clone()
            .unwrap_or_else(|| self.songs_path())
    }
}
