mod html_generator;
mod m3u_generator;
mod models;
mod parser;
mod server;

use anyhow::Result;
use clap::Parser;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "mp3-catalog")]
#[command(about = "Generate a beautiful HTML catalog of your MP3 files")]
#[command(version)]
struct Cli {
    /// Source directory containing MP3 files
    #[arg(short, long, default_value = ".")]
    input: PathBuf,

    /// Output directory for generated files
    #[arg(short, long, default_value = "./mp3-catalog")]
    output: PathBuf,

    /// Skip M3U playlist generation
    #[arg(long)]
    no_m3u: bool,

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
    #[arg(short, long, default_value = "8080")]
    port: u16,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    let input_dir = std::fs::canonicalize(&cli.input)?;
    let output_dir = &cli.output;

    println!("Scanning for MP3 files in: {}", input_dir.display());

    let tracks = parser::scan_directory(&input_dir, cli.traverse)?;

    if tracks.is_empty() {
        println!("No MP3 files found in the specified directory.");
        return Ok(());
    }

    println!("Found {} tracks", tracks.len());

    std::fs::create_dir_all(output_dir)?;

    let covers_dir = output_dir.join("covers");
    if cli.extract_covers {
        std::fs::create_dir_all(&covers_dir)?;
        println!("Extracting cover art...");
        for track in &tracks {
            if let Err(e) = parser::extract_cover_art(track, &covers_dir) {
                eprintln!(
                    "Warning: Failed to extract cover for {:?}: {}",
                    track.path, e
                );
            }
        }
    }

    let html_path = output_dir.join("index.html");
    println!("Generating HTML catalog...");
    html_generator::generate_html(&tracks, &html_path, &covers_dir, &input_dir)?;
    println!("HTML catalog saved to: {}", html_path.display());

    if !cli.no_m3u {
        let m3u_path = output_dir.join("playlist.m3u");
        println!("Generating M3U playlist...");
        m3u_generator::generate_m3u(&tracks, &m3u_path, &input_dir)?;
        println!("M3U playlist saved to: {}", m3u_path.display());
    }

    if cli.serve {
        println!("\nStarting server...");
        server::start_server(output_dir.clone(), input_dir.clone(), cli.port).await?;
    } else {
        println!(
            "\nDone! Open {} in your browser to view the catalog.",
            html_path.display()
        );
        println!("Tip: Use --serve flag to start a web server for playback.");
    }

    Ok(())
}
