use anyhow::Result;
use axum::{
    body::Body,
    extract::{ConnectInfo, Request},
    middleware::{self, Next},
    response::Response,
    Router,
};
use chrono::Local;
use std::net::SocketAddr;
use std::path::PathBuf;
use tower_http::cors::CorsLayer;
use tower_http::services::ServeDir;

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

pub async fn start_server(catalog_dir: PathBuf, music_dir: PathBuf, port: u16) -> Result<()> {
    println!("╔══════════════════════════════════════════════════════════╗");
    println!("║              MP3 Catalog Server Started                  ║");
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
    println!();
    println!("Press Ctrl+C to stop the server");
    println!();

    let cors = CorsLayer::permissive();

    let app = Router::new()
        .nest_service("/music", ServeDir::new(&music_dir))
        .nest_service("/", ServeDir::new(&catalog_dir))
        .layer(cors)
        .layer(middleware::from_fn(logging_middleware));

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
