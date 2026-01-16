//! GTK4 Application setup

use gtk4::prelude::*;
use gtk4::{gio, Application};
use crate::window::TorrentPlayerWindow;

const APP_ID: &str = "com.torrentplayer.TorrentPlayer";

/// Main application struct
pub struct TorrentPlayerApp {
    app: Application,
}

impl TorrentPlayerApp {
    pub fn new() -> Self {
        let app = Application::builder()
            .application_id(APP_ID)
            .flags(gio::ApplicationFlags::HANDLES_OPEN)
            .build();

        // Connect to activate signal
        app.connect_activate(|app| {
            let window = TorrentPlayerWindow::new(app);
            window.present();
        });

        // Handle file/magnet opening
        app.connect_open(|app, files, _| {
            let window = TorrentPlayerWindow::new(app);
            
            // Handle first file/URI
            if let Some(file) = files.first() {
                let uri = file.uri().to_string();
                window.open_torrent(&uri);
            }
            
            window.present();
        });

        Self { app }
    }

    pub fn run(&self) -> i32 {
        self.app.run().into()
    }
}

impl Default for TorrentPlayerApp {
    fn default() -> Self {
        Self::new()
    }
}
