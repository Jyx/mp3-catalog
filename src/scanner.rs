use crate::models::Track;
use crate::parser::parse_audio_file;
use anyhow::Result;
use crossbeam_channel::bounded;
use indicatif::{ProgressBar, ProgressStyle};
use jwalk::WalkDir;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

/// Configuration for parallel scanning
#[derive(Clone)]
pub struct ScanConfig {
    pub num_threads: usize,
    pub channel_capacity: usize,
}

impl Default for ScanConfig {
    fn default() -> Self {
        Self {
            num_threads: num_cpus::get(),
            channel_capacity: 2000,
        }
    }
}

/// Result of a parallel directory scan
pub struct ScanResult {
    pub tracks: Vec<Track>,
    pub changed_paths: Vec<PathBuf>,
    pub all_found_paths: HashSet<PathBuf>,
    pub duration: Duration,
    pub parsed_count: usize,
    pub skipped_count: usize,
}

/// Scan directory in parallel with optimized I/O for ZFS
pub fn parallel_scan_directory(
    dir: &Path,
    traverse: bool,
    db_mtimes: &HashMap<PathBuf, u64>,
    config: ScanConfig,
) -> Result<ScanResult> {
    let start = Instant::now();

    // Phase 1: Collect all audio file paths in parallel
    println!("  Phase 1: Discovering files...");
    let audio_files = collect_audio_files(dir, traverse)?;
    let total_files = audio_files.len();

    if total_files == 0 {
        return Ok(ScanResult {
            tracks: Vec::new(),
            changed_paths: Vec::new(),
            all_found_paths: HashSet::new(),
            duration: start.elapsed(),
            parsed_count: 0,
            skipped_count: 0,
        });
    }

    println!("  Found {} audio files", total_files);

    // Phase 2: Filter unchanged files and prepare work queue
    let (work_items, unchanged_paths) = filter_unchanged_files(audio_files, db_mtimes);
    let to_parse_count = work_items.len();
    let skipped_count = unchanged_paths.len();

    if skipped_count > 0 {
        println!("  {} tracks unchanged (will load from DB)", skipped_count);
    }

    if to_parse_count == 0 {
        // No new/changed files - return empty but with tracking info
        let all_found_paths: HashSet<PathBuf> = unchanged_paths.iter().cloned().collect();
        return Ok(ScanResult {
            tracks: Vec::new(),
            changed_paths: Vec::new(),
            all_found_paths,
            duration: start.elapsed(),
            parsed_count: 0,
            skipped_count,
        });
    }

    println!("  Parsing {} new/changed tracks", to_parse_count);

    // Create progress bar
    let progress = Arc::new(ProgressBar::new(to_parse_count as u64));
    progress.set_style(
        ProgressStyle::default_bar()
            .template("  {spinner:.green} [{bar:40.cyan/blue}] {pos}/{len} ({eta}) {msg}")?
            .progress_chars("#>-"),
    );
    progress.set_message("parsing");

    // Create channels for work distribution
    let (work_tx, work_rx) = bounded::<PathBuf>(config.channel_capacity);
    let (result_tx, result_rx) = bounded::<Option<(Track, PathBuf)>>(config.channel_capacity);

    // Counter for tracking
    let parsed_count = Arc::new(AtomicUsize::new(0));
    let fail_count = Arc::new(AtomicUsize::new(0));

    // Phase 3: Spawn parser workers
    let num_workers = config.num_threads.min(to_parse_count).max(1);
    let mut worker_handles = Vec::with_capacity(num_workers);

    for worker_id in 0..num_workers {
        let work_rx = work_rx.clone();
        let result_tx = result_tx.clone();
        let progress = Arc::clone(&progress);
        let fail_count = Arc::clone(&fail_count);

        let handle = thread::spawn(move || {
            while let Ok(path) = work_rx.recv() {
                match parse_audio_file(&path) {
                    Ok(track) => {
                        let _ = result_tx.send(Some((track, path)));
                        progress.inc(1);
                    }
                    Err(e) => {
                        eprintln!(
                            "\n  Warning: Worker {} failed to parse {:?}: {}",
                            worker_id, path, e
                        );
                        fail_count.fetch_add(1, Ordering::Relaxed);
                        let _ = result_tx.send(None);
                        progress.inc(1);
                    }
                }
            }
        });
        worker_handles.push(handle);
    }

    // Drop original receivers so workers exit when done
    drop(work_rx);
    drop(result_tx);

    // Phase 4: Feed work to workers
    let work_feeder = thread::spawn(move || {
        for path in work_items {
            if work_tx.send(path).is_err() {
                break; // Workers shut down
            }
        }
    });

    // Phase 5: Collect results
    let mut parsed_tracks = Vec::with_capacity(to_parse_count);
    let mut changed_paths = Vec::with_capacity(to_parse_count);

    while let Ok(result) = result_rx.recv() {
        if let Some((track, path)) = result {
            parsed_tracks.push(track);
            changed_paths.push(path);
            parsed_count.fetch_add(1, Ordering::Relaxed);
        }
    }

    // Wait for all workers to complete
    work_feeder.join().ok();
    for handle in worker_handles {
        handle.join().ok();
    }

    progress.finish_with_message("done");

    let fail_count = fail_count.load(Ordering::Relaxed);
    if fail_count > 0 {
        println!(
            "  Successfully parsed: {}, Failed: {}",
            parsed_tracks.len(),
            fail_count
        );
    }

    // Combine all found paths
    let all_found_paths: HashSet<PathBuf> = unchanged_paths
        .into_iter()
        .chain(changed_paths.iter().cloned())
        .collect();

    // Sort tracks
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

    Ok(ScanResult {
        tracks: parsed_tracks,
        changed_paths,
        all_found_paths,
        duration: start.elapsed(),
        parsed_count: parsed_count.load(Ordering::Relaxed),
        skipped_count,
    })
}

/// Collect all audio file paths using parallel directory traversal
fn collect_audio_files(dir: &Path, traverse: bool) -> Result<Vec<PathBuf>> {
    let mut audio_files = Vec::new();

    if traverse {
        // Use jwalk for parallel directory traversal
        // This is much faster on ZFS with many files
        for entry in WalkDir::new(dir)
            .follow_links(false)
            .parallelism(jwalk::Parallelism::RayonNewPool(8))
        {
            let entry = entry?;
            if entry.file_type().is_file() {
                let path = entry.path();
                if let Some(ext) = path.extension() {
                    if is_audio_file(&ext.to_string_lossy()) {
                        audio_files.push(path.to_path_buf());
                    }
                }
            }
        }
    } else {
        // Single directory - no need for parallel traversal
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

    Ok(audio_files)
}

/// Filter out unchanged files, return (files_to_parse, unchanged_paths)
fn filter_unchanged_files(
    paths: Vec<PathBuf>,
    db_mtimes: &HashMap<PathBuf, u64>,
) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut to_parse = Vec::new();
    let mut unchanged = Vec::new();

    for path in paths {
        if let Some(current_mtime) = get_file_mtime(&path) {
            if let Some(stored_mtime) = db_mtimes.get(&path) {
                if current_mtime == *stored_mtime {
                    unchanged.push(path);
                    continue;
                }
            }
        }
        to_parse.push(path);
    }

    (to_parse, unchanged)
}

fn get_file_mtime(path: &Path) -> Option<u64> {
    fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::SystemTime::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
}

fn is_audio_file(ext: &str) -> bool {
    matches!(
        ext.to_lowercase().as_str(),
        "mp3" | "ogg" | "oga" | "opus" | "flac" | "m4a" | "mp4" | "wav" | "wma" | "aac"
    )
}

/// Progress update callback type
pub type ProgressCallback = Box<dyn Fn(usize, usize, &str) + Send + Sync>;

/// Background scanner that updates database incrementally
pub fn background_scan_with_progress(
    dir: &Path,
    traverse: bool,
    db_mtimes: &HashMap<PathBuf, u64>,
    config: ScanConfig,
    db: &crate::db::Database,
    progress_callback: Option<ProgressCallback>,
) -> Result<ScanResult> {
    let start = Instant::now();

    // Phase 1: Collect all audio file paths in parallel
    let audio_files = collect_audio_files(dir, traverse)?;
    let total_files = audio_files.len();

    if total_files == 0 {
        return Ok(ScanResult {
            tracks: Vec::new(),
            changed_paths: Vec::new(),
            all_found_paths: HashSet::new(),
            duration: start.elapsed(),
            parsed_count: 0,
            skipped_count: 0,
        });
    }

    // Phase 2: Filter unchanged files
    let (work_items, unchanged_paths) = filter_unchanged_files(audio_files, db_mtimes);
    let to_parse_count = work_items.len();
    let skipped_count = unchanged_paths.len();

    if to_parse_count == 0 {
        let all_found_paths: HashSet<PathBuf> = unchanged_paths.iter().cloned().collect();
        return Ok(ScanResult {
            tracks: Vec::new(),
            changed_paths: Vec::new(),
            all_found_paths,
            duration: start.elapsed(),
            parsed_count: 0,
            skipped_count,
        });
    }

    // Create channels for work distribution
    let (work_tx, work_rx) = bounded::<PathBuf>(config.channel_capacity);
    let (result_tx, result_rx) = bounded::<Option<(Track, PathBuf)>>(config.channel_capacity);

    // Counters for tracking
    let parsed_count = Arc::new(AtomicUsize::new(0));
    let processed_count = Arc::new(AtomicUsize::new(0));

    // Phase 3: Spawn parser workers
    let num_workers = config.num_threads.min(to_parse_count).max(1);
    let mut worker_handles = Vec::with_capacity(num_workers);

    for _worker_id in 0..num_workers {
        let work_rx = work_rx.clone();
        let result_tx = result_tx.clone();

        let handle = thread::spawn(move || {
            while let Ok(path) = work_rx.recv() {
                match parse_audio_file(&path) {
                    Ok(track) => {
                        let _ = result_tx.send(Some((track, path)));
                    }
                    Err(_e) => {
                        let _ = result_tx.send(None);
                    }
                }
            }
        });
        worker_handles.push(handle);
    }

    // Drop original receivers so workers exit when done
    drop(work_rx);
    drop(result_tx);

    // Phase 4: Feed work to workers
    let work_feeder = thread::spawn(move || {
        for path in work_items {
            if work_tx.send(path).is_err() {
                break;
            }
        }
    });

    // Phase 5: Collect results and write to DB incrementally
    let mut parsed_tracks = Vec::with_capacity(to_parse_count);
    let mut changed_paths = Vec::with_capacity(to_parse_count);

    while let Ok(result) = result_rx.recv() {
        if let Some((track, path)) = result {
            // Insert into database immediately
            if let Err(e) = db.upsert_track(&track) {
                eprintln!("Warning: Failed to save track to DB: {}", e);
            }

            parsed_tracks.push(track);
            changed_paths.push(path);

            let processed = processed_count.fetch_add(1, Ordering::Relaxed) + 1;
            parsed_count.fetch_add(1, Ordering::Relaxed);

            // Call progress callback
            if let Some(ref callback) = progress_callback {
                callback(processed, to_parse_count, "Parsing");
            }
        } else {
            // Failed parse
            let processed = processed_count.fetch_add(1, Ordering::Relaxed) + 1;
            if let Some(ref callback) = progress_callback {
                callback(processed, to_parse_count, "Parsing");
            }
        }
    }

    // Wait for all workers to complete
    work_feeder.join().ok();
    for handle in worker_handles {
        handle.join().ok();
    }

    // Combine all found paths
    let all_found_paths: HashSet<PathBuf> = unchanged_paths
        .into_iter()
        .chain(changed_paths.iter().cloned())
        .collect();

    Ok(ScanResult {
        tracks: parsed_tracks,
        changed_paths,
        all_found_paths,
        duration: start.elapsed(),
        parsed_count: parsed_count.load(Ordering::Relaxed),
        skipped_count,
    })
}
