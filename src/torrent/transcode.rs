//! FFmpeg transcoding module for Chromecast compatibility
//! 
//! Converts unsupported formats (AVI, WMV, etc.) to MP4/H.264+AAC on-the-fly.

use std::process::{Command, Stdio, Child};
use std::io::{Read, Write};
use tokio::sync::mpsc;
use tracing::{info, error};

/// File extensions that need transcoding for Chromecast
const TRANSCODE_EXTENSIONS: &[&str] = &[
    ".avi",
    ".wmv", 
    ".flv",
    ".mov",
    ".mpeg",
    ".mpg",
    ".3gp",
    ".divx",
    ".xvid",
    ".ts",
];

/// Check if a file needs transcoding based on extension
pub fn needs_transcode(filename: &str) -> bool {
    let lower = filename.to_lowercase();
    TRANSCODE_EXTENSIONS.iter().any(|ext| lower.ends_with(ext))
}

/// Spawn FFmpeg process for transcoding
/// Returns (child process, stdin writer) - write source data to stdin, read transcoded data from stdout
pub fn spawn_ffmpeg() -> Result<Child, std::io::Error> {
    Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel", "error",
            "-i", "pipe:0",           // Read from stdin
            "-c:v", "libx264",        // H.264 video codec
            "-preset", "fast",        // Good balance of speed and quality
            "-crf", "18",             // High quality (lower = better, 18 is visually lossless)
            "-profile:v", "high",     // High profile for compatibility
            "-level", "4.1",          // Level 4.1 for most devices
            "-c:a", "aac",            // AAC audio codec
            "-b:a", "256k",           // Higher audio bitrate
            "-ac", "2",               // Stereo audio
            "-f", "mp4",              // MP4 container
            "-movflags", "frag_keyframe+empty_moov+faststart", // Fragmented MP4 for streaming
            "pipe:1",                 // Output to stdout
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
}

/// Check if FFmpeg is available
pub fn ffmpeg_available() -> bool {
    Command::new("ffmpeg")
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_needs_transcode() {
        assert!(needs_transcode("movie.avi"));
        assert!(needs_transcode("MOVIE.AVI"));
        assert!(needs_transcode("video.wmv"));
        assert!(!needs_transcode("video.mp4"));
        assert!(!needs_transcode("video.mkv"));
        assert!(!needs_transcode("video.webm"));
    }
}
