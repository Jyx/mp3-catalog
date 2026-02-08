use crate::models::Track;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const CACHE_VERSION: u32 = 1;
const CACHE_FILENAME: &str = ".mp3-catalog-cache.json";

#[derive(Debug, Serialize, Deserialize)]
struct CachedTrack {
    mtime: u64,
    track: Track,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Cache {
    version: u32,
    tracks: HashMap<PathBuf, CachedTrack>,
}

impl Cache {
    fn new() -> Self {
        Self {
            version: CACHE_VERSION,
            tracks: HashMap::new(),
        }
    }
}

/// Get the cache file path (stored in the catalog directory)
pub fn get_cache_path(catalog_dir: &Path) -> PathBuf {
    catalog_dir.join(CACHE_FILENAME)
}

/// Load cache from disk
pub fn load_cache(catalog_dir: &Path) -> Result<Option<Cache>> {
    let cache_path = get_cache_path(catalog_dir);

    if !cache_path.exists() {
        return Ok(None);
    }

    let content = fs::read_to_string(&cache_path)
        .with_context(|| format!("Failed to read cache from {}", cache_path.display()))?;

    let cache: Cache = serde_json::from_str(&content)
        .with_context(|| "Failed to parse cache file (may be corrupted or old version)")?;

    if cache.version != CACHE_VERSION {
        println!("Cache version mismatch, rebuilding...");
        return Ok(None);
    }

    Ok(Some(cache))
}

/// Save cache to disk
pub fn save_cache(catalog_dir: &Path, tracks: &[Track]) -> Result<()> {
    let cache_path = get_cache_path(catalog_dir);
    let mut cache = Cache::new();

    for track in tracks {
        if let Ok(metadata) = fs::metadata(&track.path) {
            if let Ok(mtime) = metadata.modified() {
                if let Ok(duration) = mtime.duration_since(SystemTime::UNIX_EPOCH) {
                    cache.tracks.insert(
                        track.path.clone(),
                        CachedTrack {
                            mtime: duration.as_secs(),
                            track: track.clone(),
                        },
                    );
                }
            }
        }
    }

    let json = serde_json::to_string_pretty(&cache).context("Failed to serialize cache")?;

    fs::write(&cache_path, json)
        .with_context(|| format!("Failed to write cache to {}", cache_path.display()))?;

    Ok(())
}

/// Check if a cached track is still valid (file hasn't changed)
pub fn is_cache_valid(track_path: &Path, cached_mtime: u64) -> bool {
    match fs::metadata(track_path) {
        Ok(metadata) => match metadata.modified() {
            Ok(mtime) => match mtime.duration_since(SystemTime::UNIX_EPOCH) {
                Ok(duration) => duration.as_secs() == cached_mtime,
                Err(_) => false,
            },
            Err(_) => false,
        },
        Err(_) => false,
    }
}

/// Get valid cached tracks and return paths that need re-parsing
pub fn get_cached_tracks(
    cache: &Option<Cache>,
    audio_files: &[PathBuf],
) -> (Vec<Track>, Vec<PathBuf>) {
    let mut cached_tracks = Vec::new();
    let mut needs_parsing = Vec::new();

    if let Some(ref cache_data) = cache {
        for path in audio_files {
            if let Some(cached) = cache_data.tracks.get(path) {
                if is_cache_valid(path, cached.mtime) {
                    cached_tracks.push(cached.track.clone());
                    continue;
                }
            }
            needs_parsing.push(path.clone());
        }
    } else {
        needs_parsing = audio_files.to_vec();
    }

    (cached_tracks, needs_parsing)
}
