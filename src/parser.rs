use crate::models::Track;
use anyhow::{Context, Result};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::probe::Probe;
use lofty::tag::Accessor;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub fn scan_directory(dir: &Path, traverse: bool) -> Result<Vec<Track>> {
    let mut tracks = Vec::new();

    if traverse {
        for entry in WalkDir::new(dir)
            .follow_links(false)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
        {
            let path = entry.path();
            if let Some(ext) = path.extension() {
                if ext.to_string_lossy().to_lowercase() == "mp3" {
                    match parse_mp3(path) {
                        Ok(track) => tracks.push(track),
                        Err(e) => eprintln!("Warning: Failed to parse {:?}: {}", path, e),
                    }
                }
            }
        }
    } else {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.is_file() {
                if let Some(ext) = path.extension() {
                    if ext.to_string_lossy().to_lowercase() == "mp3" {
                        match parse_mp3(&path) {
                            Ok(track) => tracks.push(track),
                            Err(e) => eprintln!("Warning: Failed to parse {:?}: {}", path, e),
                        }
                    }
                }
            }
        }
    }

    tracks.sort_by(|a, b| {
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

    Ok(tracks)
}

fn parse_mp3(path: &Path) -> Result<Track> {
    let filename = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    let tagged_file = Probe::open(path)
        .context("Failed to open file")?
        .read()
        .context("Failed to read file")?;

    let tag = tagged_file.primary_tag();
    let properties = tagged_file.properties();

    let title = tag.and_then(|t| t.title().map(|s| s.to_string()));
    let artist = tag.and_then(|t| t.artist().map(|s| s.to_string()));
    let album = tag.and_then(|t| t.album().map(|s| s.to_string()));
    let genre = tag.and_then(|t| t.genre().map(|s| s.to_string()));

    let year = tag.and_then(|t| {
        t.year().or_else(|| {
            t.get_string(&lofty::tag::ItemKey::RecordingDate)
                .and_then(|s| s.parse::<u32>().ok())
        })
    });

    let track_number = tag.and_then(|t| t.track());

    let duration = properties.duration();

    let has_cover = tag.is_some_and(|t| !t.pictures().is_empty());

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
