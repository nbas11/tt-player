use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// Cached file info for a torrent
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedFileInfo {
    pub name: String,
    pub size: u64,
    pub index: usize,
}

/// Cached torrent information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedTorrentInfo {
    pub name: String,
    pub files: Vec<CachedFileInfo>,
    pub total_size: u64,
}

/// Application settings that persist between sessions
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppSettings {
    /// Last used torrent URL or file path
    pub last_torrent: Option<String>,
    
    /// Cached torrent metadata (so we don't need to re-load)
    pub cached_torrent: Option<CachedTorrentInfo>,
    
    /// Selected output mode: "mpv" or "chromecast"
    pub output_mode: Option<String>,
    
    /// Last selected cast device IP (for quick re-selection)
    pub cast_device_ip: Option<String>,
    
    /// Last selected cast device name
    pub cast_device_name: Option<String>,
    
    /// Window width
    pub window_width: Option<i32>,
    
    /// Window height
    pub window_height: Option<i32>,
}

impl AppSettings {
    /// Get the settings file path
    fn settings_path() -> PathBuf {
        let config_dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("torrent-player");
        
        // Create config directory if it doesn't exist
        let _ = fs::create_dir_all(&config_dir);
        
        config_dir.join("settings.json")
    }
    
    /// Load settings from disk
    pub fn load() -> Self {
        let path = Self::settings_path();
        
        if path.exists() {
            match fs::read_to_string(&path) {
                Ok(contents) => {
                    match serde_json::from_str(&contents) {
                        Ok(settings) => {
                            tracing::info!("Loaded settings from {:?}", path);
                            return settings;
                        }
                        Err(e) => {
                            tracing::warn!("Failed to parse settings: {}", e);
                        }
                    }
                }
                Err(e) => {
                    tracing::warn!("Failed to read settings file: {}", e);
                }
            }
        }
        
        Self::default()
    }
    
    /// Save settings to disk
    pub fn save(&self) -> Result<(), Box<dyn std::error::Error>> {
        let path = Self::settings_path();
        let contents = serde_json::to_string_pretty(self)?;
        fs::write(&path, contents)?;
        tracing::info!("Saved settings to {:?}", path);
        Ok(())
    }
}
