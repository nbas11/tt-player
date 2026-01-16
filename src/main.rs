//! Torrent Video Streaming Player
//! 
//! A GTK4 application that streams video from torrents using librqbit and MPV.

mod app;
mod window;
mod torrent;
mod player;
mod ui;
mod metadata;
mod cast;
mod settings;

use tracing_subscriber::prelude::*;

fn main() {
    // Initialize logging
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer())
        .with(tracing_subscriber::EnvFilter::from_default_env()
            .add_directive("torrent_player=info".parse().unwrap())
            .add_directive("librqbit=info".parse().unwrap()))
        .init();

    tracing::info!("Starting Torrent Player");

    // Run the GTK application
    let app = app::TorrentPlayerApp::new();
    std::process::exit(app.run());
}
