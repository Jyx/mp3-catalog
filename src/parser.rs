use crate::models::Track;
use anyhow::{Context, Result};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::probe::Probe;
use lofty::tag::Accessor;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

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

/// Parse an audio file and extract metadata
/// This function is thread-safe and can be called concurrently
pub fn parse_audio_file(path: &Path) -> Result<Track> {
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

fn get_file_mtime(path: &Path) -> Option<u64> {
    fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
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
