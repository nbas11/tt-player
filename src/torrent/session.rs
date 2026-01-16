//! librqbit torrent session wrapper with HTTP streaming support

use anyhow::{anyhow, Result};
use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, StatusCode},
    response::IntoResponse,
    routing::get,
    Router,
};
use librqbit::{AddTorrent, AddTorrentOptions, Session, ManagedTorrent};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use tempfile::TempDir;
use tokio::sync::oneshot;
use tokio_util::io::ReaderStream;
use tracing::info;

/// Video file extensions to filter
const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "mkv", "avi", "mov", "wmv", "flv", "webm", "m4v", "mpeg", "mpg", "3gp", "ts",
];

/// Information about a file in the torrent
#[derive(Clone, Debug)]
pub struct TorrentFile {
    pub name: String,
    pub size: u64,
    pub index: usize,
}

/// Summary info returned to UI
pub struct TorrentSessionInfo {
    pub name: String,
    pub files: Vec<TorrentFile>,
}

/// Statistics about the current session
#[derive(Clone, Debug, Default)]
pub struct SessionStats {
    pub progress: f64,
    pub download_speed: f64, // MB/s
    pub peers: usize,
}

/// Shared state for the HTTP server
struct StreamingState {
    torrent: Arc<ManagedTorrent>,
}

/// Manages a torrent session with streaming capabilities
pub struct TorrentSession {
    #[allow(dead_code)]
    session: Arc<Session>,
    torrent: Arc<ManagedTorrent>,
    http_port: u16,
    #[allow(dead_code)]
    shutdown_tx: Option<oneshot::Sender<()>>,
    _temp_dir: TempDir, // Keep temp dir alive
    #[allow(dead_code)]
    _runtime: Option<tokio::runtime::Runtime>, // Keep tokio runtime alive for HTTP server
}

impl TorrentSession {
    pub fn port(&self) -> u16 {
        self.http_port
    }

    /// Create a new torrent session from a magnet link or .torrent file path
    pub async fn new(uri: &str) -> Result<Self> {
        info!("Creating torrent session for: {}", uri);

        // Create temp directory for downloads
        let temp_dir = TempDir::new()?;
        let output_dir = temp_dir.path().to_path_buf();

        // Create session with proper networking options
        let session_opts = librqbit::SessionOptions {
            listen_port_range: Some(6881..6890), // Standard BitTorrent ports
            enable_upnp_port_forwarding: true,   // Enable UPnP for NAT traversal
            disable_dht: false,                  // Ensure DHT is enabled
            disable_dht_persistence: false,      // Enable DHT persistence for faster bootstrapping
            ..Default::default()
        };
        info!("Creating librqbit session with DHT enabled, listening on ports 6881-6890");
        let session = Session::new_with_opts(output_dir.clone(), session_opts).await
            .map_err(|e| anyhow!("Failed to create session: {:?}", e))?;

        // Parse the URI (magnet or file path)
        let add_torrent = if uri.starts_with("magnet:") {
            info!("Parsing magnet link: {}", uri);
            AddTorrent::from_url(uri)
        } else {
            // Treat as file path
            let path = PathBuf::from(uri);
            if !path.exists() {
                return Err(anyhow!("Torrent file not found: {}", uri));
            }
            let bytes = std::fs::read(&path)?;
            AddTorrent::from_bytes(bytes)
        };

        // Add torrent with trackers enabled
        let opts = AddTorrentOptions {
            disable_trackers: false, // Ensure trackers are enabled
            ..Default::default()
        };
        info!("Adding torrent to session with trackers enabled");
        let response = session.add_torrent(add_torrent, Some(opts)).await
            .map_err(|e| anyhow!("Failed to add torrent: {:?}", e))?;
        
        let torrent = response.into_handle()
            .ok_or_else(|| anyhow!("Failed to get torrent handle"))?;

        // Note: We return immediately and let the metadata be fetched in background
        // The UI will poll get_info() to see when files are available
        info!("Session created. Metadata will be fetched in background.");

        // Start HTTP streaming server in a dedicated thread with its own runtime
        let (http_port, _server_handle) = Self::start_streaming_server(torrent.clone())?;
        info!("HTTP streaming server started on port {}", http_port);

        Ok(Self {
            session,
            torrent,
            http_port,
            shutdown_tx: None,
            _temp_dir: temp_dir,
            _runtime: None, // Server runs in its own thread
        })
    }

    /// Start HTTP streaming server in a dedicated thread
    fn start_streaming_server(torrent: Arc<ManagedTorrent>) -> Result<(u16, std::thread::JoinHandle<()>)> {
        // Use a channel to communicate the port back
        let (port_tx, port_rx) = std::sync::mpsc::channel::<Result<u16>>();
        
        let handle = std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().expect("Failed to create runtime");
            
            rt.block_on(async move {
                let state = Arc::new(StreamingState {
                    torrent: torrent.clone(),
                });

                let app = Router::new()
                    .route("/stream/{file_id}", get(stream_handler))
                    .route("/transcode/{file_id}", get(transcode_handler))
                    .with_state(state);

                // Bind to 0.0.0.0 to allow LAN access (e.g. Chromecast)
                // Bind to available port
                match tokio::net::TcpListener::bind("0.0.0.0:0").await {
                    Ok(listener) => {
                        let port = listener.local_addr().unwrap().port();
                        port_tx.send(Ok(port)).ok();
                        
                        // Run the server forever (until thread is dropped)
                        info!("HTTP server thread listening on port {}", port);
                        axum::serve(listener, app).await.ok();
                    }
                    Err(e) => {
                        port_tx.send(Err(anyhow!("Failed to bind port: {}", e))).ok();
                    }
                }
            });
        });

        // Wait for port (with timeout)
        let port = port_rx.recv_timeout(std::time::Duration::from_secs(5))
            .map_err(|_| anyhow!("Timeout waiting for HTTP server to start"))?
            ?;

        // Small delay to ensure server is accepting connections
        std::thread::sleep(std::time::Duration::from_millis(50));

        Ok((port, handle))
    }

    /// Get torrent info including video files
    pub fn get_info(&self) -> TorrentSessionInfo {
        let name = self.torrent.name().unwrap_or_else(|| "Unknown Torrent".to_string());
        
        // Get file list using with_metadata
        let files = self.torrent.with_metadata(|meta| {
            let all_files: Vec<TorrentFile> = meta.file_infos.iter()
                .enumerate()
                .map(|(idx, file_info)| {
                    let filename = file_info.relative_filename.to_string_lossy().to_string();
                    TorrentFile {
                        name: filename,
                        size: file_info.len,
                        index: idx,
                    }
                })
                .collect();
            
            // Filter for video files only
            let video_files: Vec<TorrentFile> = all_files.iter()
                .filter(|f| {
                    if let Some(ext) = f.name.rsplit('.').next() {
                        let ext_lower = ext.to_lowercase();
                        VIDEO_EXTENSIONS.contains(&ext_lower.as_str())
                    } else {
                        false
                    }
                })
                .cloned()
                .collect();
            
            if video_files.is_empty() { all_files } else { video_files }
        }).unwrap_or_default();

        TorrentSessionInfo { name, files }
    }

    /// Get the HTTP streaming URL for a specific file
    pub fn get_stream_url(&self, file_index: usize) -> String {
        format!("http://127.0.0.1:{}/stream/{}", self.http_port, file_index)
    }

    /// Get current session statistics
    pub fn get_stats(&self) -> SessionStats {
        let stats = self.torrent.stats();
        let progress = if stats.total_bytes > 0 {
            stats.progress_bytes as f64 / stats.total_bytes as f64
        } else {
            0.0
        };

        // Correctly access stats from librqbit structure
        let (download_speed, peers) = if let Some(live) = &stats.live {
            (live.download_speed.mbps, live.snapshot.peer_stats.live)
        } else {
            (0.0, 0)
        };

        SessionStats {
            progress,
            download_speed,
            peers,
        }
    }
}

/// HTTP handler for streaming video files with Range support
async fn stream_handler(
    Path(file_id): Path<usize>,
    State(state): State<Arc<StreamingState>>,
    headers: axum::http::HeaderMap,
) -> impl IntoResponse {
    info!("Stream request for file {}", file_id);
    
    // Get file stream from torrent
    match state.torrent.clone().stream(file_id) {
        Ok(mut file_stream) => {
            let file_len = file_stream.len();
            
            // Get file info for content-type
            let content_type = state.torrent.with_metadata(|meta| {
                if let Some(file_info) = meta.file_infos.get(file_id) {
                    let ext = file_info.relative_filename
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("bin");
                    match ext {
                        "mp4" | "m4v" => "video/mp4",
                        "mkv" => "video/x-matroska",
                        "avi" => "video/x-msvideo",
                        "webm" => "video/webm",
                        "mov" => "video/quicktime",
                        _ => "application/octet-stream",
                    }
                } else {
                    "application/octet-stream"
                }
            }).unwrap_or("application/octet-stream");

            // Parse Range header
            let range_header = headers.get(header::RANGE)
                .and_then(|v| v.to_str().ok());

            if let Some(range_str) = range_header {
                // Parse "bytes=start-end" format
                if let Some(range) = parse_range_header(range_str, file_len) {
                    let (start, end) = range;
                    let content_len = end - start + 1;
                    
                    info!("Range request: bytes {}-{}/{}", start, end, file_len);
                    
                    // Seek to start position
                    use tokio::io::AsyncSeekExt;
                    if let Err(e) = file_stream.seek(std::io::SeekFrom::Start(start)).await {
                        return (StatusCode::INTERNAL_SERVER_ERROR, format!("Seek error: {:?}", e)).into_response();
                    }

                    // Create a limited reader that stops at 'end'
                    let limited_stream = tokio::io::AsyncReadExt::take(file_stream, content_len);
                    let reader_stream = ReaderStream::new(limited_stream);
                    let body = Body::from_stream(reader_stream);

                    (
                        StatusCode::PARTIAL_CONTENT,
                        [
                            (header::CONTENT_TYPE, content_type.to_string()),
                            (header::ACCEPT_RANGES, "bytes".to_string()),
                            (header::CONTENT_LENGTH, content_len.to_string()),
                            (header::CONTENT_RANGE, format!("bytes {}-{}/{}", start, end, file_len)),
                        ],
                        body,
                    ).into_response()
                } else {
                    // Invalid range
                    (StatusCode::RANGE_NOT_SATISFIABLE, "Invalid range").into_response()
                }
            } else {
                // No range - return full file
                let reader_stream = ReaderStream::new(file_stream);
                let body = Body::from_stream(reader_stream);

                (
                    StatusCode::OK,
                    [
                        (header::CONTENT_TYPE, content_type.to_string()),
                        (header::ACCEPT_RANGES, "bytes".to_string()),
                        (header::CONTENT_LENGTH, file_len.to_string()),
                    ],
                    body,
                ).into_response()
            }
        }
        Err(e) => {
            info!("Stream error: {:?}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, format!("Error: {:?}", e)).into_response()
        }
    }
}

/// HTTP handler for transcoding video files through FFmpeg
async fn transcode_handler(
    Path(file_id): Path<usize>,
    State(state): State<Arc<StreamingState>>,
) -> impl IntoResponse {
    info!("Transcode request for file {}", file_id);
    
    // Check if FFmpeg is available
    if !super::transcode::ffmpeg_available() {
        return (StatusCode::SERVICE_UNAVAILABLE, "FFmpeg not found").into_response();
    }
    
    // Get file stream from torrent
    match state.torrent.clone().stream(file_id) {
        Ok(file_stream) => {
            // Spawn FFmpeg process
            match super::transcode::spawn_ffmpeg() {
                Ok(mut ffmpeg) => {
                    let stdin = ffmpeg.stdin.take().expect("Failed to get FFmpeg stdin");
                    let stdout = ffmpeg.stdout.take().expect("Failed to get FFmpeg stdout");
                    
                    // Create a channel to stream data from torrent to FFmpeg
                    let (data_tx, mut data_rx) = tokio::sync::mpsc::channel::<bytes::Bytes>(32);
                    
                    // Spawn async task to read from torrent file stream
                    let file_stream_reader = file_stream;
                    tokio::spawn(async move {
                        use tokio::io::AsyncReadExt;
                        let mut reader = file_stream_reader;
                        let mut buf = vec![0u8; 64 * 1024];
                        loop {
                            match reader.read(&mut buf).await {
                                Ok(0) => break, // EOF
                                Ok(n) => {
                                    if data_tx.send(bytes::Bytes::copy_from_slice(&buf[..n])).await.is_err() {
                                        break;
                                    }
                                }
                                Err(_) => break,
                            }
                        }
                    });
                    
                    // Spawn blocking task to write to FFmpeg stdin
                    tokio::task::spawn_blocking(move || {
                        use std::io::Write;
                        let mut stdin = stdin;
                        let rt = tokio::runtime::Handle::current();
                        while let Some(data) = rt.block_on(data_rx.recv()) {
                            if stdin.write_all(&data).is_err() {
                                break;
                            }
                        }
                        drop(stdin);
                    });
                    
                    // Create a channel to stream FFmpeg output
                    let (tx, rx) = tokio::sync::mpsc::channel::<Result<bytes::Bytes, std::io::Error>>(16);
                    
                    // Spawn blocking task to read FFmpeg stdout
                    tokio::task::spawn_blocking(move || {
                        use std::io::Read;
                        let mut stdout = stdout;
                        let mut buf = [0u8; 64 * 1024];
                        loop {
                            match stdout.read(&mut buf) {
                                Ok(0) => break, // EOF
                                Ok(n) => {
                                    if tx.blocking_send(Ok(bytes::Bytes::copy_from_slice(&buf[..n]))).is_err() {
                                        break;
                                    }
                                }
                                Err(e) => {
                                    let _ = tx.blocking_send(Err(e));
                                    break;
                                }
                            }
                        }
                    });
                    
                    // Convert channel to stream
                    let stream = tokio_stream::wrappers::ReceiverStream::new(rx);
                    let body = Body::from_stream(stream);
                    
                    axum::http::Response::builder()
                        .status(StatusCode::OK)
                        .header(header::CONTENT_TYPE, "video/mp4")
                        .header(header::TRANSFER_ENCODING, "chunked")
                        .body(body)
                        .unwrap()
                        .into_response()
                }
                Err(e) => {
                    tracing::error!("Failed to spawn FFmpeg: {:?}", e);
                    (StatusCode::INTERNAL_SERVER_ERROR, format!("FFmpeg error: {:?}", e)).into_response()
                }
            }
        }
        Err(e) => {
            info!("Transcode stream error: {:?}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, format!("Error: {:?}", e)).into_response()
        }
    }
}

/// Parse HTTP Range header (e.g., "bytes=0-1023" or "bytes=1024-")
fn parse_range_header(range_str: &str, file_len: u64) -> Option<(u64, u64)> {
    let range_str = range_str.strip_prefix("bytes=")?;
    let parts: Vec<&str> = range_str.split('-').collect();
    
    if parts.len() != 2 {
        return None;
    }

    let start: u64 = if parts[0].is_empty() {
        // Suffix range like "-500" means last 500 bytes
        let suffix: u64 = parts[1].parse().ok()?;
        file_len.saturating_sub(suffix)
    } else {
        parts[0].parse().ok()?
    };

    let end: u64 = if parts[1].is_empty() {
        // Open-ended range like "1024-" means from 1024 to end
        file_len - 1
    } else {
        parts[1].parse().ok()?
    };

    // Validate range
    if start > end || start >= file_len {
        return None;
    }

    // Clamp end to file length
    let end = end.min(file_len - 1);

    Some((start, end))
}
