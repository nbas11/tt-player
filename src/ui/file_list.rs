//! File list UI components

use gtk4::prelude::*;
use gtk4::{Box, Label, Orientation};
use std::sync::Arc;

use crate::torrent::{TorrentSession, TorrentFile};

/// Information passed between threads for torrent loading
pub struct TorrentInfo {
    pub session: Option<Arc<TorrentSession>>,
    pub files: Vec<TorrentFile>,
    pub name: String,
    pub error: Option<String>,
}

/// A file list item widget
pub struct FileListItem {
    container: Box,
}

impl FileListItem {
    pub fn new(name: &str, size: u64, index: usize) -> Self {
        let container = Box::new(Orientation::Vertical, 4);
        container.set_margin_start(8);
        container.set_margin_end(8);
        container.set_margin_top(8);
        container.set_margin_bottom(8);

        // Store file index as widget data
        unsafe {
            container.set_data("file-index", index);
        }

        // File name label
        let name_label = Label::new(Some(name));
        name_label.set_halign(gtk4::Align::Start);
        name_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
        name_label.add_css_class("heading");
        container.append(&name_label);

        // File size label
        let size_str = Self::format_size(size);
        let size_label = Label::new(Some(&size_str));
        size_label.set_halign(gtk4::Align::Start);
        size_label.add_css_class("dim-label");
        size_label.add_css_class("caption");
        container.append(&size_label);

        Self { container }
    }

    pub fn widget(&self) -> Box {
        self.container.clone()
    }

    fn format_size(bytes: u64) -> String {
        const KB: u64 = 1024;
        const MB: u64 = KB * 1024;
        const GB: u64 = MB * 1024;

        if bytes >= GB {
            format!("{:.2} GB", bytes as f64 / GB as f64)
        } else if bytes >= MB {
            format!("{:.2} MB", bytes as f64 / MB as f64)
        } else if bytes >= KB {
            format!("{:.2} KB", bytes as f64 / KB as f64)
        } else {
            format!("{} bytes", bytes)
        }
    }
}
