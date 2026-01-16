use std::net::IpAddr;
use std::time::Duration;
use crate::metadata::MediaInfo;
use rust_cast::channels::receiver::CastDeviceApp;
use rust_cast::channels::media::{Media, StreamType, Metadata, GenericMediaMetadata};
use rust_cast::CastDevice;
use std::sync::mpsc::Sender;
use std::thread;

#[derive(Debug, Clone)]
pub struct CastDeviceModel {
    pub name: String,
    pub ip: IpAddr,
    pub port: u16,
}

#[derive(Debug)]
pub enum CastCommand {
    Play,
    Pause,
    Stop,
    Seek(f32),
    SetVolume(f32),
    SeekRelative(f32),
    TogglePause,
    Shutdown,
}

#[derive(Clone)]
pub struct CastController {
    tx: Sender<CastCommand>,
}

impl CastController {
    pub fn play(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        self.tx.send(CastCommand::Play).map_err(|e| e.into())
    }

    pub fn pause(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        self.tx.send(CastCommand::Pause).map_err(|e| e.into())
    }

    pub fn stop(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        self.tx.send(CastCommand::Stop).map_err(|e| e.into())
    }

    pub fn seek(&self, time: f32) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        self.tx.send(CastCommand::Seek(time)).map_err(|e| e.into())
    }

    pub fn set_volume(&self, level: f32) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        self.tx.send(CastCommand::SetVolume(level)).map_err(|e| e.into())
    }

    pub fn seek_relative(&self, offset: f32) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        self.tx.send(CastCommand::SeekRelative(offset)).map_err(|e| e.into())
    }

    pub fn toggle_pause(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        self.tx.send(CastCommand::TogglePause).map_err(|e| e.into())
    }
}

pub struct Caster;

impl Caster {
    /// Discover Chromecast devices on the network for a limited duration
    pub fn discover(duration: Duration) -> Vec<CastDeviceModel> {
        let mut devices = Vec::new();
        
        // Create discovery service
        if let Ok(iterator) = mdns_sd::ServiceDaemon::new().and_then(|d| d.browse("_googlecast._tcp.local.")) {
            let start = std::time::Instant::now();
            
            while start.elapsed() < duration {
                if let Ok(event) = iterator.recv_timeout(Duration::from_millis(100)) {
                    match event {
                        mdns_sd::ServiceEvent::ServiceResolved(info) => {
                            let name = info.get_property_val_str("fn").unwrap_or("Unknown Cast Device").to_string();
                            let port = info.get_port();
                            
                            // Get all addresses (IPv4 and IPv6)
                            // Prefer IPv4, fall back to IPv6
                            let addresses = info.get_addresses();
                            let ip = addresses.iter()
                                .find(|a| a.is_ipv4())
                                .or_else(|| addresses.iter().next())
                                .cloned();
                            
                            if let Some(ip) = ip {
                                tracing::info!("Found Cast Device: {} at {}:{}", name, ip, port);
                                
                                devices.push(CastDeviceModel {
                                    name,
                                    ip,
                                    port,
                                });
                            }
                        },
                        _ => {}
                    }
                }
            }
        }
        
        devices
    }

    /// Connect to a device and play media. Returns a thread-safe controller.
    pub fn cast_media(device: &CastDeviceModel, media_url: &str, metadata: Option<&MediaInfo>) -> Result<CastController, Box<dyn std::error::Error + Send + Sync>> {
        let (init_tx, init_rx) = std::sync::mpsc::channel();
        
        let ip = device.ip.to_string();
        let port = device.port;
        let url = media_url.to_string();
        let meta_title = metadata.map(|m| m.title.clone());
        let filename = metadata.and_then(|m| m.filename.clone());

        thread::spawn(move || {
            Self::worker_thread_logic(ip, port, url, meta_title, filename, init_tx);
        });
        
        init_rx.recv().unwrap()
    }

    fn worker_thread_logic(
        ip: String, 
        port: u16, 
        url: String, 
        meta_title: Option<String>,
        filename: Option<String>,
        init_tx: Sender<Result<CastController, Box<dyn std::error::Error + Send + Sync>>>
    ) {
        let setup_res = (|| -> Result<(std::sync::mpsc::Receiver<CastCommand>, CastDevice<'static>, String, i32), Box<dyn std::error::Error + Send + Sync>> {
            tracing::info!("Connecting to Chromecast at {}:{}", ip, port);
            
            let cast_device = CastDevice::connect_without_host_verification(ip, port)
                .map_err(|e| Box::new(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())) as Box<dyn std::error::Error + Send + Sync>)?;
            
            cast_device.connection.connect("receiver-0")
                .map_err(|e| Box::new(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())) as Box<dyn std::error::Error + Send + Sync>)?;
            
            let app = cast_device.receiver.launch_app(&CastDeviceApp::DefaultMediaReceiver)
                .map_err(|e| Box::new(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())) as Box<dyn std::error::Error + Send + Sync>)?;
                
            cast_device.connection.connect(&app.transport_id)
                .map_err(|e| Box::new(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())) as Box<dyn std::error::Error + Send + Sync>)?;

            let media_metadata = if let Some(title) = meta_title {
                Some(Metadata::Generic(GenericMediaMetadata {
                    title: Some(title),
                    ..Default::default()
                }))
            } else {
                None
            };

            // Detect content type - if transcoding, always use video/mp4
            let content_type = if url.contains("/transcode/") {
                // Transcoded output is always MP4
                "video/mp4"
            } else {
                // Detect from filename extension for direct streams
                let detect_source = filename.as_deref().unwrap_or("").to_lowercase();
                if detect_source.ends_with(".mkv") {
                    "video/x-matroska"
                } else if detect_source.ends_with(".webm") {
                    "video/webm"
                } else {
                    "video/mp4"
                }
            };
            tracing::info!("Using content type: {} for URL: {}", content_type, url);

            let media = Media {
                content_id: url,
                content_type: content_type.to_string(),
                stream_type: StreamType::Live,
                metadata: media_metadata,
                duration: None,
            };

            let status = cast_device.media.load(&app.transport_id, &app.session_id, &media)
                .map_err(|e| Box::new(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())) as Box<dyn std::error::Error + Send + Sync>)?;
            
            let media_session_id = status.entries.first()
                .map(|e| e.media_session_id)
                .ok_or_else(|| Box::new(std::io::Error::new(std::io::ErrorKind::Other, "No media session found")) as Box<dyn std::error::Error + Send + Sync>)?;

            tracing::info!("Casting started! Media Session ID: {}", media_session_id);
            
            let (cmd_tx, cmd_rx) = std::sync::mpsc::channel();
            init_tx.send(Ok(CastController { tx: cmd_tx })).map_err(|_| Box::new(std::io::Error::new(std::io::ErrorKind::Other, "Failed to send controller")) as Box<dyn std::error::Error + Send + Sync>)?;
            
            Ok((cmd_rx, cast_device, app.transport_id, media_session_id))
        })();

        if let Ok((cmd_rx, device, transport_id, media_session_id)) = setup_res {
             Self::run_loop(device, transport_id, media_session_id, cmd_rx);
        } else if let Err(e) = setup_res {
             let _ = init_tx.send(Err(e));
        }
    }

    fn run_loop(device: CastDevice<'static>, transport_id: String, media_session_id: i32, rx: std::sync::mpsc::Receiver<CastCommand>) {
        use std::time::{Duration, Instant};
        
        let heartbeat_interval = Duration::from_secs(5);
        let mut last_heartbeat = Instant::now();
        
        loop {
            // Check for commands with a short timeout
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(cmd) => {
                    tracing::debug!("Received cast command: {:?}", cmd);
                    match cmd {
                         CastCommand::Play => { 
                             tracing::info!("Sending Play command");
                             if let Err(e) = device.media.play(&transport_id, media_session_id) {
                                 tracing::error!("Play failed: {:?}", e);
                             }
                         },
                         CastCommand::Pause => { 
                             tracing::info!("Sending Pause command");
                             if let Err(e) = device.media.pause(&transport_id, media_session_id) {
                                 tracing::error!("Pause failed: {:?}", e);
                             }
                         },
                         CastCommand::Stop => { 
                             tracing::info!("Sending Stop command");
                             if let Err(e) = device.media.stop(&transport_id, media_session_id) {
                                 tracing::error!("Stop failed: {:?}", e);
                             }
                         },
                         CastCommand::Seek(time) => { 
                             tracing::info!("Sending Seek command to {}", time);
                             if let Err(e) = device.media.seek(&transport_id, media_session_id, Some(time), None) {
                                 tracing::error!("Seek failed: {:?}", e);
                             }
                         },
                         CastCommand::SetVolume(level) => { 
                             tracing::info!("Setting volume to {}", level);
                             let vol = rust_cast::channels::receiver::Volume { level: Some(level), muted: Some(false) };
                             if let Err(e) = device.receiver.set_volume(vol) {
                                 tracing::error!("SetVolume failed: {:?}", e);
                             }
                         },
                         CastCommand::SeekRelative(offset) => {
                             tracing::info!("SeekRelative by {} seconds", offset);
                             match device.media.get_status(&transport_id, Some(media_session_id)) {
                                 Ok(status) => {
                                     if let Some(entry) = status.entries.first() {
                                         let current = entry.current_time.unwrap_or(0.0);
                                         let new_time = (current + offset).max(0.0);
                                         tracing::info!("Seeking from {} to {}", current, new_time);
                                         if let Err(e) = device.media.seek(&transport_id, media_session_id, Some(new_time), None) {
                                             tracing::error!("Seek failed: {:?}", e);
                                         }
                                     } else {
                                         tracing::warn!("No media entry found in status");
                                     }
                                 }
                                 Err(e) => {
                                     tracing::error!("Failed to get media status: {:?}", e);
                                 }
                             }
                         },
                         CastCommand::TogglePause => {
                             tracing::info!("TogglePause command");
                             match device.media.get_status(&transport_id, Some(media_session_id)) {
                                 Ok(status) => {
                                     if let Some(entry) = status.entries.first() {
                                         tracing::info!("Current player state: {:?}", entry.player_state);
                                         if entry.player_state == rust_cast::channels::media::PlayerState::Playing {
                                             tracing::info!("Pausing playback");
                                             if let Err(e) = device.media.pause(&transport_id, media_session_id) {
                                                 tracing::error!("Pause failed: {:?}", e);
                                             }
                                         } else {
                                             tracing::info!("Resuming playback");
                                             if let Err(e) = device.media.play(&transport_id, media_session_id) {
                                                 tracing::error!("Play failed: {:?}", e);
                                             }
                                         }
                                     } else {
                                         tracing::warn!("No media entry found in status");
                                     }
                                 }
                                 Err(e) => {
                                     tracing::error!("Failed to get media status: {:?}", e);
                                 }
                             }
                         },
                         CastCommand::Shutdown => break,
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    // No command received, continue to heartbeat check
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    tracing::info!("Cast command channel disconnected, stopping");
                    break;
                }
            }
            
            // Send heartbeat to keep connection alive
            if last_heartbeat.elapsed() >= heartbeat_interval {
                if let Err(e) = device.heartbeat.ping() {
                    tracing::error!("Heartbeat ping failed: {:?}", e);
                    break; // Connection is dead
                }
                last_heartbeat = Instant::now();
                tracing::debug!("Sent heartbeat ping");
            }
        }
        tracing::info!("Cast run_loop exiting");
    }
}
