use crate::cache::Cache;
use crate::models::Track;
use anyhow::{Context, Result};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::probe::Probe;
use lofty::tag::Accessor;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use walkdir::WalkDir;

fn is_audio_file(ext: &str) -> bool {
    matches!(
        ext.to_lowercase().as_str(),
        "mp3" | "ogg" | "oga" | "opus" | "flac" | "m4a" | "mp4" | "wav" | "wma" | "aac"
    )
}

pub fn scan_directory(
    dir: &Path,
    traverse: bool,
    cache: &Option<Cache>,
    db_mtimes: &HashMap<PathBuf, u64>,
) -> Result<(Vec<Track>, Vec<PathBuf>, HashSet<PathBuf>)> {
    // First, collect all audio file paths
    let mut audio_files = Vec::new();

    if traverse {
        for entry in WalkDir::new(dir)
            .follow_links(false)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
        {
            let path = entry.path();
            if let Some(ext) = path.extension() {
                if is_audio_file(&ext.to_string_lossy()) {
                    audio_files.push(path.to_path_buf());
                }
            }
        }
    } else {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.is_file() {
                if let Some(ext) = path.extension() {
                    if is_audio_file(&ext.to_string_lossy()) {
                        audio_files.push(path);
                    }
                }
            }
        }
    }

    // Create a set of all found paths for tracking deleted files
    let all_found_paths: HashSet<PathBuf> = audio_files.iter().cloned().collect();

    let total_files = audio_files.len();
    if total_files > 0 {
        println!("  Found {} audio files", total_files);
    }

    // Use cache to separate cached tracks from tracks that need parsing
    let (cached_tracks, needs_parsing) = crate::cache::get_cached_tracks(cache, &audio_files);

    // Check mtimes against database - only parse files that are new or changed
    let mut unchanged_tracks = Vec::new();
    let mut changed_or_new_paths = Vec::new();

    for path in needs_parsing {
        if let Some(current_mtime) = get_file_mtime(&path) {
            if let Some(stored_mtime) = db_mtimes.get(&path) {
                if current_mtime == *stored_mtime {
                    // File unchanged, skip parsing
                    unchanged_tracks.push(path);
                    continue;
                }
            }
        }
        // File is new or changed, needs parsing
        changed_or_new_paths.push(path);
    }

    // Report statistics
    if let Some(ref _cache_data) = cache {
        if !cached_tracks.is_empty() {
            println!("  Using cache for {} tracks", cached_tracks.len());
        }
    }

    if !unchanged_tracks.is_empty() {
        println!(
            "  {} tracks unchanged (will load from DB)",
            unchanged_tracks.len()
        );
    }

    if !changed_or_new_paths.is_empty() {
        println!(
            "  Parsing {} new/changed tracks",
            changed_or_new_paths.len()
        );
    }

    // Parse only the files that need it
    let mut parsed_tracks = cached_tracks;
    let total_to_parse = changed_or_new_paths.len();
    let mut success_count = 0;
    let mut fail_count = 0;

    for (i, path) in changed_or_new_paths.iter().enumerate() {
        // Print progress every 100 files or at the end
        if total_to_parse > 100 && (i + 1) % 100 == 0 {
            print!("\r  Parsing {}/{} files...", i + 1, total_to_parse);
            std::io::Write::flush(&mut std::io::stdout()).ok();
        }

        match parse_audio_file(path) {
            Ok(track) => {
                parsed_tracks.push(track);
                success_count += 1;
            }
            Err(e) => {
                eprintln!("\n  Warning: Failed to parse {:?}: {}", path, e);
                fail_count += 1;
            }
        }
    }

    if total_to_parse > 100 {
        println!(); // Newline after progress
    }

    if fail_count > 0 {
        println!(
            "  Successfully parsed: {}, Failed: {}",
            success_count, fail_count
        );
    }

    // Sort all tracks
    parsed_tracks.sort_by(|a, b| {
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

    Ok((parsed_tracks, changed_or_new_paths, all_found_paths))
}

fn get_file_mtime(path: &Path) -> Option<u64> {
    fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
}

/// Extract artist and title from filename when ID3 tags are missing.
/// Handles common patterns like "Artist - Title.mp3" or "Artist - Album - 01 - Title.mp3"
fn parse_filename_metadata(filename: &str) -> (Option<String>, Option<String>) {
    let separators = [" - ", "_", " ~ "];

    for sep in &separators {
        let parts: Vec<&str> = filename.split(sep).collect();

        if parts.len() >= 2 {
            let artist = parts[0].trim().to_string();
            let title = parts.last().unwrap().trim().to_string();

            let title = remove_track_prefix(&title);

            if !artist.is_empty() && !title.is_empty() {
                return (Some(artist), Some(title));
            }
        }
    }

    (None, None)
}

/// Remove track number prefix from title (e.g., "01 - Title" -> "Title")
fn remove_track_prefix(title: &str) -> String {
    let prefixes = ["^\\d+\\s*[-.]\\s*", "^\\d+\\s*"];

    for pattern in &prefixes {
        if let Ok(re) = regex::Regex::new(pattern) {
            let cleaned = re.replace(title, "").to_string();
            if cleaned != title && !cleaned.trim().is_empty() {
                return cleaned.trim().to_string();
            }
        }
    }

    title.to_string()
}

fn parse_audio_file(path: &Path) -> Result<Track> {
    let filename = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    let tagged_file = Probe::open(path)
        .context("Failed to open file")?
        .read()
        .context("Failed to read file")?;

    let properties = tagged_file.properties();

    // Try to get metadata from any available tag (ID3v2, ID3v1, APE, etc.)
    // First try primary_tag (usually ID3v2), then fall back to first available tag
    let tag = tagged_file
        .primary_tag()
        .or_else(|| tagged_file.first_tag());

    let mut title = tag.and_then(|t| t.title().map(|s| s.to_string()));
    let mut artist = tag.and_then(|t| t.artist().map(|s| s.to_string()));
    let album = tag.and_then(|t| t.album().map(|s| s.to_string()));
    let genre = tag.and_then(|t| t.genre().map(|s| s.to_string()));

    // Fallback: parse filename if artist or title is missing from ID3 tags
    if artist.is_none() || title.is_none() {
        let (parsed_artist, parsed_title) = parse_filename_metadata(&filename);

        if artist.is_none() {
            artist = parsed_artist;
        }
        if title.is_none() {
            title = parsed_title;
        }
    }

    let year = tag.and_then(|t| {
        t.year().or_else(|| {
            t.get_string(&lofty::tag::ItemKey::RecordingDate)
                .and_then(|s| s.parse::<u32>().ok())
        })
    });

    let track_number = tag.and_then(|t| t.track());

    let duration = properties.duration();

    let has_cover = tag.is_some_and(|t| !t.pictures().is_empty());

    let mtime = get_file_mtime(path);

    Ok(Track {
        path: path.to_path_buf(),
        filename,
        title,
        artist,
        album,
        year,
        genre,
        duration: Some(duration),
        has_cover,
        track_number,
        mtime,
    })
}

pub fn extract_cover_art(track: &Track, output_dir: &Path) -> Result<Option<PathBuf>> {
    if !track.has_cover {
        return Ok(None);
    }

    let tagged_file = Probe::open(&track.path)?.read()?;

    if let Some(tag) = tagged_file.primary_tag() {
        for picture in tag.pictures() {
            if picture.pic_type() == PictureType::CoverFront {
                let ext = match picture.mime_type() {
                    Some(lofty::picture::MimeType::Png) => "png",
                    _ => "jpg",
                };

                let cover_filename =
                    format!("{}_cover.{}", sanitize_filename(&track.filename), ext);
                let cover_path = output_dir.join(&cover_filename);

                fs::write(&cover_path, picture.data())?;
                return Ok(Some(cover_path));
            }
        }
    }

    Ok(None)
}

fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
}
