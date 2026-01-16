//! MPV player integration - launches external MPV for video playback

use anyhow::{anyhow, Result};
use std::process::{Command, Child};
use tracing::info;

/// MPV player wrapper - launches external MPV process
pub struct MpvPlayer {
    process: Child,
}

impl MpvPlayer {
    /// Create a new MPV player in standalone window mode
    pub fn new(stream_url: &str, file_size: u64) -> Result<Self> {
        Self::new_with_options(stream_url, file_size, None)
    }

    /// Create a new MPV player embedded in a window with the given XID
    pub fn new_embedded(stream_url: &str, file_size: u64, window_id: u64) -> Result<Self> {
        Self::new_with_options(stream_url, file_size, Some(window_id))
    }

    /// Internal constructor with optional window embedding
    fn new_with_options(stream_url: &str, file_size: u64, embed_wid: Option<u64>) -> Result<Self> {
        info!("Launching MPV player for: {}", stream_url);

        // Calculate cache settings based on file size
        let (cache_secs, demuxer_max_bytes, demuxer_readahead) = Self::calculate_cache_settings(file_size);
        
        info!("MPV cache settings: cache-secs={}, demuxer-max-bytes={}MiB, readahead={}s", 
            cache_secs, demuxer_max_bytes, demuxer_readahead);

        let mut cmd = Command::new("mpv");
        
        // Basic streaming options
        cmd.arg("--cache=yes")
            .arg(format!("--cache-secs={}", cache_secs))
            .arg(format!("--demuxer-max-bytes={}MiB", demuxer_max_bytes))
            .arg(format!("--demuxer-readahead-secs={}", demuxer_readahead))
            .arg("--osd-level=1");

        // Embedding options
        if let Some(wid) = embed_wid {
            info!("Embedding MPV in window ID: {}", wid);
            cmd.arg(format!("--wid={}", wid))
               .arg("--no-border")
               .arg("--keepaspect")
               // Disable hardware decoding for embedding to prevent black screen/compositing issues
               .arg("--hwdec=no") 
               // Use GPU output with X11 context
               .arg("--vo=gpu")
               .arg("--gpu-context=x11"); 
        } else {
            cmd.arg("--force-window=yes")
               .arg("--keep-open=yes")
               .arg("--hwdec=auto-safe");
        }

        cmd.arg(stream_url);

        let process = cmd.spawn()
            .map_err(|e| anyhow!("Failed to launch MPV. Make sure mpv is installed: {}", e))?;

        info!("MPV player launched with PID: {}", process.id());

        Ok(Self { process })
    }

    /// Calculate cache settings based on file size
    fn calculate_cache_settings(file_size: u64) -> (u32, u32, u32) {
        let size_mb = file_size / (1024 * 1024);
        
        match size_mb {
            0..=500 => (15, 50, 15),
            501..=2048 => (30, 100, 30),
            2049..=10240 => (60, 200, 60),
            _ => (120, 500, 120),
        }
    }

    /// Stop playback
    pub fn stop(&mut self) -> Result<()> {
        let _ = self.process.kill();
        Ok(())
    }
}

impl Drop for MpvPlayer {
    fn drop(&mut self) {
        info!("Stopping MPV player");
        let _ = self.stop();
    }
}

