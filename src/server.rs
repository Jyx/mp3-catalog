use crate::db::Database;
use crate::models::{ScanStatus, Track};
use anyhow::Result;
use axum::{
    body::Body,
    extract::{ConnectInfo, Query, Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{Json, Response},
    routing::get,
    Router,
};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use tower_http::cors::CorsLayer;
use tower_http::services::ServeDir;

/// Application state shared across handlers
#[derive(Clone)]
pub struct AppState {
    pub catalog_dir: PathBuf,
    pub music_dir: PathBuf,
    pub scan_status: Arc<RwLock<ScanStatus>>,
}

impl AppState {
    pub fn new(catalog_dir: PathBuf, music_dir: PathBuf) -> Self {
        Self {
            catalog_dir,
            music_dir,
            scan_status: Arc::new(RwLock::new(ScanStatus::default())),
        }
    }

    pub fn update_scan_status(&self, status: ScanStatus) {
        if let Ok(mut guard) = self.scan_status.write() {
            *guard = status;
        }
    }
}

/// Search query parameters
#[derive(Debug, Deserialize)]
struct SearchQuery {
    q: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    genre: Option<String>,
    page: Option<i64>,
    limit: Option<i64>,
}

/// Search response
#[derive(Serialize)]
struct SearchResponse {
    tracks: Vec<TrackView>,
    total: i64,
    page: i64,
    total_pages: i64,
}

/// Track view for API (simplified)
#[derive(Serialize)]
struct TrackView {
    path: String,
    filename: String,
    title: String,
    artist: String,
    album: String,
    year: String,
    genre: String,
    duration: String,
    duration_secs: i64,
    track_number: String,
    audio_url: String,
}

/// Stats response
#[derive(Serialize)]
struct StatsResponse {
    total_tracks: i64,
    total_duration_secs: i64,
    total_artists: i64,
    total_albums: i64,
}

/// Filters response
#[derive(Serialize)]
struct FiltersResponse {
    artists: Vec<String>,
    genres: Vec<String>,
}

/// Logging middleware to track requests
async fn logging_middleware(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S");
    let method = request.method().clone();
    let path = request.uri().path().to_string();
    let ip = addr.ip();

    let response = next.run(request).await;
    let status = response.status();

    println!("[{}] {} {} {} -> {}", timestamp, ip, method, path, status);

    response
}

/// API handler: Search tracks
async fn api_search(
    State(state): State<Arc<AppState>>,
    Query(params): Query<SearchQuery>,
) -> Result<Json<SearchResponse>, StatusCode> {
    let db_path = Database::get_db_path(&state.catalog_dir);
    let db = Database::open(&db_path).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let page = params.page.unwrap_or(1).max(1);
    let limit = params.limit.unwrap_or(50).clamp(1, 200);
    let offset = (page - 1) * limit;

    let tracks = db
        .search_tracks(
            params.q.as_deref(),
            params.artist.as_deref(),
            params.album.as_deref(),
            params.genre.as_deref(),
            offset,
            limit,
        )
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let total = db
        .count_tracks(
            params.q.as_deref(),
            params.artist.as_deref(),
            params.album.as_deref(),
            params.genre.as_deref(),
        )
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let track_views: Vec<TrackView> = tracks
        .into_iter()
        .map(|t| track_to_view(t, &state.music_dir))
        .collect();
    let total_pages = (total + limit - 1) / limit;

    Ok(Json(SearchResponse {
        tracks: track_views,
        total,
        page,
        total_pages,
    }))
}

/// API handler: Get stats
async fn api_stats(State(state): State<Arc<AppState>>) -> Result<Json<StatsResponse>, StatusCode> {
    let db_path = Database::get_db_path(&state.catalog_dir);
    let db = Database::open(&db_path).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let (total, duration, artists, albums) = db
        .get_stats()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(StatsResponse {
        total_tracks: total,
        total_duration_secs: duration,
        total_artists: artists,
        total_albums: albums,
    }))
}

/// API handler: Get filters (artists and genres)
async fn api_filters(
    State(state): State<Arc<AppState>>,
) -> Result<Json<FiltersResponse>, StatusCode> {
    let db_path = Database::get_db_path(&state.catalog_dir);
    let db = Database::open(&db_path).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let artists = db
        .get_artists()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let genres = db
        .get_genres()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(FiltersResponse { artists, genres }))
}

/// API handler: Get scan status
async fn api_scan_status(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ScanStatus>, StatusCode> {
    let status = state
        .scan_status
        .read()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .clone();
    Ok(Json(status))
}

/// Convert Track to TrackView for API
fn track_to_view(track: Track, music_dir: &Path) -> TrackView {
    // Convert absolute path to relative path for the audio URL
    let relative_path = track
        .path
        .strip_prefix(music_dir)
        .unwrap_or(&track.path)
        .to_string_lossy()
        .to_string();
    let audio_url = format!("/music/{}", url_encode(&relative_path));
    let path = track.path.to_string_lossy().to_string();
    let filename = track.filename.clone();
    let title = track.display_title();
    let artist = track.display_artist();
    let album = track.display_album();
    let year = track.year.map(|y| y.to_string()).unwrap_or_default();
    let genre = track.genre.clone().unwrap_or_default();
    let duration = track.display_duration();
    let duration_secs = track.duration.map(|d| d.as_secs() as i64).unwrap_or(0);
    let track_number = track
        .track_number
        .map(|t| t.to_string())
        .unwrap_or_default();

    TrackView {
        path,
        filename,
        title,
        artist,
        album,
        year,
        genre,
        duration,
        duration_secs,
        track_number,
        audio_url,
    }
}

/// URL encode a string
fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                (b as char).to_string()
            }
            b' ' => "%20".to_string(),
            _ => format!("%{:02X}", b),
        })
        .collect()
}

/// Get all local IP addresses
fn get_local_ips() -> Vec<String> {
    let mut ips = Vec::new();

    // Try to get IPs using system command first (works on most Unix systems)
    if let Ok(output) = std::process::Command::new("hostname").args(["-I"]).output() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        for ip in stdout.split_whitespace() {
            if ip.parse::<std::net::IpAddr>().is_ok() {
                ips.push(ip.to_string());
            }
        }
    }

    // Fallback: try to get from network interfaces
    if ips.is_empty() {
        if let Ok(addrs) = std::net::TcpListener::bind("0.0.0.0:0") {
            if let Ok(_local_addr) = addrs.local_addr() {
                // This doesn't give us external IPs, just confirms binding works
            }
        }
    }

    ips
}

pub async fn start_server(
    catalog_dir: PathBuf,
    music_dir: PathBuf,
    port: u16,
    shared_state: Option<Arc<AppState>>,
) -> Result<()> {
    println!("╔══════════════════════════════════════════════════════════╗");
    println!("║             Music Catalog Server Started                 ║");
    println!("╚══════════════════════════════════════════════════════════╝");
    println!();

    let local_ips = get_local_ips();

    if local_ips.is_empty() {
        println!("Server accessible at: http://0.0.0.0:{}", port);
        println!("  (Use your machine's IP address to access from other devices)");
    } else {
        println!("Server accessible at:");
        println!("  http://0.0.0.0:{} (all interfaces)", port);
        println!();
        println!("Access from other devices on your network:");
        for ip in &local_ips {
            println!("  http://{}:{}", ip, port);
        }
    }

    println!();
    println!("Serving catalog from: {}", catalog_dir.display());
    println!("Serving music from: {}", music_dir.display());
    println!("  API endpoints:");
    println!("    GET /api/search?q=query&page=1&limit=50");
    println!("    GET /api/stats");
    println!("    GET /api/filters");
    println!("    GET /api/scan-status");
    println!();
    println!("Press Ctrl+C to stop the server");
    println!();

    // Use provided shared state or create new one
    let state = shared_state.unwrap_or_else(|| {
        Arc::new(AppState::new(catalog_dir.clone(), music_dir.clone()))
    });

    let cors = CorsLayer::permissive();

    // API routes
    let api_routes = Router::new()
        .route("/search", get(api_search))
        .route("/stats", get(api_stats))
        .route("/filters", get(api_filters))
        .route("/scan-status", get(api_scan_status));

    let app = Router::new()
        .nest("/api", api_routes)
        .nest_service("/music", ServeDir::new(&music_dir))
        .nest_service("/covers", ServeDir::new(catalog_dir.join("covers")))
        .nest_service("/", ServeDir::new(&catalog_dir))
        .layer(cors)
        .layer(middleware::from_fn(logging_middleware))
        .with_state(state);

    // Bind to 0.0.0.0 to accept connections from any interface
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;

    Ok(())
}
