# Torrent Player - AI Context

## Project Status: WORKING ✅

### What Works
- ✅ GTK4 UI with file list and resizable panes
- ✅ Magnet link and .torrent file support
- ✅ HTTP streaming server with Range request support
- ✅ MPV player launch (external window)
- ✅ Chromecast discovery and casting
- ✅ FFmpeg transcoding for unsupported formats (AVI, WMV, etc.)
- ✅ Output mode switcher (MPV vs Chromecast)
- ✅ Metadata fetching from iTunes/IMDb APIs
- ✅ Settings persistence (torrent path, output mode, cast device)
- ✅ .deb package generation

### Known Limitations
- LG webOS TVs: TLS certificate version mismatch with rustls
- Seeking disabled for transcoded content (live stream limitation)

## Tech Stack
- Rust + GTK4 (gtk4-rs 0.7.3)
- librqbit v8.1.1 (torrent library)
- axum 0.8 (HTTP streaming)
- rust_cast 0.21 (Chromecast)
- FFmpeg (transcoding)

## Key Files
- `src/window.rs` - Main UI window
- `src/torrent/session.rs` - Torrent + HTTP server
- `src/torrent/transcode.rs` - FFmpeg transcoding
- `src/cast/mod.rs` - Chromecast integration
- `src/settings.rs` - Settings persistence
- `src/metadata/mod.rs` - Metadata fetcher

## Build Commands
```bash
cargo build          # Development build
cargo deb            # Build .deb package
```

## Dependencies
- Runtime: mpv, libgtk-4-1, ffmpeg
- Build: libgtk-4-dev
