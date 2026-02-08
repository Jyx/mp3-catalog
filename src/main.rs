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
use crate::scanner::{parallel_scan_directory, ScanConfig};
use anyhow::Result;
use clap::Parser;
use std::collections::HashSet;
use std::path::PathBuf;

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
        server::start_server(output_dir.clone(), input_dir.clone(), port).await?;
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

    println!("Scanning for audio files in: {}", input_dir.display());

    // Configure parallel scanning
    let scan_config = ScanConfig {
        num_threads: cli.threads.unwrap_or_else(num_cpus::get),
        channel_capacity: 2000,
    };

    // Use parallel scanner for better performance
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
        // No new/changed files - load all from database
        println!(
            "No changes detected, loading {} tracks from database",
            db_mtimes.len()
        );
        database.get_all_tracks()?
    } else {
        // Some files changed - combine DB tracks with newly parsed ones
        let changed_set: HashSet<_> = changed_paths.iter().collect();

        // Load unchanged tracks from database
        let mut all_tracks = if cli.force_refresh {
            Vec::new()
        } else {
            database
                .get_all_tracks()?
                .into_iter()
                .filter(|t| !changed_set.contains(&t.path))
                .collect()
        };

        // Add newly parsed tracks
        all_tracks.extend(parsed_tracks);

        // Sort tracks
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

    // Only upsert the tracks that were actually parsed (changed or new)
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
        server::start_server(output_dir.clone(), input_dir.clone(), port).await?;
    } else {
        println!(
            "\nDone! Open {} in your browser to view the catalog.",
            html_path.display()
        );
        println!("Tip: Use --serve flag to start a web server for playback.");
    }

    Ok(())
}
