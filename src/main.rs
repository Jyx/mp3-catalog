mod config;
mod db;
mod html_generator;
mod m3u_generator;
mod models;
mod parser;
mod scanner;
mod server;

use crate::config::Config;
use crate::db::Database;
use crate::models::ScanStatus;
use crate::scanner::{background_scan_with_progress, parallel_scan_directory, ScanConfig};
use crate::server::AppState;
use anyhow::Result;
use clap::Parser;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

#[derive(Parser)]
#[command(name = "mp3-catalog")]
#[command(about = "Generate a beautiful HTML catalog of your music files")]
#[command(version)]
struct Cli {
    /// Source directory containing audio files (MP3, OGG, etc.)
    #[arg(short, long)]
    input: Option<PathBuf>,

    /// Output directory for generated files
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// Generate M3U playlist
    #[arg(long)]
    generate_m3u: bool,

    /// Extract and embed cover art
    #[arg(long)]
    extract_covers: bool,

    /// Traverse subdirectories recursively
    #[arg(short, long)]
    traverse: bool,

    /// Start HTTP server after generating catalog
    #[arg(short, long)]
    serve: bool,

    /// Port for HTTP server
    #[arg(short, long)]
    port: Option<u16>,

    /// Force full re-parse, ignore database
    #[arg(long)]
    force_refresh: bool,

    /// Serve only - skip parsing if catalog exists (fastest restart)
    #[arg(long)]
    serve_only: bool,

    /// Number of parallel scanning threads [default: number of CPUs]
    #[arg(short = 'j', long)]
    threads: Option<usize>,

    /// Scan in background while server runs (server mode only)
    #[arg(long)]
    background_scan: bool,
}

fn get_default_output_dir() -> PathBuf {
    dirs::config_dir()
        .expect("Could not determine config directory")
        .join("mp3-catalog")
}

#[tokio::main]
async fn main() -> Result<()> {
    // Load saved config first
    let mut config = Config::load()?;

    // Parse CLI arguments
    let cli = Cli::parse();

    // Merge CLI args with config (CLI takes precedence)
    let input_dir = match cli.input {
        Some(path) => {
            let canonical = std::fs::canonicalize(&path)?;
            config.input = Some(canonical.clone());
            canonical
        }
        None => match config.input.clone() {
            Some(path) => {
                let canonical = std::fs::canonicalize(&path)?;
                config.input = Some(canonical.clone());
                canonical
            }
            None => std::fs::canonicalize(".")?,
        },
    };

    let output_dir = match cli.output {
        Some(path) => {
            // Create output directory if it doesn't exist, then canonicalize
            std::fs::create_dir_all(&path)?;
            let canonical = std::fs::canonicalize(&path)?;
            config.output = Some(canonical.clone());
            canonical
        }
        None => match config.output.clone() {
            Some(path) => {
                // Ensure the configured output directory exists
                std::fs::create_dir_all(&path)?;
                path
            }
            None => get_default_output_dir(),
        },
    };

    // For boolean flags, CLI presence overrides config, otherwise use config value
    let traverse = if cli.traverse {
        config.traverse = true;
        true
    } else {
        config.traverse
    };

    let serve = if cli.serve {
        config.serve = true;
        true
    } else {
        config.serve
    };

    let extract_covers = if cli.extract_covers {
        config.extract_covers = true;
        true
    } else {
        config.extract_covers
    };

    let generate_m3u = if cli.generate_m3u {
        config.generate_m3u = true;
        true
    } else {
        config.generate_m3u
    };

    let port = if let Some(p) = cli.port {
        config.port = p;
        p
    } else {
        config.port
    };

    let background_scan = cli.background_scan;

    // Save config early, before any heavy lifting
    config.save()?;

    let html_path = output_dir.join("index.html");
    let db_path = Database::get_db_path(&output_dir);

    // Handle serve-only mode: skip parsing if catalog exists
    if cli.serve_only {
        if !db_path.exists() {
            eprintln!("Error: No existing database found at {}", db_path.display());
            eprintln!("Run without --serve-only first to generate the catalog");
            std::process::exit(1);
        }

        println!("Serve-only mode: Skipping parsing, using existing database");
        println!("Starting server...");
        server::start_server(output_dir.clone(), input_dir.clone(), port, None).await?;
        return Ok(());
    }

    // Create output directory before opening database
    std::fs::create_dir_all(&output_dir)?;

    // Initialize database early so we can use it for mtime comparison
    println!("Initializing database...");
    let database = Database::open(&db_path)?;

    if cli.force_refresh {
        println!("Force refresh: clearing database");
        database.clear_tracks()?;
    }

    // Get all track mtimes from database for comparison
    let db_mtimes = database.get_all_track_mtims()?;

    // Configure parallel scanning
    let scan_config = ScanConfig {
        num_threads: cli.threads.unwrap_or_else(num_cpus::get),
        channel_capacity: 2000,
    };

    if serve && background_scan {
        // Background scanning mode: start server immediately, scan in background
        println!("Starting server with background scanning...");
        println!("The catalog will populate as files are scanned.");
        println!();

        // Generate initial HTML file (empty tracks - will be populated via API)
        let covers_dir = output_dir.join("covers");
        println!("Generating initial HTML catalog...");
        html_generator::generate_html(&[], &html_path, &covers_dir, &input_dir)?;
        println!("HTML catalog saved to: {}", html_path.display());

        // Create shared state
        let app_state = Arc::new(AppState::new(output_dir.clone(), input_dir.clone()));
        let scan_state = Arc::clone(&app_state);

        // Spawn background scanning thread
        let input_dir_clone = input_dir.clone();
        let db_path_clone = db_path.clone();
        let scan_config_clone = scan_config.clone();

        thread::spawn(move || {
            println!("Background scanning thread started");

            // Open a new database connection for the background thread
            let db = match Database::open(&db_path_clone) {
                Ok(db) => db,
                Err(e) => {
                    eprintln!("Failed to open database for background scanning: {}", e);
                    return;
                }
            };

            // Get mtimes again in case they changed
            let db_mtimes = match db.get_all_track_mtims() {
                Ok(mtimes) => mtimes,
                Err(e) => {
                    eprintln!("Failed to get mtimes: {}", e);
                    std::collections::HashMap::new()
                }
            };

            // Update status to show we're starting
            scan_state.update_scan_status(ScanStatus {
                is_scanning: true,
                total_files: 0,
                processed_files: 0,
                current_phase: "Discovering".to_string(),
                eta_seconds: None,
            });

            // Clone scan_state for the progress callback
            let scan_state_callback = Arc::clone(&scan_state);

            // Create progress callback
            let progress_callback: scanner::ProgressCallback =
                Box::new(move |processed, total, phase| {
                    let percentage = if total > 0 {
                        (processed as f64 / total as f64 * 100.0) as u64
                    } else {
                        0
                    };

                    scan_state_callback.update_scan_status(ScanStatus {
                        is_scanning: true,
                        total_files: total,
                        processed_files: processed,
                        current_phase: phase.to_string(),
                        eta_seconds: None,
                    });

                    if processed % 100 == 0 || processed == total {
                        println!(
                            "  Background scan: {}/{} ({:.1}%)",
                            processed, total, percentage as f64
                        );
                    }
                });

            // Run background scan with incremental updates
            match background_scan_with_progress(
                &input_dir_clone,
                traverse,
                &db_mtimes,
                scan_config_clone,
                &db,
                Some(progress_callback),
            ) {
                Ok(result) => {
                    println!(
                        "  Background scan completed: {} tracks parsed in {:.2}s",
                        result.parsed_count,
                        result.duration.as_secs_f64()
                    );

                    // Remove tracks that no longer exist
                    if let Err(e) = db.remove_missing_tracks(&result.all_found_paths) {
                        eprintln!("Warning: Failed to remove missing tracks: {}", e);
                    }

                    // Mark scanning as complete
                    scan_state.update_scan_status(ScanStatus {
                        is_scanning: false,
                        total_files: result.parsed_count,
                        processed_files: result.parsed_count,
                        current_phase: "Complete".to_string(),
                        eta_seconds: None,
                    });
                }
                Err(e) => {
                    eprintln!("Background scanning failed: {}", e);
                    // Mark scanning as failed/complete
                    scan_state.update_scan_status(ScanStatus {
                        is_scanning: false,
                        total_files: 0,
                        processed_files: 0,
                        current_phase: "Failed".to_string(),
                        eta_seconds: None,
                    });
                }
            }
        });

        // Start server immediately (doesn't wait for scanning)
        server::start_server(output_dir.clone(), input_dir.clone(), port, Some(app_state)).await?;
    } else {
        // Standard blocking scan mode
        println!("Scanning for audio files in: {}", input_dir.display());

        let scan_result = parallel_scan_directory(&input_dir, traverse, &db_mtimes, scan_config)?;

        let parsed_tracks = scan_result.tracks;
        let changed_paths = scan_result.changed_paths;
        let all_found_paths = scan_result.all_found_paths;

        println!(
            "  Scan completed in {:.2}s (parsed: {}, unchanged: {})",
            scan_result.duration.as_secs_f64(),
            scan_result.parsed_count,
            scan_result.skipped_count
        );

        // Remove tracks that no longer exist on disk
        if !cli.force_refresh {
            match database.remove_missing_tracks(&all_found_paths) {
                Ok(removed_count) => {
                    if removed_count > 0 {
                        println!("Removed {} tracks that no longer exist", removed_count);
                    }
                }
                Err(e) => eprintln!("Warning: Failed to remove missing tracks: {}", e),
            }
        }

        // Combine tracks: load unchanged from DB, use newly parsed for changed files
        let all_tracks = if changed_paths.is_empty() && !cli.force_refresh {
            println!(
                "No changes detected, loading {} tracks from database",
                db_mtimes.len()
            );
            database.get_all_tracks()?
        } else {
            let changed_set: HashSet<_> = changed_paths.iter().collect();

            let mut all_tracks = if cli.force_refresh {
                Vec::new()
            } else {
                database
                    .get_all_tracks()?
                    .into_iter()
                    .filter(|t| !changed_set.contains(&t.path))
                    .collect()
            };

            all_tracks.extend(parsed_tracks);

            all_tracks.sort_by(|a, b| {
                let a_key = format!(
                    "{} - {}",
                    a.artist.as_deref().unwrap_or(""),
                    a.title.as_deref().unwrap_or("")
                );
                let b_key = format!(
                    "{} - {}",
                    b.artist.as_deref().unwrap_or(""),
                    b.title.as_deref().unwrap_or("")
                );
                a_key.cmp(&b_key)
            });

            all_tracks
        };

        if all_tracks.is_empty() {
            println!("No audio files found in the specified directory.");
            return Ok(());
        }

        println!("Found {} tracks total", all_tracks.len());

        // Only upsert the tracks that were actually parsed
        if !changed_paths.is_empty() {
            println!(
                "Updating database with {} changed/new tracks...",
                changed_paths.len()
            );
            let changed_tracks: Vec<_> = all_tracks
                .iter()
                .filter(|t| changed_paths.contains(&t.path))
                .collect();
            database.upsert_tracks_batch(&changed_tracks)?;
            println!("Database updated successfully");
        } else {
            println!("No database updates needed (all files unchanged)");
        }

        let covers_dir = output_dir.join("covers");
        if extract_covers {
            std::fs::create_dir_all(&covers_dir)?;
            println!("Extracting cover art...");
            for track in &all_tracks {
                if let Err(e) = parser::extract_cover_art(track, &covers_dir) {
                    eprintln!(
                        "Warning: Failed to extract cover for {:?}: {}",
                        track.path, e
                    );
                }
            }
        }

        println!("Generating HTML catalog...");
        html_generator::generate_html(&all_tracks, &html_path, &covers_dir, &input_dir)?;
        println!("HTML catalog saved to: {}", html_path.display());

        if generate_m3u {
            let m3u_path = output_dir.join("playlist.m3u");
            println!("Generating M3U playlist...");
            m3u_generator::generate_m3u(&all_tracks, &m3u_path, &input_dir)?;
            println!("M3U playlist saved to: {}", m3u_path.display());
        }

        if serve {
            println!("\nStarting server...");
            server::start_server(output_dir.clone(), input_dir.clone(), port, None).await?;
        } else {
            println!(
                "\nDone! Open {} in your browser to view the catalog.",
                html_path.display()
            );
            println!("Tip: Use --serve flag to start a web server for playback.");
        }
    }

    Ok(())
}
