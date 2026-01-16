# Torrent Player

A GTK4 torrent-based video player that streams content without requiring full downloads.

## Features

- 🎬 **Torrent Streaming** - Play video from torrents without full download
- 📺 **Chromecast Support** - Cast to Chromecast devices with auto-discovery
- 🔄 **FFmpeg Transcoding** - Auto-convert unsupported formats (AVI, WMV, etc.)
- 📝 **Metadata Display** - Auto-fetch movie/show info from iTunes/IMDb
- 💾 **Settings Persistence** - Remember preferences between sessions
- 🎮 **Dual Output Mode** - Switch between local MPV and Chromecast playback

## Requirements

- Rust 1.70+
- GTK4 development libraries
- MPV player
- FFmpeg (for transcoding)

### Ubuntu/Debian

```bash
sudo apt install libgtk-4-dev mpv ffmpeg
```

## Building

```bash
# Clone and build
git clone <repo-url>
cd torrent-player
cargo build --release
```

## Installation

### From Source

```bash
cargo install --path .
```

### Debian Package

```bash
# Install cargo-deb if not already installed
cargo install cargo-deb

# Build .deb package
cargo deb

# Install
sudo dpkg -i target/debian/torrent-player_0.1.0-1_amd64.deb
```

## Usage

1. Run `torrent-player`
2. Select output mode from dropdown (MPV or Chromecast)
3. Enter magnet link or open .torrent file
4. Click a file to play

### Chromecast

1. Select "Chromecast" from output dropdown
2. Click the Cast button (network icon) to discover devices
3. Select a device from the menu
4. Click a video file to cast

**Note:** AVI, WMV, and other formats not natively supported by Chromecast are automatically transcoded via FFmpeg. Seeking is disabled during transcoding.

## Test Torrent

```
magnet:?xt=urn:btih:dd8255ecdc7ca55fb0bbf81323d87062db1f6d1c&dn=Big+Buck+Bunny
```

## Tech Stack

- **Rust** - Systems programming language
- **GTK4** - GUI toolkit (gtk4-rs)
- **librqbit** - Torrent library
- **axum** - HTTP streaming server
- **rust_cast** - Chromecast integration
- **FFmpeg** - Video transcoding

## License

MIT
