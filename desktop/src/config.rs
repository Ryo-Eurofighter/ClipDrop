use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

pub const DEFAULT_EXTENSIONS: &[&str] = &[
    "mp4", "mov", "mkv", "webm", "png", "jpg", "jpeg", "webp", "gif",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub watch_folders: Vec<String>,
    pub device_host: String,
    pub device_port: u16,
    pub device_pin: String,
    pub device_name: String,
    pub extensions: Vec<String>,
    pub paused: bool,
    pub autostart: bool,
    pub ui_port: u16,
    pub open_dashboard_on_start: bool,
    pub include_subdirectories: bool,
    pub max_retries: u32,
}

impl Default for AppConfig {
    fn default() -> Self {
        let mut default_folders = Vec::new();
        if let Some(videos) = dirs::video_dir() {
            if videos.exists() {
                default_folders.push(videos.to_string_lossy().to_string());
            }
        }
        Self {
            watch_folders: default_folders,
            device_host: String::new(),
            device_port: 48765,
            device_pin: String::new(),
            device_name: String::new(),
            extensions: DEFAULT_EXTENSIONS.iter().map(|s| (*s).to_string()).collect(),
            paused: false,
            autostart: false,
            ui_port: 48770,
            open_dashboard_on_start: true,
            include_subdirectories: true,
            max_retries: 5,
        }
    }
}

impl AppConfig {
    pub fn config_dir() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("ClipDrop")
    }

    pub fn config_path() -> PathBuf {
        Self::config_dir().join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&raw) {
                if cfg.device_port == 0 {
                    cfg.device_port = 48765;
                }
                if cfg.ui_port == 0 {
                    cfg.ui_port = 48770;
                }
                if cfg.extensions.is_empty() {
                    cfg.extensions = DEFAULT_EXTENSIONS.iter().map(|s| (*s).to_string()).collect();
                }
                if cfg.max_retries == 0 {
                    cfg.max_retries = 5;
                }
                return cfg;
            }
        }
        let cfg = Self::default();
        let _ = cfg.save();
        cfg
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = Self::config_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("Failed to create config dir: {e}"))?;
        let data = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize config: {e}"))?;
        fs::write(Self::config_path(), data).map_err(|e| format!("Failed to write config: {e}"))?;
        Ok(())
    }
}
