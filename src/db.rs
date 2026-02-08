use crate::models::Track;
use anyhow::{Context, Result};
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};

pub struct Database {
    conn: Connection,
}

impl Database {
    /// Open or create database at the specified path
    pub fn open(db_path: &Path) -> Result<Self> {
        let conn = Connection::open(db_path)
            .with_context(|| format!("Failed to open database at {}", db_path.display()))?;

        // Enable WAL mode for better concurrency and performance
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA cache_size = 10000;
             PRAGMA temp_store = MEMORY;",
        )?;

        let db = Self { conn };
        db.init_tables()?;

        Ok(db)
    }

    /// Initialize database tables
    fn init_tables(&self) -> Result<()> {
        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS tracks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                path TEXT UNIQUE NOT NULL,
                filename TEXT NOT NULL,
                title TEXT,
                artist TEXT,
                album TEXT,
                year INTEGER,
                genre TEXT,
                duration_secs INTEGER,
                has_cover BOOLEAN NOT NULL DEFAULT 0,
                track_number INTEGER,
                mtime INTEGER,
                created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
                updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
            );

            CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist);
            CREATE INDEX IF NOT EXISTS idx_tracks_album ON tracks(album);
            CREATE INDEX IF NOT EXISTS idx_tracks_title ON tracks(title);
            CREATE INDEX IF NOT EXISTS idx_tracks_genre ON tracks(genre);
            CREATE INDEX IF NOT EXISTS idx_tracks_path ON tracks(path);

            CREATE TABLE IF NOT EXISTS metadata (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            
            INSERT OR IGNORE INTO metadata (key, value) VALUES ('version', '1');
            ",
        )?;

        Ok(())
    }

    /// Get database path for a catalog directory
    pub fn get_db_path(catalog_dir: &Path) -> PathBuf {
        catalog_dir.join("catalog.db")
    }

    /// Search tracks with pagination
    pub fn search_tracks(
        &self,
        query: Option<&str>,
        artist: Option<&str>,
        album: Option<&str>,
        genre: Option<&str>,
        offset: i64,
        limit: i64,
    ) -> Result<Vec<Track>> {
        let mut sql = String::from("SELECT * FROM tracks WHERE 1=1");
        let mut param_strings: Vec<String> = Vec::new();

        if let Some(q) = query {
            sql.push_str(" AND (title LIKE ?1 OR artist LIKE ?1 OR album LIKE ?1)");
            param_strings.push(format!("%{}%", q));
        }

        if let Some(a) = artist {
            let idx = param_strings.len() + 1;
            sql.push_str(&format!(" AND artist = ?{}", idx));
            param_strings.push(a.to_string());
        }

        if let Some(a) = album {
            let idx = param_strings.len() + 1;
            sql.push_str(&format!(" AND album = ?{}", idx));
            param_strings.push(a.to_string());
        }

        if let Some(g) = genre {
            let idx = param_strings.len() + 1;
            sql.push_str(&format!(" AND genre = ?{}", idx));
            param_strings.push(g.to_string());
        }

        sql.push_str(&format!(
            " ORDER BY artist, album, track_number, title LIMIT ?{} OFFSET ?{}",
            param_strings.len() + 1,
            param_strings.len() + 2
        ));
        param_strings.push(limit.to_string());
        param_strings.push(offset.to_string());

        let params: Vec<&dyn rusqlite::ToSql> = param_strings
            .iter()
            .map(|s| s as &dyn rusqlite::ToSql)
            .collect();

        let mut stmt = self.conn.prepare(&sql)?;
        let tracks = stmt.query_map(rusqlite::params_from_iter(params), |row| {
            Self::row_to_track(row)
        })?;

        tracks.collect::<Result<Vec<_>, _>>().map_err(|e| e.into())
    }

    /// Count total tracks matching search criteria
    pub fn count_tracks(
        &self,
        query: Option<&str>,
        artist: Option<&str>,
        album: Option<&str>,
        genre: Option<&str>,
    ) -> Result<i64> {
        let mut sql = String::from("SELECT COUNT(*) FROM tracks WHERE 1=1");
        let mut param_strings: Vec<String> = Vec::new();

        if let Some(q) = query {
            sql.push_str(" AND (title LIKE ?1 OR artist LIKE ?1 OR album LIKE ?1)");
            param_strings.push(format!("%{}%", q));
        }

        if let Some(a) = artist {
            let idx = param_strings.len() + 1;
            sql.push_str(&format!(" AND artist = ?{}", idx));
            param_strings.push(a.to_string());
        }

        if let Some(a) = album {
            let idx = param_strings.len() + 1;
            sql.push_str(&format!(" AND album = ?{}", idx));
            param_strings.push(a.to_string());
        }

        if let Some(g) = genre {
            let idx = param_strings.len() + 1;
            sql.push_str(&format!(" AND genre = ?{}", idx));
            param_strings.push(g.to_string());
        }

        let params: Vec<&dyn rusqlite::ToSql> = param_strings
            .iter()
            .map(|s| s as &dyn rusqlite::ToSql)
            .collect();

        let count: i64 = self
            .conn
            .query_row(&sql, rusqlite::params_from_iter(params), |row| row.get(0))?;

        Ok(count)
    }

    /// Get all unique artists
    pub fn get_artists(&self) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT artist FROM tracks WHERE artist IS NOT NULL ORDER BY artist",
        )?;

        let artists = stmt.query_map([], |row| row.get::<_, String>(0))?;

        artists.collect::<Result<Vec<_>, _>>().map_err(|e| e.into())
    }

    /// Get all unique genres
    pub fn get_genres(&self) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT DISTINCT genre FROM tracks WHERE genre IS NOT NULL ORDER BY genre")?;

        let genres = stmt.query_map([], |row| row.get::<_, String>(0))?;

        genres.collect::<Result<Vec<_>, _>>().map_err(|e| e.into())
    }

    /// Get database statistics
    pub fn get_stats(&self) -> Result<(i64, i64, i64, i64)> {
        let total: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM tracks", [], |row| row.get(0))?;

        let total_duration: i64 = self.conn.query_row(
            "SELECT COALESCE(SUM(duration_secs), 0) FROM tracks",
            [],
            |row| row.get(0),
        )?;

        let artists: i64 = self.conn.query_row(
            "SELECT COUNT(DISTINCT artist) FROM tracks WHERE artist IS NOT NULL",
            [],
            |row| row.get(0),
        )?;

        let albums: i64 = self.conn.query_row(
            "SELECT COUNT(DISTINCT album) FROM tracks WHERE album IS NOT NULL",
            [],
            |row| row.get(0),
        )?;

        Ok((total, total_duration, artists, albums))
    }

    /// Clear all tracks (for rebuild)
    pub fn clear_tracks(&self) -> Result<()> {
        self.conn.execute("DELETE FROM tracks", [])?;
        Ok(())
    }

    /// Get all track paths and their mtimes from the database
    pub fn get_all_track_mtims(&self) -> Result<std::collections::HashMap<PathBuf, u64>> {
        let mut stmt = self
            .conn
            .prepare("SELECT path, mtime FROM tracks WHERE mtime IS NOT NULL")?;
        let rows = stmt.query_map([], |row| {
            let path: String = row.get(0)?;
            let mtime: i64 = row.get(1)?;
            Ok((PathBuf::from(path), mtime as u64))
        })?;

        let mut result = std::collections::HashMap::new();
        for row in rows {
            let (path, mtime) = row?;
            result.insert(path, mtime);
        }
        Ok(result)
    }

    /// Get all tracks from the database
    pub fn get_all_tracks(&self) -> Result<Vec<Track>> {
        let mut stmt = self.conn.prepare("SELECT * FROM tracks")?;
        let tracks = stmt.query_map([], Self::row_to_track)?;

        tracks.collect::<Result<Vec<_>, _>>().map_err(|e| e.into())
    }

    /// Remove tracks that no longer exist on disk
    pub fn remove_missing_tracks(
        &self,
        existing_paths: &std::collections::HashSet<PathBuf>,
    ) -> Result<usize> {
        // Get all paths from database
        let mut stmt = self.conn.prepare("SELECT path FROM tracks")?;
        let db_paths: Vec<String> = stmt
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;

        // Find paths that exist in DB but not on disk
        let to_remove: Vec<String> = db_paths
            .into_iter()
            .filter(|p| !existing_paths.contains(&PathBuf::from(p)))
            .collect();

        let count = to_remove.len();

        if count > 0 {
            let tx = self.conn.unchecked_transaction()?;
            for path in to_remove {
                tx.execute("DELETE FROM tracks WHERE path = ?1", params![path])?;
            }
            tx.commit()?;
        }

        Ok(count)
    }

    /// Insert or update a single track
    pub fn upsert_track(&self, track: &Track) -> Result<()> {
        let duration_secs = track.duration.map(|d| d.as_secs() as i64).unwrap_or(0);

        self.conn.execute(
            "INSERT INTO tracks 
             (path, filename, title, artist, album, year, genre, duration_secs, has_cover, track_number, mtime)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(path) DO UPDATE SET
             filename = excluded.filename,
             title = excluded.title,
             artist = excluded.artist,
             album = excluded.album,
             year = excluded.year,
             genre = excluded.genre,
             duration_secs = excluded.duration_secs,
             has_cover = excluded.has_cover,
             track_number = excluded.track_number,
             mtime = excluded.mtime,
             updated_at = CURRENT_TIMESTAMP",
            params![
                track.path.to_string_lossy(),
                &track.filename,
                track.title.as_deref(),
                track.artist.as_deref(),
                track.album.as_deref(),
                track.year.map(|y| y as i64),
                track.genre.as_deref(),
                duration_secs,
                track.has_cover,
                track.track_number.map(|t| t as i64),
                track.mtime.map(|m| m as i64),
            ],
        )?;

        Ok(())
    }

    /// Insert or update multiple tracks in a single transaction
    pub fn upsert_tracks_batch(&self, tracks: &[&Track]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;

        for track in tracks {
            let duration_secs = track.duration.map(|d| d.as_secs() as i64).unwrap_or(0);

            tx.execute(
                "INSERT INTO tracks 
                 (path, filename, title, artist, album, year, genre, duration_secs, has_cover, track_number, mtime)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT(path) DO UPDATE SET
                 filename = excluded.filename,
                 title = excluded.title,
                 artist = excluded.artist,
                 album = excluded.album,
                 year = excluded.year,
                 genre = excluded.genre,
                 duration_secs = excluded.duration_secs,
                 has_cover = excluded.has_cover,
                 track_number = excluded.track_number,
                 mtime = excluded.mtime,
                 updated_at = CURRENT_TIMESTAMP",
                params![
                    track.path.to_string_lossy(),
                    &track.filename,
                    track.title.as_deref(),
                    track.artist.as_deref(),
                    track.album.as_deref(),
                    track.year.map(|y| y as i64),
                    track.genre.as_deref(),
                    duration_secs,
                    track.has_cover,
                    track.track_number.map(|t| t as i64),
                    track.mtime.map(|m| m as i64),
                ],
            )?;
        }

        tx.commit()?;
        Ok(())
    }

    /// Convert database row to Track
    fn row_to_track(row: &rusqlite::Row) -> Result<Track, rusqlite::Error> {
        use std::time::Duration;

        let path: String = row.get("path")?;
        let duration_secs: i64 = row.get("duration_secs")?;
        let track_number: Option<i64> = row.get("track_number")?;
        let year: Option<i64> = row.get("year")?;
        let mtime: Option<i64> = row.get("mtime")?;

        Ok(Track {
            path: PathBuf::from(path),
            filename: row.get("filename")?,
            title: row.get("title")?,
            artist: row.get("artist")?,
            album: row.get("album")?,
            year: year.map(|y| y as u32),
            genre: row.get("genre")?,
            duration: if duration_secs > 0 {
                Some(Duration::from_secs(duration_secs as u64))
            } else {
                None
            },
            has_cover: row.get("has_cover")?,
            track_number: track_number.map(|t| t as u32),
            mtime: mtime.map(|m| m as u64),
        })
    }
}
