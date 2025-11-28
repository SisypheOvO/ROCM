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
        let mut candidates = Vec::new();

        // Windows paths
        #[cfg(target_os = "windows")]
        {
            // %LOCALAPPDATA%\osu! (most common)
            if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
                candidates.push(PathBuf::from(local_appdata).join("osu!"));
            }

            // %USERPROFILE%\osu!
            if let Ok(userprofile) = std::env::var("USERPROFILE") {
                candidates.push(PathBuf::from(userprofile).join("osu!"));
            }

            // Common drive letters
            for drive in ['C', 'D', 'E', 'F', 'G'] {
                candidates.push(PathBuf::from(format!("{}:/osu!", drive)));
            }
        }

        // Linux paths (osu! via Wine/Lutris)
        #[cfg(target_os = "linux")]
        {
            if let Ok(home) = std::env::var("HOME") {
                let home = PathBuf::from(home);

                // osu-wine installation
                candidates.push(home.join(".local/share/osu!"));

                // Wine prefix paths
                candidates.push(
                    home.join(".wine/drive_c/users")
                        .join(std::env::var("USER").unwrap_or_default())
                        .join("AppData/Local/osu!"),
                );

                // Lutris
                candidates.push(home.join("Games/osu"));

                // Other common paths
                candidates.push(home.join(".osu"));
            }

            candidates.push(PathBuf::from("/opt/osu!"));
        }

        // macOS paths
        #[cfg(target_os = "macos")]
        {
            if let Ok(home) = std::env::var("HOME") {
                let home = PathBuf::from(home);

                // Application Support
                candidates.push(home.join("Library/Application Support/osu!"));

                // Wine paths
                candidates.push(
                    home.join(".wine/drive_c/users")
                        .join(std::env::var("USER").unwrap_or_default())
                        .join("AppData/Local/osu!"),
                );

                candidates.push(home.join(".osu"));
            }
        }

        let executable = "osu!.exe"; // Still check for .exe even on Linux/Mac (Wine)

        candidates
            .into_iter()
            .find(|p| p.join(executable).exists())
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
