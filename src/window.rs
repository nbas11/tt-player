//! Main application window

use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box, Button, DrawingArea, Entry, FileChooserAction,
    FileChooserNative, FileFilter, HeaderBar, Label, ListBox, ListBoxRow,
    Orientation, ProgressBar, ScrolledWindow, Separator, PolicyType, Align, Justification,
    Picture, Popover, Spinner, MenuButton, Paned, DropDown, StringList, Scale, Adjustment,
};
use glib::clone;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::collections::HashSet;
 // Ensure Pixbuf is available

use crate::torrent::TorrentSession;
use crate::player::MpvPlayer;
use crate::ui::FileListItem;



/// Main application window
pub struct TorrentPlayerWindow {
    window: ApplicationWindow,
    torrent_entry: Entry,
    file_list: ListBox,
    progress_bar: ProgressBar,
    status_label: Label,
    player_container: Box,
    session: Rc<RefCell<Option<Arc<TorrentSession>>>>,
    player: Rc<RefCell<Option<MpvPlayer>>>,
    output_mode: Rc<RefCell<OutputMode>>,
    cast_controller: Rc<RefCell<Option<crate::cast::CastController>>>,
    selected_device: Rc<RefCell<Option<crate::cast::CastDeviceModel>>>,
    settings: Rc<RefCell<crate::settings::AppSettings>>,
}

#[derive(Clone, Copy, PartialEq)]
enum OutputMode {
    Mpv,
    Chromecast,
}

impl TorrentPlayerWindow {
    pub fn new(app: &Application) -> Self {
        // Create header bar
        let header = HeaderBar::new();
        
        // Open file button
        let open_button = Button::with_label("Open .torrent");
        header.pack_start(&open_button);

        // Output mode selector
        let output_mode = Rc::new(RefCell::new(OutputMode::Mpv));
        let mode_list = StringList::new(&["MPV (Local)", "Chromecast"]);
        let mode_dropdown = DropDown::new(Some(mode_list), None::<gtk4::Expression>);
        mode_dropdown.set_selected(0); // Default to MPV
        
        let output_mode_clone = output_mode.clone();
        mode_dropdown.connect_selected_notify(move |dropdown| {
            let selected = dropdown.selected();
            *output_mode_clone.borrow_mut() = if selected == 0 {
                OutputMode::Mpv
            } else {
                OutputMode::Chromecast
            };
        });
        
        header.pack_end(&mode_dropdown);

        // Cast button with icon
        let cast_button = MenuButton::new();
        let cast_icon = gtk4::Image::from_icon_name("network-transmit-receive-symbolic");
        cast_button.set_child(Some(&cast_icon));
        cast_button.set_tooltip_text(Some("Cast to Chromecast"));
        
        let cast_popover = Popover::new();
        let cast_box = Box::new(Orientation::Vertical, 6);
        cast_box.set_margin_start(12);
        cast_box.set_margin_end(12);
        cast_box.set_margin_top(12);
        cast_box.set_margin_bottom(12);
        
        let cast_status_label = Label::new(Some("Select device..."));
        cast_box.append(&cast_status_label);
        
        // Scan button
        let scan_button = Button::with_label("Scan Network");
        cast_box.append(&scan_button);
        
        let device_list = Box::new(Orientation::Vertical, 4);
        cast_box.append(&device_list);
        
        cast_popover.set_child(Some(&cast_box));
        cast_button.set_popover(Some(&cast_popover));
        
        header.pack_end(&cast_button);

        // Main vertical layout
        let main_box = Box::new(Orientation::Vertical, 0);

        // Torrent input section
        let input_box = Box::new(Orientation::Horizontal, 8);
        input_box.set_margin_start(12);
        input_box.set_margin_end(12);
        input_box.set_margin_top(12);
        input_box.set_margin_bottom(12);
        
        let torrent_entry = Entry::builder()
            .placeholder_text("Paste magnet link or torrent URL...")
            .hexpand(true)
            .build();
        
        // Clean up any control characters when text changes (e.g., from drag & drop)
        torrent_entry.connect_changed(|entry| {
            let text = entry.text();
            // Remove control chars, trim whitespace/newlines, and handle file:// URIs
            let mut cleaned: String = text.chars().filter(|c| !c.is_control()).collect();
            cleaned = cleaned.trim().to_string();
            // Handle file:// URI prefix from drag & drop
            if cleaned.starts_with("file://") {
                cleaned = cleaned.strip_prefix("file://").unwrap_or(&cleaned).to_string();
            }
            if cleaned != text.as_str() {
                entry.set_text(&cleaned);
            }
        });
        
        let add_button = Button::with_label("Add");
        add_button.add_css_class("suggested-action");
        
        input_box.append(&torrent_entry);
        input_box.append(&add_button);
        main_box.append(&input_box);

        // Separator
        main_box.append(&Separator::new(Orientation::Horizontal));

        // Content area (player + file list) with resizable pane
        let content_paned = Paned::new(Orientation::Horizontal);
        content_paned.set_vexpand(true);
        content_paned.set_position(650); // Default position - more space for file list
        content_paned.set_wide_handle(true);

        // Video player container
        let player_container = Box::new(Orientation::Vertical, 0);
        player_container.set_hexpand(true);
        player_container.set_vexpand(true);
        player_container.add_css_class("player-container");
        
        // Placeholder when no video
        let placeholder = Label::new(Some("Select a video file to play"));
        placeholder.add_css_class("dim-label");
        player_container.append(&placeholder);
        
        content_paned.set_start_child(Some(&player_container));

        // File list sidebar (now resizable)
        let sidebar = Box::new(Orientation::Vertical, 0);
        sidebar.set_width_request(250);
        
        let sidebar_label = Label::new(Some("Files"));
        sidebar_label.add_css_class("heading");
        sidebar_label.set_margin_start(8);
        sidebar_label.set_margin_end(8);
        sidebar_label.set_margin_top(8);
        sidebar_label.set_margin_bottom(8);
        sidebar.append(&sidebar_label);

        let scrolled = ScrolledWindow::new();
        scrolled.set_vexpand(true);
        
        let file_list = ListBox::new();
        file_list.set_selection_mode(gtk4::SelectionMode::Single);
        file_list.add_css_class("navigation-sidebar");
        scrolled.set_child(Some(&file_list));
        
        sidebar.append(&scrolled);
        content_paned.set_end_child(Some(&sidebar));

        main_box.append(&content_paned);

        // Status bar
        let status_box = Box::new(Orientation::Horizontal, 8);
        status_box.set_margin_start(8);
        status_box.set_margin_end(8);
        status_box.set_margin_top(8);
        status_box.set_margin_bottom(8);
        
        let status_label = Label::new(Some("Ready"));
        status_label.set_hexpand(true);
        status_label.set_halign(gtk4::Align::Start);
        
        let progress_bar = ProgressBar::new();
        progress_bar.set_width_request(200);
        progress_bar.set_show_text(true);
        
        status_box.append(&status_label);
        status_box.append(&progress_bar);
        main_box.append(&Separator::new(Orientation::Horizontal));
        main_box.append(&status_box);

        // Create window
        let window = ApplicationWindow::builder()
            .application(app)
            .title("Torrent Player")
            .default_width(1200)
            .default_height(700)
            .child(&main_box)
            .build();
        
        window.set_titlebar(Some(&header));

        // Apply CSS
        Self::load_css();

        let session: Rc<RefCell<Option<Arc<TorrentSession>>>> = Rc::new(RefCell::new(None));
        let player: Rc<RefCell<Option<MpvPlayer>>> = Rc::new(RefCell::new(None));

        // Load settings
        let settings = Rc::new(RefCell::new(crate::settings::AppSettings::load()));
        
        // Apply saved output mode
        {
            let s = settings.borrow();
            if let Some(mode) = &s.output_mode {
                if mode == "chromecast" {
                    *output_mode.borrow_mut() = OutputMode::Chromecast;
                    mode_dropdown.set_selected(1);
                }
            }
            // Apply saved torrent (trim any garbage chars)
            if let Some(torrent) = &s.last_torrent {
                torrent_entry.set_text(torrent.trim());
            }
        }

        let instance = Self {
            window,
            torrent_entry,
            file_list,
            progress_bar,
            status_label,
            player_container,
            session: Rc::new(RefCell::new(None)),
            player: Rc::new(RefCell::new(None)),
            output_mode: output_mode.clone(),
            cast_controller: Rc::new(RefCell::new(None)),
            selected_device: Rc::new(RefCell::new(None)),
            settings,
        };

        // Connect Cast signals
        {
            let cast_status = cast_status_label.clone();
            let device_list = device_list.clone();
            
            // Clone dependencies for play_file
            let session = instance.session.clone();
            let player = instance.player.clone();
            let status_label = instance.status_label.clone();
            let progress_bar = instance.progress_bar.clone();
            let player_container = instance.player_container.clone();
            let output_mode = instance.output_mode.clone();
            let cast_controller = instance.cast_controller.clone();
            let selected_device = instance.selected_device.clone();
            let file_list = instance.file_list.clone(); // Box<ListBox> ? No ListBox.
            
            scan_button.connect_clicked(move |_| {
                cast_status.set_text("Scanning...");
                
                // Clear old list
                while let Some(child) = device_list.first_child() {
                    device_list.remove(&child);
                }
                
                let spinner = Spinner::new();
                spinner.start();
                device_list.append(&spinner);
                
                let device_list_weak = device_list.downgrade();
                let cast_status_weak = cast_status.downgrade();
                
                // Weak refs for async block
                let session_weak = Rc::downgrade(&session);
                let player_weak = Rc::downgrade(&player);
                let status_label_weak = status_label.downgrade();
                let progress_bar_weak = progress_bar.downgrade();
                let player_container_weak = player_container.downgrade();
                let output_mode_weak = Rc::downgrade(&output_mode);
                let cast_controller_weak = Rc::downgrade(&cast_controller);
                let selected_device_weak = Rc::downgrade(&selected_device);
                let file_list_weak = file_list.downgrade();

                glib::spawn_future_local(async move {
                    // Run discovery in blocking thread
                    let devices = crate::cast::Caster::discover(std::time::Duration::from_secs(5));
                    
                    if let (Some(list), Some(status)) = (device_list_weak.upgrade(), cast_status_weak.upgrade()) {
                        // Remove spinner
                        while let Some(child) = list.first_child() {
                            list.remove(&child);
                        }
                        
                        if devices.is_empty() {
                            status.set_text("No devices found.");
                        } else {
                            status.set_text("Select Device:");
                            // Deduplicate by IP address
                            let mut seen_ips = std::collections::HashSet::new();
                            for device in devices {
                                if !seen_ips.insert(device.ip.to_string()) {
                                    continue; // Skip duplicates
                                }
                                let btn = Button::with_label(&format!("{} ({})", device.name, device.ip));
                                let d = device.clone();
                                
                                // Capture weak refs for button click
                                let session_weak = session_weak.clone();
                                let player_weak = player_weak.clone();
                                let status_label_weak = status_label_weak.clone();
                                let progress_bar_weak = progress_bar_weak.clone();
                                let player_container_weak = player_container_weak.clone();
                                let output_mode_weak = output_mode_weak.clone();
                                let cast_controller_weak = cast_controller_weak.clone();
                                let selected_device_weak = selected_device_weak.clone();
                                let file_list_weak = file_list_weak.clone();

                                btn.connect_clicked(move |_| {
                                    // Set selected device
                                    if let Some(dev_store) = selected_device_weak.upgrade() {
                                        *dev_store.borrow_mut() = Some(d.clone());
                                    }
                                    
                                    if let Some(status) = status_label_weak.upgrade() {
                                        status.set_text(&format!("Selected device: {}", d.name));
                                    }

                                    // If file is selected, play it
                                    if let (Some(list), Some(session), Some(player), Some(status), Some(prog), Some(cont), Some(mode), Some(ctrl), Some(dev)) = 
                                        (file_list_weak.upgrade(), session_weak.upgrade(), player_weak.upgrade(), status_label_weak.upgrade(), progress_bar_weak.upgrade(), player_container_weak.upgrade(), output_mode_weak.upgrade(), cast_controller_weak.upgrade(), selected_device_weak.upgrade()) {
                                        
                                        if let Some(row) = list.selected_row() {
                                            if let Some(child) = row.child() {
                                                if let Some(file_item) = child.downcast_ref::<Box>() { // gtk::Box
                                                    unsafe {
                                                        if let Some(idx_data) = file_item.data::<usize>("file-index") {
                                                            let file_index = *idx_data.as_ptr();
                                                            Self::play_file(
                                                                file_index,
                                                                session,
                                                                player,
                                                                status,
                                                                prog,
                                                                cont,
                                                                mode,
                                                                ctrl,
                                                                dev,
                                                                list.clone(),
                                                            );
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                });
                                list.append(&btn);
                            }
                        }
                        
                        // Add manual IP entry option
                        let manual_box = Box::new(Orientation::Horizontal, 5);
                        manual_box.set_margin_top(10);
                        let manual_entry = Entry::new();
                        manual_entry.set_placeholder_text(Some("Enter IP (e.g. 192.168.0.5)"));
                        manual_entry.set_hexpand(true);
                        let manual_btn = Button::with_label("Add");
                        manual_box.append(&manual_entry);
                        manual_box.append(&manual_btn);
                        list.append(&manual_box);
                        
                        // Connect manual add button
                        let entry_clone = manual_entry.clone();
                        let selected_device_weak = selected_device_weak.clone();
                        let status_label_weak = status_label_weak.clone();
                        
                        manual_btn.connect_clicked(move |_| {
                            let ip_text = entry_clone.text();
                            if let Ok(ip) = ip_text.parse::<std::net::IpAddr>() {
                                let device = crate::cast::CastDeviceModel {
                                    name: format!("Manual ({})", ip),
                                    ip,
                                    port: 8009, // Default Chromecast port
                                };
                                
                                if let Some(dev_store) = selected_device_weak.upgrade() {
                                    *dev_store.borrow_mut() = Some(device.clone());
                                }
                                
                                if let Some(status) = status_label_weak.upgrade() {
                                    status.set_text(&format!("Selected: {}", device.name));
                                }
                            } else {
                                if let Some(status) = status_label_weak.upgrade() {
                                    status.set_text("Invalid IP address");
                                }
                            }
                        });
                    }
                });
            });
        }
        
        instance.connect_signals(&open_button, &add_button);

        instance
    }

    fn load_css() {
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(include_str!("../resources/style.css"));
        
        gtk4::style_context_add_provider_for_display(
            &gtk4::gdk::Display::default().expect("Could not get default display"),
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    fn connect_signals(&self, open_button: &Button, add_button: &Button) {
        let window = self.window.clone();
        let entry = self.torrent_entry.clone();
        let file_list = self.file_list.clone();
        let status_label = self.status_label.clone();
        let progress_bar = self.progress_bar.clone();
        let player_container = self.player_container.clone();
        let session = self.session.clone();
        let player = self.player.clone();
        let output_mode = self.output_mode.clone();
        let cast_controller = self.cast_controller.clone();
        let selected_device = self.selected_device.clone();

        // Add button clicked
        add_button.connect_clicked(clone!(@weak entry, @weak file_list, @weak status_label, @weak progress_bar, @weak player_container, @strong session, @strong player, @strong output_mode, @strong cast_controller, @strong selected_device => move |_| {
            let uri = entry.text().to_string();
            if !uri.is_empty() {
                Self::load_torrent_async(
                    uri,
                    file_list,
                    status_label,
                    progress_bar,
                    player_container,
                    session.clone(),
                    player.clone(),
                    output_mode.clone(),
                    cast_controller.clone(),
                    selected_device.clone(),
                );
                entry.set_text("");
            }
        }));

        // Open file button
        open_button.connect_clicked(clone!(@weak window, @weak file_list, @weak status_label, @weak progress_bar, @weak player_container, @weak entry, @strong session, @strong player, @strong output_mode, @strong cast_controller, @strong selected_device => move |_| {
            let filter = FileFilter::new();
            filter.add_pattern("*.torrent");
            filter.set_name(Some("Torrent files"));

            let dialog = FileChooserNative::new(
                Some("Open Torrent File"),
                Some(&window),
                FileChooserAction::Open,
                Some("Open"),
                Some("Cancel"),
            );
            dialog.add_filter(&filter);

            dialog.connect_response(clone!(@weak file_list, @weak status_label, @weak progress_bar, @weak player_container, @weak entry, @strong session, @strong player, @strong output_mode, @strong cast_controller, @strong selected_device => move |dialog, response| {
                if response == gtk4::ResponseType::Accept {
                    if let Some(file) = dialog.file() {
                        if let Some(path) = file.path() {
                            // Use display() and filter out non-printable/control characters
                            let path_str: String = format!("{}", path.display())
                                .chars()
                                .filter(|c| !c.is_control())
                                .collect::<String>()
                                .trim()
                                .to_string();
                            // Save path to entry so it gets persisted on exit
                            entry.set_text(&path_str);
                            Self::load_torrent_async(
                                path_str,
                                file_list.clone(),
                                status_label.clone(),
                                progress_bar.clone(),
                                player_container.clone(),
                                session.clone(),
                                player.clone(),
                                output_mode.clone(),
                                cast_controller.clone(),
                                selected_device.clone(),
                            );
                        }
                    }
                }
            }));

            dialog.show();
        }));

        // Entry activation (Enter key)
        self.torrent_entry.connect_activate(clone!(@weak add_button => move |_| {
            add_button.emit_clicked();
        }));
    }

    fn load_torrent_async(
        uri: String,
        file_list: ListBox,
        status_label: Label,
        progress_bar: ProgressBar,
        player_container: Box,
        session: Rc<RefCell<Option<Arc<TorrentSession>>>>,
        player: Rc<RefCell<Option<MpvPlayer>>>,
        output_mode: Rc<RefCell<OutputMode>>,
        cast_controller: Rc<RefCell<Option<crate::cast::CastController>>>,
        selected_device: Rc<RefCell<Option<crate::cast::CastDeviceModel>>>,
    ) {
        status_label.set_text("Initializing session...");
        progress_bar.set_fraction(0.0);
        progress_bar.set_text(Some("Starting..."));

        // Clear existing files
        while let Some(child) = file_list.first_child() {
            file_list.remove(&child);
        }

        // Spawn async task to create session
        // IMPORTANT: This thread must stay alive to keep the tokio runtime running
        // The librqbit session spawns background tasks (DHT, trackers) that need the runtime
        let (tx, rx) = async_channel::bounded::<Result<Arc<TorrentSession>, String>>(1);
        
        std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            
            let session_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                rt.block_on(async {
                    TorrentSession::new(&uri).await
                })
            }));

            match session_result {
                Ok(Ok(sess)) => {
                    let _ = tx.send_blocking(Ok(Arc::new(sess)));
                }
                Ok(Err(e)) => {
                    let _ = tx.send_blocking(Err(format!("Session error: {}", e)));
                    return; // Thread can exit on error
                }
                Err(panic_err) => {
                    let msg = if let Some(s) = panic_err.downcast_ref::<&str>() {
                        format!("Thread panicked: {}", s)
                    } else if let Some(s) = panic_err.downcast_ref::<String>() {
                        format!("Thread panicked: {}", s)
                    } else {
                        "Thread panicked with unknown error".to_string()
                    };
                    eprintln!("{}", msg);
                    let _ = tx.send_blocking(Err(msg));
                    return; // Thread can exit on error
                }
            }

            // CRITICAL: Keep the thread alive to maintain the tokio runtime
            // This allows librqbit background tasks (DHT, trackers, peer connections) to run
            loop {
                std::thread::park(); // Block forever until app exits
            }
        });

        // Handle session creation result
        glib::spawn_future_local(clone!(@weak file_list, @weak status_label, @weak progress_bar, @weak player_container, @strong session, @strong player => async move {
            match rx.recv().await {
                Ok(Ok(sess)) => {
                    *session.borrow_mut() = Some(sess.clone());
                    
                    // Start polling for metadata and stats
                    glib::timeout_add_local(std::time::Duration::from_millis(500), clone!(@weak status_label, @weak progress_bar, @weak file_list, @weak player_container, @strong session, @strong player => @default-return glib::ControlFlow::Break, move || {
                                if let Some(current_sess) = session.borrow().as_ref() {
                                    let info = current_sess.get_info();
                                    let stats = current_sess.get_stats();
                                    
                                    // Update status bar
                                    let speed = format!("{:.2} MB/s", stats.download_speed);
                                    progress_bar.set_fraction(stats.progress);
                                    
                                    if info.files.is_empty() {
                                        // Still fetching metadata
                                        status_label.set_text("Fetching metadata...");
                                        progress_bar.set_text(Some(&format!("Fetching metadata... - {} peers", stats.peers)));
                                    } else {
                                        // Metadata received!
                                        // Only populate list if empty (first time)
                                        if file_list.first_child().is_none() {
                                            status_label.set_text(&format!("Loaded: {}", info.name));
                                            
                                            // Sort files alphabetically
                                            let mut sorted_files = info.files.clone();
                                            sorted_files.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
                                            
                                            // Populate file list
                                            for file in &sorted_files {
                                                let row = ListBoxRow::new();
                                                let item = FileListItem::new(&file.name, file.size, file.index);
                                                row.set_child(Some(&item.widget()));
                                                file_list.append(&row);
                                            }

                                            // Re-attach signal handlers for the new items
                                            let session_clone = session.clone();
                                            let player_clone = player.clone();
                                            let status_label_clone = status_label.clone();
                                            let progress_bar_clone = progress_bar.clone();
                                            let player_container_clone = player_container.clone();
                                            let output_mode_clone = output_mode.clone();
                                            let cast_controller_clone = cast_controller.clone();
                                            let selected_device_clone = selected_device.clone();
                                            let file_list_clone = file_list.clone();
                                            
                                            file_list.connect_row_activated(move |_, row| {
                                                if let Some(child) = row.child() {
                                                    if let Some(file_item) = child.downcast_ref::<Box>() {
                                                        unsafe {
                                                            if let Some(idx_data) = file_item.data::<usize>("file-index") {
                                                                let file_index = *idx_data.as_ptr();
                                                                Self::play_file(
                                                                    file_index,
                                                                    session_clone.clone(),
                                                                    player_clone.clone(),
                                                                    status_label_clone.clone(),
                                                                    progress_bar_clone.clone(),
                                                                    player_container_clone.clone(),
                                                                    output_mode_clone.clone(),
                                                                    cast_controller_clone.clone(),
                                                                    selected_device_clone.clone(),
                                                                    file_list_clone.clone(),
                                                                );
                                                            }
                                                        }
                                                    }
                                                }
                                            });
                                        }

                                        // Continue stats updates
                                        progress_bar.set_text(Some(&format!("{:.1}% - {} - {} peers", 
                                            stats.progress * 100.0,
                                            speed,
                                            stats.peers
                                        )));
                                    }
                                    
                                    glib::ControlFlow::Continue
                                } else {
                                    glib::ControlFlow::Break
                                }
                            }
                        ));
                    }
                    Ok(Err(e)) => {
                        status_label.set_text(&format!("Error: {}", e));
                        progress_bar.set_fraction(0.0);
                        progress_bar.set_text(Some("Failed"));
                    }
                    Err(_) => {
                        status_label.set_text("Error: Channel closed");
                    }
                }
            }
        ));
    }

    fn play_file(
        file_index: usize,
        session: Rc<RefCell<Option<Arc<TorrentSession>>>>,
        player: Rc<RefCell<Option<MpvPlayer>>>,
        status_label: Label,
        progress_bar: ProgressBar,
        player_container: Box,
        output_mode: Rc<RefCell<OutputMode>>,
        cast_controller: Rc<RefCell<Option<crate::cast::CastController>>>,
        selected_device: Rc<RefCell<Option<crate::cast::CastDeviceModel>>>,
        file_list: ListBox,
    ) {
        let session_guard = session.borrow();
        if let Some(sess) = session_guard.as_ref() {
            let mode = *output_mode.borrow();
            
            // Get HTTP streaming URL for the file
            let stream_url = sess.get_stream_url(file_index);
            
            // Get file size for cache settings
            let info = sess.get_info();
            let file_size = info.files.iter()
                .find(|f| f.index == file_index)
                .map(|f| f.size)
                .unwrap_or(0);
            
            status_label.set_text(&format!("Streaming file {}...", file_index));
            
            // Clear player container
            while let Some(child) = player_container.first_child() {
                player_container.remove(&child);
            }

            // Fetch metadata in background (will be used conditionally based on output mode)
            let info_name = info.name.clone();
            let (meta_tx, meta_rx) = async_channel::bounded(1);
            
            // Spawn a thread to fetch metadata to avoid blocking the UI
            std::thread::spawn(move || {
                let clean_title = crate::metadata::MetadataFetcher::clean_filename(&info_name);
                tracing::info!("Searching metadata for: '{}' (original: '{}')", clean_title, info_name);
                
                let metadata_result = crate::metadata::MetadataFetcher::fetch_metadata(&clean_title)
                    .map_err(|e| e.to_string());
                let _ = meta_tx.send_blocking(metadata_result);
            });

            // Update UI on main thread (for both modes - metadata appends after controls for Chromecast)
            let player_container_weak = player_container.downgrade();
            let mode_for_meta = mode.clone();
            glib::spawn_future_local(async move {
                if let Ok(metadata_result) = meta_rx.recv().await {
                    if let Some(container) = player_container_weak.upgrade() {
                        match metadata_result {
                            Ok(meta) => {
                                tracing::info!("Found metadata: {} ({})", meta.title, meta.year);
                                
                                // For MPV mode, clear container first. For Chromecast, append after controls
                                if mode_for_meta == OutputMode::Mpv {
                                    while let Some(child) = container.first_child() {
                                        container.remove(&child);
                                    }
                                }
                                
                                // Create a scrollable box for the content
                                let scroll = ScrolledWindow::builder()
                                    .hscrollbar_policy(PolicyType::Never)
                                    .min_content_height(if mode_for_meta == OutputMode::Mpv { 480 } else { 300 })
                                    .build();
                                
                                let content_box = Box::new(Orientation::Vertical, 12);
                                content_box.set_margin_top(24);
                                content_box.set_margin_bottom(24);
                                content_box.set_margin_start(24);
                                content_box.set_margin_end(24);
                                content_box.set_halign(Align::Center);
                                
                                if let Some(poster_bytes) = meta.poster_data {
                                    let bytes = glib::Bytes::from(&poster_bytes);
                                    let stream = gdk_pixbuf::gio::MemoryInputStream::from_bytes(&bytes);
                                    
                                    match gdk_pixbuf::Pixbuf::from_stream(&stream, None::<&gdk_pixbuf::gio::Cancellable>) {
                                        Ok(pixbuf) => {
                                            // Scale down to smaller size (narrower panel)
                                            let scaled = pixbuf.scale_simple(200, 300, gdk_pixbuf::InterpType::Bilinear).unwrap_or(pixbuf);
                                            let texture = gtk4::gdk::Texture::for_pixbuf(&scaled);
                                            let picture = Picture::for_paintable(&texture);
                                            picture.set_halign(Align::Center);
                                            content_box.append(&picture);
                                        },
                                        Err(e) => tracing::warn!("Failed to load poster image: {}", e),
                                    }
                                }

                                let title_label = Label::new(Some(&format!("{} ({})", meta.title, meta.year)));
                                title_label.add_css_class("title-1");
                                title_label.set_wrap(true);
                                title_label.set_justify(Justification::Center);
                                content_box.append(&title_label);

                                let desc_label = Label::new(Some(&meta.description));
                                desc_label.set_wrap(true);
                                desc_label.set_max_width_chars(40);
                                desc_label.set_justify(Justification::Fill);
                                desc_label.add_css_class("body");
                                content_box.append(&desc_label);

                                scroll.set_child(Some(&content_box));
                                container.append(&scroll);
                            },
                            Err(e) => {
                                tracing::warn!("Metadata search failed: {}", e);
                                if mode_for_meta == OutputMode::Mpv {
                                    let info_label = Label::new(Some("MPV will open in a separate window..."));
                                    info_label.add_css_class("dim-label");
                                    container.append(&info_label);
                                }
                            }
                        }
                    }
                }
            });

            // Show temporary info message while fetching (for MPV mode only)
            if mode == OutputMode::Mpv {
                let info_label = Label::new(Some("Fetching metadata..."));
                info_label.add_css_class("dim-label");
                player_container.append(&info_label);
            }

            let sess_clone = sess.clone();
            let progress_bar_clone = progress_bar.clone();
            let status_label_clone = status_label.clone();
            let player_clone = player.clone();
            let player_container_clone = player_container.clone();

            // Play based on selected output mode
            match mode {
                OutputMode::Mpv => {
                    // Create and start MPV player with the stream URL and file size for cache optimization
                    // NOTE: Embedding in GTK4 is not supported via --wid (no GtkSocket), so we use a separate window
                    match MpvPlayer::new(&stream_url, file_size) {
                        Ok(mpv) => {
                            *player_clone.borrow_mut() = Some(mpv);
                            
                            // Start progress update timer
                            glib::timeout_add_local(std::time::Duration::from_millis(500), move || {
                                let stats = sess_clone.get_stats();
                                progress_bar_clone.set_fraction(stats.progress);
                                
                                let speed = format!("{:.2} MB/s", stats.download_speed);
                                progress_bar_clone.set_text(Some(&format!("{:.1}% - {} - {} peers", 
                                    stats.progress * 100.0,
                                    speed,
                                    stats.peers
                                )));
                                glib::ControlFlow::Continue
                            });
                        }
                        Err(e) => {
                            status_label_clone.set_text(&format!("Player error: {}", e));
                            let label = Label::new(Some(&format!("Failed to start player: {}\n\nMake sure mpv is installed: sudo apt install mpv", e)));
                            player_container_clone.append(&label);
                        }
                    }
                }
                OutputMode::Chromecast => {
                    let device_opt = selected_device.borrow().clone();
                    if let Some(device) = device_opt {
                        // Clear any existing cast controller to prevent session conflicts
                        *cast_controller.borrow_mut() = None;
                        
                        status_label_clone.set_text(&format!("Connecting to {}...", device.name));
                        
                        // Clear container
                        while let Some(child) = player_container_clone.first_child() {
                            player_container_clone.remove(&child);
                        }
                        let info_label = Label::new(Some(&format!("Connecting to {}...", device.name)));
                        info_label.add_css_class("dim-label");
                        player_container_clone.append(&info_label);
                        
                        // Get the actual filename for MIME type detection and transcoding check
                        let filename = info.files.iter()
                            .find(|f| f.index == file_index)
                            .map(|f| f.name.clone());
                        
                        // Check if transcoding is needed for this file format
                        let needs_transcode = filename.as_ref()
                            .map(|f| crate::torrent::transcode::needs_transcode(f))
                            .unwrap_or(false);
                        
                        // Construct network-accessible URL (Chromecast can't reach 127.0.0.1)
                        let port = sess.port();
                        let network_url = if let Ok(local_ip) = local_ip_address::local_ip() {
                            if needs_transcode {
                                tracing::info!("Using transcode URL for file: {:?}", filename);
                                format!("http://{}:{}/transcode/{}", local_ip, port, file_index)
                            } else {
                                format!("http://{}:{}/stream/{}", local_ip, port, file_index)
                            }
                        } else {
                            // Fallback to stream_url if we can't get local IP (will likely fail)
                            stream_url.clone()
                        };
                        
                        let (tx, rx) = async_channel::bounded(1);
                        let d = device.clone();
                        let url = network_url;
                        let title = info.name.clone(); // Clone from info struct
                        
                        std::thread::spawn(move || {
                            let meta = crate::metadata::MediaInfo {
                                title,
                                year: "".into(),
                                description: "".into(),
                                poster_data: None,
                                filename,
                            };
                            let res = crate::cast::Caster::cast_media(&d, &url, Some(&meta));
                            let _ = tx.send_blocking(res);
                        });
                        
                        // Clone deps for UI callbacks
                        let session = session.clone();
                        let player = player.clone();
                        let status = status_label.clone();
                        let prog = progress_bar.clone();
                        let cont = player_container.clone();
                        let out_mode = output_mode.clone();
                        let cast_ctrl = cast_controller.clone();
                        let sel_dev = selected_device.clone();
                        let file_list = file_list.clone();
                        let is_transcoding = needs_transcode;
                        
                        let cast_ctrl_weak_store = Rc::downgrade(&cast_controller);

                        glib::spawn_future_local(async move {
                            if let Ok(res) = rx.recv().await {
                                match res {
                                    Ok(controller) => {
                                        // Store controller
                                        if let Some(store) = cast_ctrl_weak_store.upgrade() {
                                            *store.borrow_mut() = Some(controller);
                                        }
                                        status.set_text(&format!("Casting to {}", device.name));
                                        
                                        // Clear "Connecting..."
                                        while let Some(child) = cont.first_child() {
                                            cont.remove(&child);
                                        }
                                        
                                        let controls = Box::new(Orientation::Vertical, 10);
                                        controls.set_margin_top(20);
                                        controls.set_halign(Align::Center);
                                        
                                        let playing_label = Label::new(Some(&format!("Playing on {}", device.name)));
                                        playing_label.add_css_class("title-2");
                                        controls.append(&playing_label);
                                        
                                        // Row 1: Seek/Play
                                        let btn_box = Box::new(Orientation::Horizontal, 10);
                                        btn_box.set_halign(Align::Center);
                                        let seek_back = Button::with_label("-30s");
                                        let play_pause = Button::with_label("Play/Pause");
                                        let seek_fwd = Button::with_label("+30s");
                                        
                                        // Disable seek buttons for transcoded streams (can't seek in real-time transcoding)
                                        if is_transcoding {
                                            seek_back.set_sensitive(false);
                                            seek_fwd.set_sensitive(false);
                                            seek_back.set_tooltip_text(Some("Seeking not available for transcoded content"));
                                            seek_fwd.set_tooltip_text(Some("Seeking not available for transcoded content"));
                                        }
                                        
                                        btn_box.append(&seek_back);
                                        btn_box.append(&play_pause);
                                        btn_box.append(&seek_fwd);
                                        controls.append(&btn_box);
                                        
                                        // Row 2: Nav
                                        let nav_box = Box::new(Orientation::Horizontal, 10);
                                        nav_box.set_halign(Align::Center);
                                        let prev_btn = Button::with_label("Previous");
                                        let stop_btn = Button::with_label("Stop");
                                        let next_btn = Button::with_label("Next");
                                        nav_box.append(&prev_btn);
                                        nav_box.append(&stop_btn);
                                        nav_box.append(&next_btn);
                                        controls.append(&nav_box);
                                        
                                        // Volume
                                        let vol_box = Box::new(Orientation::Horizontal, 5);
                                        vol_box.set_halign(Align::Center);
                                        vol_box.append(&Label::new(Some("Volume:")));
                                        let adj = Adjustment::new(0.5, 0.0, 1.0, 0.05, 0.0, 0.0);
                                        let scale = Scale::new(Orientation::Horizontal, Some(&adj));
                                        scale.set_width_request(150);
                                        scale.set_draw_value(false);
                                        vol_box.append(&scale);
                                        controls.append(&vol_box);
                                        
                                        cont.append(&controls);
                                        
                                        // Logic
                                        let cc_weak = cast_ctrl_weak_store.clone();
                                        
                                        let cc = cc_weak.clone();
                                        seek_back.connect_clicked(move |_| {
                                            tracing::info!("Seek back button clicked");
                                            if let Some(s) = cc.upgrade() {
                                                if let Some(c) = s.borrow().as_ref() { 
                                                    tracing::info!("Sending seek -30s command");
                                                    let _ = c.seek_relative(-30.0); 
                                                } else {
                                                    tracing::warn!("Cast controller is None");
                                                }
                                            } else {
                                                tracing::warn!("Failed to upgrade cast controller weak ref");
                                            }
                                        });

                                        let cc = cc_weak.clone();
                                        seek_fwd.connect_clicked(move |_| {
                                            tracing::info!("Seek forward button clicked");
                                            if let Some(s) = cc.upgrade() {
                                                if let Some(c) = s.borrow().as_ref() { 
                                                    tracing::info!("Sending seek +30s command");
                                                    let _ = c.seek_relative(30.0); 
                                                } else {
                                                    tracing::warn!("Cast controller is None");
                                                }
                                            } else {
                                                tracing::warn!("Failed to upgrade cast controller weak ref");
                                            }
                                        });
                                        
                                        let cc = cc_weak.clone();
                                        play_pause.connect_clicked(move |_| {
                                            tracing::info!("Play/Pause button clicked");
                                            if let Some(s) = cc.upgrade() {
                                                if let Some(c) = s.borrow().as_ref() { 
                                                    tracing::info!("Sending toggle pause command");
                                                    let _ = c.toggle_pause(); 
                                                } else {
                                                    tracing::warn!("Cast controller is None");
                                                }
                                            } else {
                                                tracing::warn!("Failed to upgrade cast controller weak ref");
                                            }
                                        });
                                        
                                        let cc = cc_weak.clone();
                                        stop_btn.connect_clicked(move |_| {
                                            if let Some(s) = cc.upgrade() {
                                                if let Some(c) = s.borrow().as_ref() { let _ = c.stop(); }
                                            }
                                        });
                                        
                                        let cc = cc_weak.clone();
                                        scale.connect_value_changed(move |s| {
                                            if let Some(store) = cc.upgrade() {
                                                if let Some(c) = store.borrow().as_ref() {
                                                    let _ = c.set_volume(s.value() as f32);
                                                }
                                            }
                                        });
                                        
                                        // Next/Prev - need file_list for selection
                                        let file_list_clone = file_list.clone();
                                        let next_idx = file_index + 1;
                                        let s1 = session.clone(); let p1 = player.clone(); let st1 = status.clone(); let pr1 = prog.clone(); let c1 = cont.clone(); let m1 = out_mode.clone(); let cc1 = cast_ctrl.clone(); let sd1 = sel_dev.clone();
                                        let fl1 = file_list_clone.clone();
                                        
                                        next_btn.connect_clicked(move |_| {
                                            let guard = s1.borrow();
                                            if let Some(s) = guard.as_ref() {
                                                let info = s.get_info();
                                                if next_idx < info.files.len() {
                                                    // Select the next row in file list
                                                    if let Some(row) = fl1.row_at_index(next_idx as i32) {
                                                        fl1.select_row(Some(&row));
                                                    }
                                                    Self::play_file(next_idx, s1.clone(), p1.clone(), st1.clone(), pr1.clone(), c1.clone(), m1.clone(), cc1.clone(), sd1.clone(), fl1.clone());
                                                }
                                            }
                                        });
                                        
                                        if file_index > 0 {
                                            let prev_idx = file_index - 1;
                                            let s2 = session.clone(); let p2 = player.clone(); let st2 = status.clone(); let pr2 = prog.clone(); let c2 = cont.clone(); let m2 = out_mode.clone(); let cc2 = cast_ctrl.clone(); let sd2 = sel_dev.clone();
                                            let fl2 = file_list_clone.clone();
                                            prev_btn.connect_clicked(move |_| {
                                                // Select the prev row in file list
                                                if let Some(row) = fl2.row_at_index(prev_idx as i32) {
                                                    fl2.select_row(Some(&row));
                                                }
                                                Self::play_file(prev_idx, s2.clone(), p2.clone(), st2.clone(), pr2.clone(), c2.clone(), m2.clone(), cc2.clone(), sd2.clone(), fl2.clone());
                                            });
                                        } else {
                                            prev_btn.set_sensitive(false);
                                        }
                                    }
                                    Err(e) => {
                                        status.set_text(&format!("Cast failed: {}", e));
                                    }
                                }
                            }
                        });
                    } else {
                        status_label_clone.set_text("Please select a Chromecast device from the Cast menu");
                        let info_label = Label::new(Some("Open the Cast menu and select a device to stream to Chromecast"));
                        info_label.add_css_class("dim-label");
                        player_container_clone.append(&info_label);
                    }
                }
            }
        }
    }

    pub fn open_torrent(&self, uri: &str) {
        self.torrent_entry.set_text(uri);
        // Trigger load
        Self::load_torrent_async(
            uri.to_string(),
            self.file_list.clone(),
            self.status_label.clone(),
            self.progress_bar.clone(),
            self.player_container.clone(),
            self.session.clone(),
            self.player.clone(),
            self.output_mode.clone(),
            self.cast_controller.clone(),
            self.selected_device.clone(),
        );
    }

    pub fn present(&self) {
        // Connect close handler to save settings
        let settings = self.settings.clone();
        let output_mode = self.output_mode.clone();
        let torrent_entry = self.torrent_entry.clone();
        let selected_device = self.selected_device.clone();
        let session = self.session.clone();
        
        self.window.connect_close_request(move |win| {
            // Save settings
            let mut s = settings.borrow_mut();
            
            // Save output mode
            let mode = output_mode.borrow();
            s.output_mode = Some(match *mode {
                OutputMode::Mpv => "mpv".to_string(),
                OutputMode::Chromecast => "chromecast".to_string(),
            });
            
            // Save last torrent (trimmed to remove any garbage chars)
            let torrent_text = torrent_entry.text().trim().to_string();
            if !torrent_text.is_empty() {
                s.last_torrent = Some(torrent_text);
            }
            
            // Save torrent file cache
            if let Some(sess) = session.borrow().as_ref() {
                let info = sess.get_info();
                if !info.files.is_empty() {
                    let files: Vec<_> = info.files.iter().map(|f| crate::settings::CachedFileInfo {
                        name: f.name.clone(),
                        size: f.size,
                        index: f.index,
                    }).collect();
                    let total_size = files.iter().map(|f| f.size).sum();
                    let cached = crate::settings::CachedTorrentInfo {
                        name: info.name.clone(),
                        total_size,
                        files,
                    };
                    s.cached_torrent = Some(cached);
                    tracing::info!("Saved torrent cache with {} files", info.files.len());
                }
            }
            
            // Save selected device
            if let Some(device) = selected_device.borrow().as_ref() {
                s.cast_device_ip = Some(device.ip.to_string());
                s.cast_device_name = Some(device.name.clone());
            }
            
            // Save window size
            let (width, height) = win.default_size();
            s.window_width = Some(width);
            s.window_height = Some(height);
            
            if let Err(e) = s.save() {
                tracing::warn!("Failed to save settings: {}", e);
            }
            
            glib::Propagation::Proceed
        });
        
        self.window.present();
    }

    /// Get X11 window ID from a widget's native surface (only works on X11)
    #[cfg(feature = "x11-embed")]
    fn get_x11_window_id(widget: &DrawingArea) -> Option<u64> {
        use gtk4::prelude::NativeExt;
        
        // Get the native widget (the toplevel window that has a surface)
        let native = widget.native()?;
        let surface = native.surface();
        
        // Try to downcast to X11 surface
        use gdk4_x11::X11Surface;
        if let Some(x11_surface) = surface.downcast_ref::<X11Surface>() {
            let xid = x11_surface.xid();
            tracing::info!("Got X11 window ID: {}", xid);
            Some(xid as u64)
        } else {
            tracing::info!("Not an X11 surface, embedding not available");
            None
        }
    }

    #[cfg(not(feature = "x11-embed"))]
    fn get_x11_window_id(_widget: &DrawingArea) -> Option<u64> {
        tracing::info!("X11 embedding not compiled in");
        None
    }
}
