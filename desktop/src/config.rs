use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

pub const DEFAULT_EXTENSIONS: &[&str] = &[
    "mp4", "mov", "mkv", "webm", "png", "jpg", "jpeg", "webp", "gif",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub watch_folders: Vec<String>,
    #[serde(default)]
    pub device_host: String,
    #[serde(default = "default_port")]
    pub device_port: u16,
    #[serde(default)]
    pub device_pin: String,
    #[serde(default)]
    pub device_name: String,
    #[serde(default = "default_extensions")]
    pub extensions: Vec<String>,
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default = "default_true")]
    pub include_subdirectories: bool,
    #[serde(default = "default_retries")]
    pub max_retries: u32,
    #[serde(default = "default_lang")]
    pub language: String,
}

fn default_lang() -> String {
    "en".to_string()
}

fn default_port() -> u16 {
    48765
}
fn default_true() -> bool {
    true
}
fn default_retries() -> u32 {
    5
}
fn default_extensions() -> Vec<String> {
    DEFAULT_EXTENSIONS.iter().map(|s| (*s).to_string()).collect()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            watch_folders: detect_common_folders(),
            device_host: String::new(),
            device_port: default_port(),
            device_pin: String::new(),
            device_name: String::new(),
            extensions: default_extensions(),
            paused: false,
            autostart: false,
            include_subdirectories: true,
            max_retries: default_retries(),
            language: default_lang(),
        }
    }
}

/// Scans standard Windows media locations for common clip/screenshot folders.
pub fn detect_common_folders() -> Vec<String> {
    let mut found = Vec::new();
    let mut push_if_exists = |p: PathBuf| {
        if p.exists() && p.is_dir() {
            let s = p.to_string_lossy().to_string();
            if !found.iter().any(|x: &String| x.eq_ignore_ascii_case(&s)) {
                found.push(s);
            }
        }
    };

    if let Some(videos) = dirs::video_dir() {
        let mut had_sub = false;
        for sub in ["NVIDIA", "Captures", "OBS", "Radeon ReLive", "SteelSeries Moments"] {
            let p = videos.join(sub);
            if p.exists() && p.is_dir() {
                push_if_exists(p);
                had_sub = true;
            }
        }
        if !had_sub {
            push_if_exists(videos);
        }
    }
    if let Some(pics) = dirs::picture_dir() {
        push_if_exists(pics.join("Screenshots"));
    }
    if let Some(docs) = dirs::document_dir() {
        push_if_exists(docs.join("ShareX").join("Screenshots"));
    }
    found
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
                    cfg.device_port = default_port();
                }
                if cfg.extensions.is_empty() {
                    cfg.extensions = default_extensions();
                }
                if cfg.max_retries == 0 {
                    cfg.max_retries = default_retries();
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
