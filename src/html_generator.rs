use crate::models::Track;
use anyhow::Result;
use askama::Template;
use std::path::Path;

#[derive(Template)]
#[template(path = "index.html")]
struct CatalogTemplate {
    tracks: Vec<TrackView>,
    total_tracks: usize,
    total_duration: String,
    artists: Vec<String>,
    albums: Vec<String>,
    genres: Vec<String>,
}

#[derive(Debug, Clone)]
struct TrackView {
    title: String,
    artist: String,
    album: String,
    year: String,
    genre: String,
    duration: String,
    track_number: String,
    cover_filename: Option<String>,
    relative_path: String,
    audio_url: String,
}

pub fn generate_html(
    tracks: &[Track],
    output_path: &Path,
    _cover_dir: &Path,
    base_dir: &Path,
) -> Result<()> {
    let track_views: Vec<TrackView> = tracks
        .iter()
        .map(|t| {
            let rel_path = t.relative_path(base_dir);
            TrackView {
                title: t.display_title(),
                artist: t.display_artist(),
                album: t.display_album(),
                year: t.year.map(|y| y.to_string()).unwrap_or_default(),
                genre: t.genre.clone().unwrap_or_default(),
                duration: t.display_duration(),
                track_number: t.track_number.map(|n| n.to_string()).unwrap_or_default(),
                cover_filename: if t.has_cover {
                    Some(format!("{}_cover.jpg", sanitize_filename(&t.filename)))
                } else {
                    None
                },
                relative_path: rel_path.clone(),
                audio_url: format!("/music/{}", url_encode(&rel_path)),
            }
        })
        .collect();

    let total_duration_secs: u64 = tracks
        .iter()
        .filter_map(|t| t.duration.map(|d| d.as_secs()))
        .sum();
    let total_mins = total_duration_secs / 60;
    let total_hours = total_mins / 60;
    let total_duration = if total_hours > 0 {
        format!("{}h {}m", total_hours, total_mins % 60)
    } else {
        format!("{}m", total_mins)
    };

    let mut artist_set: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut album_set: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut genre_set: std::collections::HashSet<String> = std::collections::HashSet::new();

    for track in tracks {
        if let Some(ref artist) = track.artist {
            artist_set.insert(artist.clone());
        }
        if let Some(ref album) = track.album {
            album_set.insert(album.clone());
        }
        if let Some(ref genre) = track.genre {
            genre_set.insert(genre.clone());
        }
    }

    let mut artists: Vec<String> = artist_set.into_iter().collect();
    let mut albums: Vec<String> = album_set.into_iter().collect();
    let mut genres: Vec<String> = genre_set.into_iter().collect();

    artists.sort();
    albums.sort();
    genres.sort();

    let template = CatalogTemplate {
        tracks: track_views,
        total_tracks: tracks.len(),
        total_duration,
        artists,
        albums,
        genres,
    };

    let html = template.render()?;
    std::fs::write(output_path, html)?;

    Ok(())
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

fn url_encode(path: &str) -> String {
    path.split('/')
        .map(|segment| {
            segment
                .bytes()
                .map(|b| {
                    // Check if byte is unreserved character (RFC 3986)
                    // A-Z, a-z, 0-9, -, _, ., ~
                    if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.' || b == b'~'
                    {
                        (b as char).to_string()
                    } else {
                        format!("%{:02X}", b)
                    }
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("/")
}
